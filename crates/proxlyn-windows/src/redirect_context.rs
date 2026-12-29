//! Windows Filtering Platform (WFP) connection redirection context and IOCTL definitions.
//!
//! Under WFP transparent interception (`ALE_CONNECT_REDIRECT`), outbound TCP connections
//! are redirected to a local proxy listener. The original destination IP/port and originating
//! process ID are attached by the kernel callout driver to `localRedirectContext`.
//!
//! This module defines:
//! - Exact Windows SDK IOCTL command codes for WFP redirect tracking.
//! - The ABI-stable C layout struct [`ProxlynRedirectContextRaw`] matching `PROXLYN_REDIRECT_CONTEXT`.
//! - The safe high-level Rust wrapper [`ProxlynRedirectContext`] integrating with `proxlyn-core`.
//! - Safe Win32 process image resolution via `QueryFullProcessImageNameW`.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;

/// Winsock IOCTL command code to query WFP connection redirect records (`_WSAIOW(IOC_VENDOR, 220)`).
///
/// Returns an opaque tracking BLOB from WFP identifying the redirected flow.
pub const SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS: u32 = 0x9800_00DC;

/// Winsock IOCTL command code to query WFP connection redirect context (`_WSAIOW(IOC_VENDOR, 221)`).
///
/// Returns the driver-allocated [`ProxlynRedirectContextRaw`] containing original target IP, port, and PID.
pub const SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT: u32 = 0x9800_00DD;

/// Winsock IOCTL command code to set WFP connection redirect records (`_WSAIOW(IOC_VENDOR, 222)`).
///
/// Sets the opaque tracking BLOB on outbound sockets to inform WFP that outbound traffic
/// belongs to the redirected session (`FWPS_CONNECTION_REDIRECTED_BY_SELF`), preventing loops.
pub const SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS: u32 = 0x9800_00DE;

/// IPv4 address family code (`AF_INET`).
pub const AF_INET: u16 = 2;

/// IPv6 address family code (`AF_INET6`).
pub const AF_INET6: u16 = 23;

/// Errors arising during redirection context decoding or conversion.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RedirectContextError {
    /// The specified address family is not supported (expected `AF_INET = 2` or `AF_INET6 = 23`).
    #[error("Unsupported address family: {0} (expected AF_INET=2 or AF_INET6=23)")]
    UnsupportedAddressFamily(u16),

    /// The provided byte buffer is smaller than the required 40 bytes.
    #[error("Buffer too small: expected at least {expected} bytes, got {actual}")]
    BufferTooSmall {
        /// Expected size in bytes.
        expected: usize,
        /// Actual size in bytes.
        actual: usize,
    },
}

/// ABI-stable raw redirect context buffer attached by the WFP kernel callout driver.
///
/// Matches the driver C structure `PROXLYN_REDIRECT_CONTEXT` byte-for-byte:
/// - Size: exactly 40 bytes
/// - Alignment: 8 bytes
/// - Field offsets:
///   - `process_id`: offset 0 (4 bytes)
///   - `destination_port`: offset 4 (2 bytes)
///   - `address_family`: offset 6 (2 bytes)
///   - `destination_ip`: offset 8 (16 bytes)
///   - `redirect_flags`: offset 24 (8 bytes)
///   - `flow_id`: offset 32 (8 bytes, zero implicit padding)
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProxlynRedirectContextRaw {
    /// Originating Windows process ID (PID).
    pub process_id: u32,
    /// Destination port in host byte order (e.g. 80, 443).
    pub destination_port: u16,
    /// Address family (`AF_INET = 2` for IPv4 or `AF_INET6 = 23` for IPv6).
    pub address_family: u16,
    /// Destination IP bytes (IPv4 in first 4 bytes; IPv6 across all 16 bytes).
    pub destination_ip: [u8; 16],
    /// Redirection flags matching `UINT64 RedirectFlags` in `shared_abi.h`.
    pub redirect_flags: u64,
    /// WFP connection flow identifier.
    pub flow_id: u64,
}

impl ProxlynRedirectContextRaw {
    /// Constructs a raw redirect context for an IPv4 destination.
    pub fn new_v4(
        process_id: u32,
        ip: Ipv4Addr,
        port: u16,
        redirect_flags: u64,
        flow_id: u64,
    ) -> Self {
        let mut destination_ip = [0u8; 16];
        destination_ip[..4].copy_from_slice(&ip.octets());
        Self {
            process_id,
            destination_port: port,
            address_family: AF_INET,
            destination_ip,
            redirect_flags,
            flow_id,
        }
    }

    /// Constructs a raw redirect context for an IPv6 destination.
    pub fn new_v6(
        process_id: u32,
        ip: Ipv6Addr,
        port: u16,
        redirect_flags: u64,
        flow_id: u64,
    ) -> Self {
        Self {
            process_id,
            destination_port: port,
            address_family: AF_INET6,
            destination_ip: ip.octets(),
            redirect_flags,
            flow_id,
        }
    }

    /// Converts the raw context into a 40-byte array matching C ABI memory layout.
    pub fn to_bytes(&self) -> [u8; 40] {
        let mut bytes = [0u8; 40];
        // SAFETY: ProxlynRedirectContextRaw has size 40, align 8, and is Plain Old Data (POD).
        unsafe {
            std::ptr::copy_nonoverlapping(
                self as *const Self as *const u8,
                bytes.as_mut_ptr(),
                std::mem::size_of::<Self>(),
            );
        }
        bytes
    }

    /// Parses a raw context from a byte slice.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RedirectContextError> {
        if bytes.len() < std::mem::size_of::<Self>() {
            return Err(RedirectContextError::BufferTooSmall {
                expected: std::mem::size_of::<Self>(),
                actual: bytes.len(),
            });
        }
        let mut raw = Self::default();
        // SAFETY: Source slice has at least size_of::<Self>() bytes. raw is properly aligned and allocated.
        unsafe {
            std::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                &mut raw as *mut Self as *mut u8,
                std::mem::size_of::<Self>(),
            );
        }
        Ok(raw)
    }

    /// Resolves the socket address from `address_family`, `destination_ip`, and `destination_port`.
    pub fn destination_addr(&self) -> Result<SocketAddr, RedirectContextError> {
        match self.address_family {
            AF_INET => {
                let octets = [
                    self.destination_ip[0],
                    self.destination_ip[1],
                    self.destination_ip[2],
                    self.destination_ip[3],
                ];
                let ip = IpAddr::V4(Ipv4Addr::from(octets));
                Ok(SocketAddr::new(ip, self.destination_port))
            }
            AF_INET6 => {
                let ip = IpAddr::V6(Ipv6Addr::from(self.destination_ip));
                Ok(SocketAddr::new(ip, self.destination_port))
            }
            other => Err(RedirectContextError::UnsupportedAddressFamily(other)),
        }
    }
}

/// Safe high-level representation of WFP redirection context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProxlynRedirectContext {
    /// Originating Windows process ID (PID).
    pub process_id: u32,
    /// Original destination socket address.
    pub destination: SocketAddr,
    /// Redirection flags matching `UINT64 RedirectFlags` in `shared_abi.h`.
    pub redirect_flags: u64,
    /// WFP connection flow identifier.
    pub flow_id: u64,
    /// Resolved filesystem path of the originating executable, if accessible.
    pub process_path: Option<PathBuf>,
}

impl ProxlynRedirectContext {
    /// Creates a new redirect context with explicit fields.
    pub fn new(
        process_id: u32,
        destination: SocketAddr,
        redirect_flags: u64,
        flow_id: u64,
        process_path: Option<PathBuf>,
    ) -> Self {
        Self {
            process_id,
            destination,
            redirect_flags,
            flow_id,
            process_path,
        }
    }

    /// Converts raw ABI struct into safe high-level redirect context, querying the process path via Win32.
    pub fn from_raw(raw: &ProxlynRedirectContextRaw) -> Result<Self, RedirectContextError> {
        let destination = raw.destination_addr()?;
        let process_path = resolve_process_path(raw.process_id);
        Ok(Self {
            process_id: raw.process_id,
            destination,
            redirect_flags: raw.redirect_flags,
            flow_id: raw.flow_id,
            process_path,
        })
    }

    /// Converts raw ABI struct into safe high-level redirect context with an explicitly provided process path.
    pub fn from_raw_with_path(
        raw: &ProxlynRedirectContextRaw,
        process_path: Option<PathBuf>,
    ) -> Result<Self, RedirectContextError> {
        let destination = raw.destination_addr()?;
        Ok(Self {
            process_id: raw.process_id,
            destination,
            redirect_flags: raw.redirect_flags,
            flow_id: raw.flow_id,
            process_path,
        })
    }

    /// Returns the corresponding [`proxlyn_core::identity::DestinationIdentity`].
    pub fn destination_identity(&self) -> proxlyn_core::identity::DestinationIdentity {
        proxlyn_core::identity::DestinationIdentity::from_socket_addr(self.destination)
    }

    /// Returns the corresponding [`proxlyn_core::identity::ApplicationIdentity`].
    pub fn application_identity(&self) -> proxlyn_core::identity::ApplicationIdentity {
        proxlyn_core::identity::ApplicationIdentity::from_process(
            self.process_id,
            self.process_path.as_deref(),
        )
    }
}

/// Queries the full executable image name for the specified process ID via Win32 `QueryFullProcessImageNameW`.
///
/// Returns `None` if the process has exited, access is denied (e.g. protected system processes),
/// or on non-Windows platforms. Never panics or terminates the connection.
#[cfg(windows)]
pub fn resolve_process_path(process_id: u32) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::{CloseHandle, FALSE};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    if process_id == 0 {
        return None;
    }

    // SAFETY: OpenProcess is called with standard query permissions and no handle inheritance.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, process_id) };
    if handle.is_null() {
        return None;
    }

    // Allocate buffer for wide path string (1024 wchar_t should be sufficient for extended paths)
    let mut buffer = [0u16; 1024];
    let mut size = buffer.len() as u32;

    // SAFETY: handle is valid. buffer and size are valid mutable pointers.
    let success = unsafe {
        QueryFullProcessImageNameW(
            handle,
            0, // Win32 format
            buffer.as_mut_ptr(),
            &mut size,
        )
    };

    // SAFETY: CloseHandle is called once on the successfully opened process handle.
    unsafe {
        CloseHandle(handle);
    }

    if success != 0 && size > 0 {
        let os_str = OsString::from_wide(&buffer[..size as usize]);
        Some(PathBuf::from(os_str))
    } else {
        None
    }
}

/// Non-Windows fallback for process path resolution.
#[cfg(not(windows))]
pub fn resolve_process_path(_process_id: u32) -> Option<PathBuf> {
    None
}
