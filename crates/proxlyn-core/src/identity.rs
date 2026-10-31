//! Destination identity and hostname provenance model.
//!
//! Under transparent WFP interception, network connections carry destination IP addresses
//! and ports, but do not inherently convey the original hostname requested by the client application.
//! This module provides the [`DestinationIdentity`] abstraction to distinguish between
//! authoritative hostnames, pure IP destinations, and ambiguous or untrusted candidate hostnames.

use std::fmt;
use std::net::{IpAddr, SocketAddr};

/// Confidence level of associated hostname information.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HostnameConfidence {
    /// Untrusted or unverified (e.g. passive reverse PTR lookup, speculative DNS cache).
    Untrusted,
    /// Correlated via local DNS proxy or deterministic resolver mapping with high confidence.
    Correlated,
    /// Authoritative: explicitly supplied by the client application protocol
    /// (e.g. SOCKS5 domain ATYP 0x03, HTTP CONNECT header, or TLS SNI).
    Authoritative,
}

/// Origin or method by which hostname information was obtained.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HostnameProvenance {
    /// Explicitly provided by the protocol (SOCKS5 domain, HTTP CONNECT, etc.).
    ProtocolExplicit,
    /// Deterministically assigned via a local DNS proxy or synthetic IP allocation.
    DnsProxySynthetic,
    /// Observed passively in an external DNS query cache (may be shared or stale).
    PassiveDnsObservation,
    /// Reverse DNS (PTR) lookup (unreliable for virtual hosts and CDNs).
    ReverseDnsLookup,
    /// Manually configured or injected in test fixtures.
    Manual,
}

/// Represents the network destination identity of an outbound connection.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DestinationIdentity {
    /// Known, trustworthy hostname and port.
    Hostname {
        /// Fully qualified domain name or hostname.
        name: String,
        /// Destination port.
        port: u16,
        /// Confidence level of the hostname.
        confidence: HostnameConfidence,
        /// Provenance source of the hostname.
        provenance: HostnameProvenance,
    },
    /// Destination is strictly an IP address and port with no trustworthy hostname.
    IpOnly {
        /// Destination IP address (IPv4 or IPv6).
        ip: IpAddr,
        /// Destination port.
        port: u16,
    },
    /// Destination has an IP address and port, accompanied by an ambiguous or untrusted candidate hostname.
    IpWithAmbiguousHostname {
        /// Destination IP address.
        ip: IpAddr,
        /// Destination port.
        port: u16,
        /// Candidate hostname that cannot be authoritatively verified.
        candidate_name: String,
        /// Confidence level (typically `Untrusted`).
        confidence: HostnameConfidence,
        /// Provenance of the candidate hostname.
        provenance: HostnameProvenance,
    },
}

impl DestinationIdentity {
    /// Constructs an authoritative `DestinationIdentity` from an explicit protocol domain.
    pub fn from_explicit_domain(domain: impl Into<String>, port: u16) -> Self {
        Self::Hostname {
            name: domain.into(),
            port,
            confidence: HostnameConfidence::Authoritative,
            provenance: HostnameProvenance::ProtocolExplicit,
        }
    }

    /// Constructs a correlated `DestinationIdentity` from a verified DNS proxy or synthetic mapping.
    pub fn from_correlated_domain(domain: impl Into<String>, port: u16) -> Self {
        Self::Hostname {
            name: domain.into(),
            port,
            confidence: HostnameConfidence::Correlated,
            provenance: HostnameProvenance::DnsProxySynthetic,
        }
    }

    /// Constructs an `IpOnly` identity from a socket address.
    pub fn from_socket_addr(addr: SocketAddr) -> Self {
        Self::IpOnly {
            ip: addr.ip(),
            port: addr.port(),
        }
    }

    /// Constructs an `IpOnly` identity from an IP address and port.
    pub fn from_ip_and_port(ip: IpAddr, port: u16) -> Self {
        Self::IpOnly { ip, port }
    }

    /// Constructs an ambiguous destination with an untrusted candidate hostname.
    pub fn from_ip_with_candidate(
        ip: IpAddr,
        port: u16,
        candidate_name: impl Into<String>,
        provenance: HostnameProvenance,
    ) -> Self {
        Self::IpWithAmbiguousHostname {
            ip,
            port,
            candidate_name: candidate_name.into(),
            confidence: HostnameConfidence::Untrusted,
            provenance,
        }
    }

    /// Returns the destination port.
    pub fn port(&self) -> u16 {
        match self {
            Self::Hostname { port, .. } => *port,
            Self::IpOnly { port, .. } => *port,
            Self::IpWithAmbiguousHostname { port, .. } => *port,
        }
    }

    /// Returns the destination IP address, if present.
    pub fn ip(&self) -> Option<IpAddr> {
        match self {
            Self::Hostname { .. } => None,
            Self::IpOnly { ip, .. } => Some(*ip),
            Self::IpWithAmbiguousHostname { ip, .. } => Some(*ip),
        }
    }

    /// Returns the trusted hostname only if confidence is Correlated or Authoritative.
    ///
    /// For [`DestinationIdentity::IpOnly`] or [`DestinationIdentity::IpWithAmbiguousHostname`],
    /// this returns `None`, ensuring domain rules never match against unverified hostnames.
    pub fn trusted_hostname(&self) -> Option<&str> {
        match self {
            Self::Hostname {
                name, confidence, ..
            } if *confidence >= HostnameConfidence::Correlated => Some(name),
            _ => None,
        }
    }

    /// Returns any candidate hostname associated with this connection, regardless of trust.
    pub fn candidate_hostname(&self) -> Option<&str> {
        match self {
            Self::Hostname { name, .. } => Some(name),
            Self::IpWithAmbiguousHostname { candidate_name, .. } => Some(candidate_name),
            Self::IpOnly { .. } => None,
        }
    }

    /// Returns `true` if this destination identity has an ambiguous or untrusted hostname.
    pub fn is_ambiguous(&self) -> bool {
        matches!(self, Self::IpWithAmbiguousHostname { .. })
    }
}

impl fmt::Display for DestinationIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Hostname { name, port, .. } => write!(f, "{name}:{port}"),
            Self::IpOnly { ip, port } => write!(f, "{ip}:{port}"),
            Self::IpWithAmbiguousHostname {
                ip,
                port,
                candidate_name,
                ..
            } => {
                write!(f, "{ip}:{port} (~{candidate_name})")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    #[test]
    fn test_explicit_domain_trust() {
        let dest = DestinationIdentity::from_explicit_domain("example.com", 443);
        assert_eq!(dest.port(), 443);
        assert_eq!(dest.ip(), None);
        assert_eq!(dest.trusted_hostname(), Some("example.com"));
        assert_eq!(dest.candidate_hostname(), Some("example.com"));
        assert!(!dest.is_ambiguous());
    }

    #[test]
    fn test_correlated_domain_trust() {
        let dest = DestinationIdentity::from_correlated_domain("api.service.internal", 8080);
        assert_eq!(dest.trusted_hostname(), Some("api.service.internal"));
        assert!(!dest.is_ambiguous());
    }

    #[test]
    fn test_ip_only_destination() {
        let ip = IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34));
        let dest = DestinationIdentity::from_ip_and_port(ip, 80);
        assert_eq!(dest.port(), 80);
        assert_eq!(dest.ip(), Some(ip));
        assert_eq!(dest.trusted_hostname(), None);
        assert_eq!(dest.candidate_hostname(), None);
        assert!(!dest.is_ambiguous());
    }

    #[test]
    fn test_ambiguous_hostname_untrusted() {
        let ip = IpAddr::V4(Ipv4Addr::new(104, 26, 10, 1));
        let dest = DestinationIdentity::from_ip_with_candidate(
            ip,
            443,
            "suspicious.example.com",
            HostnameProvenance::PassiveDnsObservation,
        );
        assert_eq!(dest.port(), 443);
        assert_eq!(dest.ip(), Some(ip));
        // Trusted hostname MUST be None to prevent false domain rule matches
        assert_eq!(dest.trusted_hostname(), None);
        // Candidate hostname is available for logging/diagnostics
        assert_eq!(dest.candidate_hostname(), Some("suspicious.example.com"));
        assert!(dest.is_ambiguous());
    }

    #[test]
    fn test_ipv6_destination() {
        let ip = IpAddr::V6(Ipv6Addr::LOCALHOST);
        let dest = DestinationIdentity::from_ip_and_port(ip, 9050);
        assert_eq!(dest.ip(), Some(ip));
        assert_eq!(dest.port(), 9050);
    }
}
