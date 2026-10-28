//! Error definitions for Proxlyn.

use std::io;
use thiserror::Error;

/// Errors that can occur during proxy operations.
#[derive(Debug, Error)]
pub enum ProxyError {
    /// Underlying I/O error occurred.
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    /// Target address format is invalid.
    #[error("Invalid target address: {0}")]
    InvalidAddress(String),

    /// Proxy authentication failed or was rejected.
    #[error("Authentication failed: {0}")]
    AuthenticationFailed(String),

    /// Upstream proxy returned a protocol specification error.
    #[error("Protocol error: {0}")]
    ProtocolError(String),

    /// Upstream proxy refused or failed connection request.
    #[error("Proxy rejected connection: {0}")]
    ConnectionRefused(String),

    /// Timed out waiting for proxy handshake or network response.
    #[error("Operation timed out")]
    Timeout,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = ProxyError::InvalidAddress("missing port".to_string());
        assert_eq!(err.to_string(), "Invalid target address: missing port");

        let err = ProxyError::AuthenticationFailed("invalid credentials".to_string());
        assert_eq!(
            err.to_string(),
            "Authentication failed: invalid credentials"
        );

        let err = ProxyError::Timeout;
        assert_eq!(err.to_string(), "Operation timed out");
    }

    #[test]
    fn test_io_error_conversion() {
        let io_err = io::Error::new(io::ErrorKind::ConnectionReset, "reset");
        let proxy_err = ProxyError::from(io_err);
        match proxy_err {
            ProxyError::Io(e) => assert_eq!(e.kind(), io::ErrorKind::ConnectionReset),
            _ => panic!("Expected ProxyError::Io"),
        }
    }
}
