//! Windows Winsock and WFP connection redirection integration for Proxlyn.
//!
//! Proxlyn intercepts outbound application connections via Windows Filtering Platform (WFP)
//! connection redirection (`ALE_CONNECT_REDIRECT`). When redirected to Proxlyn's local listener,
//! the original destination IP/port and originating process ID are retrieved using Winsock IOCTLs.
//!
//! This crate provides:
//! - Windows SDK WFP redirection IOCTL constants (`SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`,
//!   `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT`, `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS`).
//! - ABI-stable C layout struct [`ProxlynRedirectContextRaw`] matching `PROXLYN_REDIRECT_CONTEXT` in the driver.
//! - Safe Rust wrapper [`ProxlynRedirectContext`] integrating with `proxlyn-core`
//!   [`DestinationIdentity`](proxlyn_core::identity::DestinationIdentity) and
//!   [`ApplicationIdentity`](proxlyn_core::identity::ApplicationIdentity).
//! - Win32 executable image name resolution via `QueryFullProcessImageNameW`.
//! - Safe Winsock extension trait [`WfpSocketExt`] and deterministic mock test source [`RedirectContextSource`].

#![deny(missing_docs)]
#![warn(clippy::all)]

pub mod redirect_context;
pub mod winsock;

pub use redirect_context::{
    resolve_process_path, ProxlynRedirectContext, ProxlynRedirectContextRaw, RedirectContextError,
    AF_INET, AF_INET6, SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT,
    SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS, SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS,
};

pub use winsock::{MockRedirectContextSource, RedirectContextSource};

#[cfg(windows)]
pub use winsock::{
    query_socket_redirect_context, query_socket_redirect_records, set_socket_redirect_records,
    LiveRedirectSource, WfpSocketExt,
};
