//! Proxlyn Core Library
//!
//! Networking engine, protocol implementations, and rule-driven routing policies.

#![deny(missing_docs)]
#![deny(unsafe_code)]

pub mod address;
pub mod error;
pub mod protocol;
pub mod socks5;

pub use address::TargetAddr;
pub use error::ProxyError;
pub use protocol::{ProxyAuth, ProxyClient, ProxyConfig};
pub use socks5::Socks5Client;

/// Returns the current library version.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_core_version() {
        assert_eq!(version(), "0.1.0");
    }
}
