//! Proxlyn Core Library
//!
//! Networking engine, protocol implementations, and rule-driven routing policies.

#![deny(missing_docs)]
#![deny(unsafe_code)]

pub mod address;
pub mod error;
pub mod http_connect;
pub mod identity;
pub mod protocol;
pub mod rule;
pub mod socks5;

pub use address::TargetAddr;
pub use error::ProxyError;
pub use http_connect::HttpConnectClient;
pub use identity::{
    ApplicationIdentity, DestinationIdentity, EndpointResolution, HostnameConfidence,
    HostnameObservation, HostnameProvenance, IdentityError,
};
pub use protocol::{ProxyAuth, ProxyClient, ProxyConfig, ProxyProtocol, ProxySecret};
pub use rule::{
    ApplicationMatcher, ConnectionContext, DomainPattern, IpNetworkMatcher, MatchOutcome,
    PortMatcher, ProxyFailureError, ProxyFailurePolicy, ProxyRegistry, RoutingPolicy, Rule,
    RuleAction, RuleEngine, RuleValidationError, TargetMatcher, UnknownDestinationPolicy,
    WildcardApexPolicy,
};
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
        assert_eq!(version(), env!("CARGO_PKG_VERSION"));
        assert!(!version().is_empty());
    }
}
