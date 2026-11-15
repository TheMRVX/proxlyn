//! Safe Winsock extension traits and IOCTL helpers for WFP redirection.
//!
//! Provides the [`WfpSocketExt`] extension trait for querying and setting WFP redirection
//! context and records on raw sockets, and the [`RedirectContextSource`] trait for
//! deterministic in-memory testing without a live kernel driver.

use crate::redirect_context::{
    ProxlynRedirectContext, ProxlynRedirectContextRaw, SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT,
    SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS, SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS,
};
use std::io;
use std::sync::{Arc, Mutex};

#[cfg(windows)]
use windows_sys::Win32::Networking::WinSock::{WSAGetLastError, WSAIoctl, SOCKET, SOCKET_ERROR};

/// Queries the WFP redirection context on a raw Winsock socket handle.
///
/// Calls `WSAIoctl` with `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT`.
#[cfg(windows)]
pub fn query_socket_redirect_context(socket: SOCKET) -> io::Result<ProxlynRedirectContext> {
    let mut raw = ProxlynRedirectContextRaw::default();
    let mut bytes_returned = 0u32;

    // SAFETY: WSAIoctl is invoked with valid output buffer pointers and correct buffer size.
    let ret = unsafe {
        WSAIoctl(
            socket,
            SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT,
            std::ptr::null(),
            0,
            &mut raw as *mut _ as *mut _,
            std::mem::size_of::<ProxlynRedirectContextRaw>() as u32,
            &mut bytes_returned,
            std::ptr::null_mut(),
            None,
        )
    };

    if ret == SOCKET_ERROR {
        let err = unsafe { WSAGetLastError() };
        return Err(io::Error::from_raw_os_error(err));
    }

    if (bytes_returned as usize) < std::mem::size_of::<ProxlynRedirectContextRaw>() {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            format!(
                "Truncated redirect context: expected {} bytes, got {}",
                std::mem::size_of::<ProxlynRedirectContextRaw>(),
                bytes_returned
            ),
        ));
    }

    ProxlynRedirectContext::from_raw(&raw)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Queries the opaque WFP connection redirect tracking BLOB on a raw Winsock socket handle.
///
/// Calls `WSAIoctl` with `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`.
#[cfg(windows)]
pub fn query_socket_redirect_records(socket: SOCKET) -> io::Result<Vec<u8>> {
    let mut buffer = vec![0u8; 2048];
    let mut bytes_returned = 0u32;

    // SAFETY: WSAIoctl is invoked with allocated buffer of length 2048.
    let ret = unsafe {
        WSAIoctl(
            socket,
            SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS,
            std::ptr::null(),
            0,
            buffer.as_mut_ptr() as *mut _,
            buffer.len() as u32,
            &mut bytes_returned,
            std::ptr::null_mut(),
            None,
        )
    };

    if ret == SOCKET_ERROR {
        let err = unsafe { WSAGetLastError() };
        return Err(io::Error::from_raw_os_error(err));
    }

    buffer.truncate(bytes_returned as usize);
    Ok(buffer)
}

/// Sets the opaque WFP connection redirect tracking BLOB on an outbound socket handle.
///
/// Calls `WSAIoctl` with `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` to prevent redirection loops.
#[cfg(windows)]
pub fn set_socket_redirect_records(socket: SOCKET, records: &[u8]) -> io::Result<()> {
    let mut bytes_returned = 0u32;

    // SAFETY: WSAIoctl is invoked with valid pointer to records slice and its length.
    let ret = unsafe {
        WSAIoctl(
            socket,
            SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS,
            records.as_ptr() as *const _,
            records.len() as u32,
            std::ptr::null_mut(),
            0,
            &mut bytes_returned,
            std::ptr::null_mut(),
            None,
        )
    };

    if ret == SOCKET_ERROR {
        let err = unsafe { WSAGetLastError() };
        return Err(io::Error::from_raw_os_error(err));
    }

    Ok(())
}

/// Safe Winsock socket extension trait for WFP connection redirection.
///
/// Implemented on socket types implementing [`std::os::windows::io::AsRawSocket`].
#[cfg(windows)]
pub trait WfpSocketExt {
    /// Queries the original destination context attached by the WFP callout driver.
    fn query_redirect_context(&self) -> io::Result<ProxlynRedirectContext>;

    /// Queries the opaque WFP redirect tracking records for loop prevention.
    fn query_redirect_records(&self) -> io::Result<Vec<u8>>;

    /// Sets the opaque WFP redirect tracking records on an outbound socket to prevent redirection loops.
    fn set_redirect_records(&self, records: &[u8]) -> io::Result<()>;
}

#[cfg(windows)]
impl<T: std::os::windows::io::AsRawSocket> WfpSocketExt for T {
    fn query_redirect_context(&self) -> io::Result<ProxlynRedirectContext> {
        query_socket_redirect_context(self.as_raw_socket() as SOCKET)
    }

    fn query_redirect_records(&self) -> io::Result<Vec<u8>> {
        query_socket_redirect_records(self.as_raw_socket() as SOCKET)
    }

    fn set_redirect_records(&self, records: &[u8]) -> io::Result<()> {
        set_socket_redirect_records(self.as_raw_socket() as SOCKET, records)
    }
}

/// Abstract source of WFP redirection metadata, enabling in-memory testing without a live kernel driver.
pub trait RedirectContextSource {
    /// Queries the redirection context.
    fn query_redirect_context(&self) -> io::Result<ProxlynRedirectContext>;

    /// Queries the opaque redirection tracking records.
    fn query_redirect_records(&self) -> io::Result<Vec<u8>>;

    /// Sets the opaque redirection tracking records to prevent redirection loops.
    fn set_redirect_records(&self, records: &[u8]) -> io::Result<()>;
}

/// Wrapper around a socket type implementing [`WfpSocketExt`] that implements [`RedirectContextSource`].
#[cfg(windows)]
#[derive(Debug)]
pub struct LiveRedirectSource<T>(pub T);

#[cfg(windows)]
impl<T: WfpSocketExt> RedirectContextSource for LiveRedirectSource<T> {
    fn query_redirect_context(&self) -> io::Result<ProxlynRedirectContext> {
        self.0.query_redirect_context()
    }

    fn query_redirect_records(&self) -> io::Result<Vec<u8>> {
        self.0.query_redirect_records()
    }

    fn set_redirect_records(&self, records: &[u8]) -> io::Result<()> {
        self.0.set_redirect_records(records)
    }
}

/// In-memory mock implementation of [`RedirectContextSource`] for deterministic testing.
#[derive(Clone, Debug, Default)]
pub struct MockRedirectContextSource {
    context: Option<ProxlynRedirectContext>,
    records: Option<Vec<u8>>,
    applied_records: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl MockRedirectContextSource {
    /// Creates a new, empty mock source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Configures the redirect context to return on [`query_redirect_context`](RedirectContextSource::query_redirect_context).
    pub fn with_context(mut self, context: ProxlynRedirectContext) -> Self {
        self.context = Some(context);
        self
    }

    /// Configures the redirect records to return on [`query_redirect_records`](RedirectContextSource::query_redirect_records).
    pub fn with_records(mut self, records: Vec<u8>) -> Self {
        self.records = Some(records);
        self
    }

    /// Retrieves all record buffers that have been applied via [`set_redirect_records`](RedirectContextSource::set_redirect_records).
    pub fn get_applied_records(&self) -> Vec<Vec<u8>> {
        self.applied_records.lock().unwrap().clone()
    }
}

impl RedirectContextSource for MockRedirectContextSource {
    fn query_redirect_context(&self) -> io::Result<ProxlynRedirectContext> {
        self.context.clone().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "No redirect context configured in MockRedirectContextSource",
            )
        })
    }

    fn query_redirect_records(&self) -> io::Result<Vec<u8>> {
        self.records.clone().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "No redirect records configured in MockRedirectContextSource",
            )
        })
    }

    fn set_redirect_records(&self, records: &[u8]) -> io::Result<()> {
        self.applied_records.lock().unwrap().push(records.to_vec());
        Ok(())
    }
}
