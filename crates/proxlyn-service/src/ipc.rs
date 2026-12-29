//! DACL-hardened Windows Named Pipe IPC server and client (`\\.\pipe\proxlyn`).
//!
//! Uses bounded 4-byte little-endian length-prefixed UTF-8 TOML frames capped at
//! [`MAX_IPC_FRAME_BYTES`] (64 KiB) to avoid unbounded memory allocation.

use std::io;
use std::time::Duration;

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::timeout;

use crate::bfe::DriverStatsSnapshot;

/// Default Named Pipe endpoint exposed by `proxlyn-service`.
pub const DEFAULT_PIPE_NAME: &str = r"\\.\pipe\proxlyn";

/// Default SDDL DACL restricting Named Pipe access to LocalSystem (`SY`) and Administrators (`BA`).
pub const DEFAULT_PIPE_SDDL: &str = "D:P(A;;GA;;;SY)(A;;GA;;;BA)";

/// Maximum permitted serialized IPC frame size in bytes (64 KiB).
pub const MAX_IPC_FRAME_BYTES: usize = 64 * 1024;

const IPC_IO_TIMEOUT: Duration = Duration::from_secs(5);

/// Errors produced by Named Pipe IPC framing, security setup, or transport.
#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    /// Underlying pipe I/O error.
    #[error("IPC I/O error: {0}")]
    Io(#[from] io::Error),

    /// Incoming or outgoing frame exceeded [`MAX_IPC_FRAME_BYTES`] or was zero-length.
    #[error("Invalid IPC frame length {size} bytes (max {max})")]
    InvalidFrameSize {
        /// Observed payload size in bytes.
        size: usize,
        /// Maximum permitted payload size.
        max: usize,
    },

    /// Payload was not valid UTF-8.
    #[error("IPC frame contains invalid UTF-8: {0}")]
    InvalidUtf8(#[from] std::string::FromUtf8Error),

    /// TOML serialization error.
    #[error("IPC TOML serialization failed: {0}")]
    Serialize(#[from] toml::ser::Error),

    /// TOML deserialization error.
    #[error("IPC TOML deserialization failed: {0}")]
    Deserialize(#[from] toml::de::Error),

    /// Failed to parse or apply the pipe SDDL security descriptor.
    #[error("Failed to create pipe security descriptor (Win32 error {0})")]
    SecurityDescriptor(u32),

    /// IPC request or response timed out.
    #[error("IPC operation timed out")]
    Timeout,
}

/// Control request sent over `\\.\pipe\proxlyn`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum IpcRequest {
    /// Lightweight health check returning [`IpcResponse::Pong`].
    Ping,
    /// Query current service runtime status.
    Status,
    /// Trigger atomic TOML profile reload (using active profile path when omitted).
    Reload {
        /// Optional override profile path to load and apply atomically.
        profile_path: Option<String>,
    },
    /// Query driver statistics, watchdog heartbeat count, and DNS cache size.
    Telemetry,
}

/// Runtime status snapshot returned for [`IpcRequest::Status`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceStatusPayload {
    /// Running service binary version.
    pub version: String,
    /// Whether the service accept loops are active.
    pub running: bool,
    /// Bound IPv4 loopback router address.
    pub bind_v4: String,
    /// Bound IPv6 loopback router address, if enabled.
    pub bind_v6: Option<String>,
    /// Bound UDP DNS responder address, if enabled.
    pub dns_bind: Option<String>,
    /// Number of active rules in `RuleEngine`.
    pub rule_count: usize,
    /// Number of registered proxies in `RuleEngine`.
    pub proxy_count: usize,
    /// Whether BFE redirection filters are currently installed.
    pub bfe_active: bool,
    /// Service uptime in seconds.
    pub uptime_secs: u64,
    /// Active TOML profile path (never contains secrets).
    pub profile_path: String,
}

/// Telemetry snapshot returned for [`IpcRequest::Telemetry`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetryPayload {
    /// Latest driver statistics snapshot.
    pub driver_stats: DriverStatsSnapshot,
    /// Total watchdog heartbeats completed since startup.
    pub heartbeat_count: u64,
    /// Current number of cached synthetic DNS entries.
    pub dns_cache_entries: usize,
}

/// Control response returned over `\\.\pipe\proxlyn`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IpcResponse {
    /// Response to [`IpcRequest::Ping`].
    Pong,
    /// Response to [`IpcRequest::Status`].
    Status(ServiceStatusPayload),
    /// Response to a successful [`IpcRequest::Reload`].
    Reloaded {
        /// Number of active rules after reload.
        rule_count: usize,
        /// Number of registered proxies after reload.
        proxy_count: usize,
    },
    /// Response to [`IpcRequest::Telemetry`].
    Telemetry(TelemetryPayload),
    /// Error response for rejected requests.
    Error {
        /// Human-readable error message (never includes secrets).
        message: String,
    },
}

/// Encodes a serializable message into a length-prefixed UTF-8 TOML frame.
pub fn encode_frame<T: Serialize>(value: &T) -> Result<Vec<u8>, IpcError> {
    let body = toml::to_string(value)?;
    let bytes = body.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_IPC_FRAME_BYTES {
        return Err(IpcError::InvalidFrameSize {
            size: bytes.len(),
            max: MAX_IPC_FRAME_BYTES,
        });
    }

    let mut frame = Vec::with_capacity(4 + bytes.len());
    frame.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    frame.extend_from_slice(bytes);
    Ok(frame)
}

/// Decodes a UTF-8 TOML payload slice into `T`.
pub fn decode_payload<T: DeserializeOwned>(payload: &[u8]) -> Result<T, IpcError> {
    if payload.is_empty() || payload.len() > MAX_IPC_FRAME_BYTES {
        return Err(IpcError::InvalidFrameSize {
            size: payload.len(),
            max: MAX_IPC_FRAME_BYTES,
        });
    }
    let text = String::from_utf8(payload.to_vec())?;
    Ok(toml::from_str(&text)?)
}

/// Reads one length-prefixed TOML frame from `reader`, enforcing [`MAX_IPC_FRAME_BYTES`].
pub async fn read_frame<R, T>(reader: &mut R) -> Result<T, IpcError>
where
    R: tokio::io::AsyncRead + Unpin,
    T: DeserializeOwned,
{
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > MAX_IPC_FRAME_BYTES {
        return Err(IpcError::InvalidFrameSize {
            size: len,
            max: MAX_IPC_FRAME_BYTES,
        });
    }

    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload).await?;
    decode_payload(&payload)
}

/// Writes one length-prefixed TOML frame to `writer`.
pub async fn write_frame<W, T>(writer: &mut W, value: &T) -> Result<(), IpcError>
where
    W: tokio::io::AsyncWrite + Unpin,
    T: Serialize,
{
    let frame = encode_frame(value)?;
    writer.write_all(&frame).await?;
    writer.flush().await?;
    Ok(())
}

/// Handler invoked for each decoded [`IpcRequest`].
pub trait IpcHandler: Send + Sync + 'static {
    /// Processes a control request and returns its response.
    fn handle(&self, req: IpcRequest) -> IpcResponse;
}

/// RAII wrapper around a Win32 security descriptor parsed from an SDDL string.
#[cfg(windows)]
pub struct SecurityDescriptorGuard {
    descriptor: *mut core::ffi::c_void,
}

// SAFETY: An immutable Win32 security descriptor returned by
// `ConvertStringSecurityDescriptorToSecurityDescriptorW` is safe to read from any thread
// and freed exactly once in `Drop`.
#[cfg(windows)]
unsafe impl Send for SecurityDescriptorGuard {}
#[cfg(windows)]
unsafe impl Sync for SecurityDescriptorGuard {}

#[cfg(windows)]
impl SecurityDescriptorGuard {
    /// Parses an SDDL string using `SDDL_REVISION_1`.
    pub fn from_sddl(sddl: &str) -> Result<Self, IpcError> {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::Security::Authorization::{
            ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
        };

        let sddl_w: Vec<u16> = sddl.encode_utf16().chain(core::iter::once(0)).collect();
        let mut descriptor: *mut core::ffi::c_void = core::ptr::null_mut();

        // SAFETY: `sddl_w` is NUL-terminated UTF-16; `descriptor` receives a LocalAlloc'd SD.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl_w.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            // SAFETY: Reads the calling thread's last Win32 error code set by the failed call above.
            let err = unsafe { GetLastError() };
            return Err(IpcError::SecurityDescriptor(err));
        }
        if descriptor.is_null() {
            return Err(IpcError::SecurityDescriptor(0));
        }

        Ok(Self { descriptor })
    }

    /// Builds a `SECURITY_ATTRIBUTES` pointing at this descriptor (valid while `&self` lives).
    pub fn as_security_attributes(&self) -> windows_sys::Win32::Security::SECURITY_ATTRIBUTES {
        windows_sys::Win32::Security::SECURITY_ATTRIBUTES {
            nLength: core::mem::size_of::<windows_sys::Win32::Security::SECURITY_ATTRIBUTES>()
                as u32,
            lpSecurityDescriptor: self.descriptor,
            bInheritHandle: 0,
        }
    }
}

#[cfg(windows)]
impl Drop for SecurityDescriptorGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::{LocalFree, HLOCAL};

        if !self.descriptor.is_null() {
            // SAFETY: `self.descriptor` was allocated by
            // `ConvertStringSecurityDescriptorToSecurityDescriptorW` via `LocalAlloc`.
            unsafe {
                LocalFree(self.descriptor as HLOCAL);
            }
            self.descriptor = core::ptr::null_mut();
        }
    }
}

/// Running handle returned by [`IpcServer::spawn`].
#[derive(Debug)]
pub struct IpcServerHandle {
    pipe_name: String,
    shutdown_tx: watch::Sender<bool>,
    task: JoinHandle<Result<(), IpcError>>,
}

impl IpcServerHandle {
    /// Returns the Named Pipe path served by this instance.
    pub fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    /// Signals the IPC accept loop to shut down gracefully.
    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
    }

    /// Waits for the IPC server task to exit.
    pub async fn join(self) -> Result<(), IpcError> {
        self.task
            .await
            .map_err(|_| IpcError::Io(io::Error::other("IPC server task panicked")))?
    }
}

/// Async Named Pipe IPC server (`\\.\pipe\proxlyn`).
#[cfg(windows)]
pub struct IpcServer;

#[cfg(windows)]
impl IpcServer {
    /// Spawns the Named Pipe IPC server on `pipe_name` with optional SDDL DACL hardening.
    pub fn spawn<H: IpcHandler>(
        pipe_name: String,
        sddl: Option<String>,
        handler: H,
    ) -> Result<IpcServerHandle, IpcError> {
        let sd_guard = match sddl.as_deref() {
            Some(s) => Some(SecurityDescriptorGuard::from_sddl(s)?),
            None => None,
        };

        let first_pipe = create_pipe_instance(&pipe_name, true, sd_guard.as_ref())?;
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let pipe_name_clone = pipe_name.clone();
        let handler = std::sync::Arc::new(handler);

        let task = tokio::spawn(run_ipc_loop(
            pipe_name_clone,
            first_pipe,
            sd_guard,
            handler,
            shutdown_rx,
        ));

        Ok(IpcServerHandle {
            pipe_name,
            shutdown_tx,
            task,
        })
    }
}

#[cfg(windows)]
fn create_pipe_instance(
    pipe_name: &str,
    first_instance: bool,
    sd_guard: Option<&SecurityDescriptorGuard>,
) -> io::Result<tokio::net::windows::named_pipe::NamedPipeServer> {
    use tokio::net::windows::named_pipe::ServerOptions;

    let mut opts = ServerOptions::new();
    opts.first_pipe_instance(first_instance)
        .reject_remote_clients(true);

    if let Some(guard) = sd_guard {
        let mut attrs = guard.as_security_attributes();
        // SAFETY: `attrs` points to the live `SecurityDescriptorGuard` for the duration of
        // `create_with_security_attributes_raw`.
        unsafe {
            opts.create_with_security_attributes_raw(pipe_name, &mut attrs as *mut _ as *mut _)
        }
    } else {
        opts.create(pipe_name)
    }
}

#[cfg(windows)]
async fn run_ipc_loop<H: IpcHandler>(
    pipe_name: String,
    mut current_server: tokio::net::windows::named_pipe::NamedPipeServer,
    sd_guard: Option<SecurityDescriptorGuard>,
    handler: std::sync::Arc<H>,
    mut shutdown_rx: watch::Receiver<bool>,
) -> Result<(), IpcError> {
    loop {
        if *shutdown_rx.borrow() {
            break;
        }

        let connected = tokio::select! {
            changed = shutdown_rx.changed() => {
                if changed.is_err() || *shutdown_rx.borrow() {
                    break;
                }
                continue;
            }
            res = current_server.connect() => res,
        };

        if let Err(err) = connected {
            tracing::warn!(pipe = %pipe_name, error = %err, "Named Pipe connect failed");
            continue;
        }

        let next_server = match create_pipe_instance(&pipe_name, false, sd_guard.as_ref()) {
            Ok(srv) => srv,
            Err(err) => {
                tracing::warn!(pipe = %pipe_name, error = %err, "Failed to create next pipe instance");
                break;
            }
        };

        let active_client = std::mem::replace(&mut current_server, next_server);
        let handler_clone = std::sync::Arc::clone(&handler);

        tokio::spawn(async move {
            let mut pipe = active_client;
            let res = timeout(IPC_IO_TIMEOUT, async {
                let req: IpcRequest = read_frame(&mut pipe).await?;
                let resp = handler_clone.handle(req);
                write_frame(&mut pipe, &resp).await
            })
            .await;

            match res {
                Ok(Ok(())) => {}
                Ok(Err(err)) => {
                    tracing::debug!(error = %err, "Rejected IPC client frame");
                    let err_resp = IpcResponse::Error {
                        message: err.to_string(),
                    };
                    let _ = write_frame(&mut pipe, &err_resp).await;
                }
                Err(_) => {
                    tracing::debug!("IPC client connection timed out");
                }
            }
        });
    }

    Ok(())
}

/// Sends one [`IpcRequest`] to `pipe_name` and waits for the [`IpcResponse`].
#[cfg(windows)]
pub async fn send_ipc_request(
    pipe_name: &str,
    request: &IpcRequest,
) -> Result<IpcResponse, IpcError> {
    use tokio::net::windows::named_pipe::ClientOptions;
    use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;

    let mut attempts = 0u32;
    let mut client = loop {
        match ClientOptions::new().open(pipe_name) {
            Ok(c) => break c,
            Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) && attempts < 20 => {
                attempts += 1;
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            Err(err) => return Err(IpcError::Io(err)),
        }
    };

    timeout(IPC_IO_TIMEOUT, async {
        write_frame(&mut client, request).await?;
        read_frame(&mut client).await
    })
    .await
    .map_err(|_| IpcError::Timeout)?
}

#[cfg(test)]
mod tests {
    use super::*;

    // AC-SVC-003
    #[cfg(windows)]
    #[test]
    fn test_default_pipe_sddl_parses_via_win32_security_api() {
        let guard = SecurityDescriptorGuard::from_sddl(DEFAULT_PIPE_SDDL).expect(
            "DEFAULT_PIPE_SDDL must parse via ConvertStringSecurityDescriptorToSecurityDescriptorW",
        );
        let attrs = guard.as_security_attributes();
        assert!(!attrs.lpSecurityDescriptor.is_null());
        assert_eq!(attrs.bInheritHandle, 0);
    }

    // AC-SVC-008
    #[test]
    fn test_ipc_frame_encoding_and_oversized_rejection() {
        let frame = encode_frame(&IpcRequest::Ping).unwrap();
        let len = u32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]) as usize;
        assert_eq!(len + 4, frame.len());
        let decoded: IpcRequest = decode_payload(&frame[4..]).unwrap();
        assert_eq!(decoded, IpcRequest::Ping);

        let oversized = vec![b'a'; MAX_IPC_FRAME_BYTES + 1];
        assert!(matches!(
            decode_payload::<IpcRequest>(&oversized),
            Err(IpcError::InvalidFrameSize { .. })
        ));
        assert!(matches!(
            decode_payload::<IpcRequest>(&[]),
            Err(IpcError::InvalidFrameSize { .. })
        ));
    }
}
