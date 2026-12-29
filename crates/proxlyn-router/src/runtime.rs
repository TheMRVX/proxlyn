//! WFP redirect runtime and destination resolver abstractions for `proxlyn-router`.
//!
//! Encapsulates inbound redirect metadata extraction and pre-connect outbound socket
//! tagging so that loop prevention (`SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS`) executes
//! strictly before `connect()`, while remaining deterministically testable in CI without
//! a loaded kernel driver.

use std::future::Future;
use std::io;
use std::net::SocketAddr;

use proxlyn_core::DestinationIdentity;
use proxlyn_windows::ProxlynRedirectContext;
use tokio::net::TcpStream;

/// Original destination metadata and opaque WFP loop-prevention records for one accepted flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedirectMetadata {
    /// Original destination IP/port and originating process identity.
    pub context: ProxlynRedirectContext,
    /// Opaque WFP redirect tracking BLOB returned by `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`.
    pub redirect_records: Vec<u8>,
}

/// Platform runtime seam for extracting WFP redirect metadata and opening tagged outbound sockets.
pub trait RedirectRuntime: Send + Sync + 'static {
    /// Extracts original destination context and opaque redirect records from an accepted socket.
    ///
    /// Implementations must return an error if valid redirect metadata is absent so the router
    /// fails closed rather than acting as an open local proxy.
    fn extract_redirect(&self, inbound: &TcpStream) -> io::Result<RedirectMetadata>;

    /// Creates an outbound TCP socket, applies `redirect_records` **prior to `connect()`**,
    /// and connects to `addr`.
    fn connect_outbound(
        &self,
        addr: SocketAddr,
        redirect_records: &[u8],
    ) -> impl Future<Output = io::Result<TcpStream>> + Send;
}

/// Live Windows runtime backed by `proxlyn-windows` Winsock WFP IOCTLs.
#[cfg(windows)]
#[derive(Debug, Default, Clone, Copy)]
pub struct WfpRedirectRuntime;

#[cfg(windows)]
impl RedirectRuntime for WfpRedirectRuntime {
    fn extract_redirect(&self, inbound: &TcpStream) -> io::Result<RedirectMetadata> {
        use proxlyn_windows::WfpSocketExt;

        let context = inbound.query_redirect_context()?;
        let redirect_records = inbound.query_redirect_records()?;
        Ok(RedirectMetadata {
            context,
            redirect_records,
        })
    }

    async fn connect_outbound(
        &self,
        addr: SocketAddr,
        redirect_records: &[u8],
    ) -> io::Result<TcpStream> {
        use proxlyn_windows::WfpSocketExt;
        use tokio::net::TcpSocket;

        let socket = match addr {
            SocketAddr::V4(_) => TcpSocket::new_v4()?,
            SocketAddr::V6(_) => TcpSocket::new_v6()?,
        };

        if !redirect_records.is_empty() {
            socket.set_redirect_records(redirect_records)?;
        }

        socket.connect(addr).await
    }
}

/// Extension seam mapping a recovered [`ProxlynRedirectContext`] to a [`DestinationIdentity`].
///
/// Future DNS correlation (`TASK-M4-03`) implements this trait to enrich synthetic IPs
/// (`198.18.0.0/15`) with correlated hostnames without modifying [`crate::LoopbackRouter`].
pub trait DestinationResolver: Send + Sync + 'static {
    /// Resolves the routing destination identity for an accepted redirected flow.
    fn resolve(&self, context: &ProxlynRedirectContext) -> DestinationIdentity;
}

/// Default [`DestinationResolver`] passing through the raw IP/port destination identity.
#[derive(Debug, Default, Clone, Copy)]
pub struct IdentityDestinationResolver;

impl DestinationResolver for IdentityDestinationResolver {
    fn resolve(&self, context: &ProxlynRedirectContext) -> DestinationIdentity {
        context.destination_identity()
    }
}
