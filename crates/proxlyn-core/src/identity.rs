//! Destination identity, application identity, and hostname trust model.
//!
//! Under transparent WFP interception, network connections carry destination IP addresses
//! and ports, but do not inherently convey the original hostname requested by the client application.
//! Furthermore, Windows applications can be invoked via varying path aliases, symlinks, and short names.
//!
//! This module provides:
//! - [`DestinationIdentity`]: Preserves both the destination IP endpoint and any observed hostname information.
//! - [`HostnameObservation`]: Enforces a strict trust boundary rejecting forged or inconsistent confidence levels.
//! - [`ApplicationIdentity`]: Provides case-insensitive Windows path normalization and process identity attribution.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

/// Errors arising during identity construction or validation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdentityError {
    /// The specified domain name is syntactically invalid.
    #[error("Invalid domain name: {0}")]
    InvalidDomain(String),

    /// The requested confidence level is incompatible with the hostname provenance.
    #[error("Inconsistent trust: provenance {provenance:?} cannot have confidence {confidence:?}")]
    InconsistentTrust {
        /// The origin of the hostname observation.
        provenance: HostnameProvenance,
        /// The rejected confidence level.
        confidence: HostnameConfidence,
    },

    /// The destination port is invalid (e.g. port 0).
    #[error("Invalid destination port: 0")]
    InvalidPort,

    /// Neither an IP address nor a hostname was provided for destination identity.
    #[error("Destination identity requires at least an IP endpoint or a hostname")]
    MissingEndpointAndHostname,
}

/// Confidence level of associated hostname information.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HostnameConfidence {
    /// Untrusted or unverified (e.g. passive reverse PTR lookup, speculative DNS cache, ad-hoc manual input).
    Untrusted,
    /// Correlated via local DNS proxy or deterministic resolver mapping with verified confidence.
    Correlated,
    /// Client-declared: explicitly supplied by the client application protocol
    /// (e.g. SOCKS5 domain ATYP 0x03 or HTTP CONNECT header), or administrator configuration.
    ///
    /// # Security Boundary: Routing Eligibility vs. Cryptographic Authentication
    /// Client-declared and administrator-configured hostnames indicate that a destination is
    /// eligible for domain-based routing rule evaluation. They do **not** represent
    /// cryptographically authenticated server identities, which require end-to-end TLS
    /// certificate chain validation against a trusted root store.
    ClientDeclared,
}

/// Origin or method by which hostname information was obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostnameProvenance {
    /// Explicitly provided by the client application protocol (SOCKS5 domain ATYP 0x03, HTTP CONNECT).
    /// Authorized only for protocol decoder components handling explicit client requests.
    ProtocolDeclared,
    /// Deterministically assigned via a local DNS proxy or synthetic IP allocation (Milestone 4).
    /// Authorized only for local DNS mapping components; does not imply cryptographic DNSSEC verification.
    DnsProxySynthetic,
    /// Observed passively in an external DNS query cache (may be shared or stale).
    /// Strictly constrained to [`HostnameConfidence::Untrusted`].
    PassiveDnsObservation,
    /// Reverse DNS (PTR) lookup (unreliable for virtual hosts and CDNs).
    /// Strictly constrained to [`HostnameConfidence::Untrusted`].
    ReverseDnsLookup,
    /// Ad-hoc or unverified manual observation.
    /// Strictly constrained to [`HostnameConfidence::Untrusted`] to prevent arbitrary trust escalation.
    Manual,
    /// Statically configured by authorized local administrative policy or rule definition.
    /// Authorized for routing rule evaluation; does not represent cryptographically authenticated identity.
    AdminConfigured,
}

/// A validated hostname observation with strict provenance and confidence invariants.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HostnameObservation {
    name: String,
    confidence: HostnameConfidence,
    provenance: HostnameProvenance,
}

impl HostnameObservation {
    /// Validates domain name syntax.
    fn validate_domain(name: &str) -> Result<String, IdentityError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(IdentityError::InvalidDomain(
                "Domain cannot be empty".to_string(),
            ));
        }
        if trimmed.len() > 255 {
            return Err(IdentityError::InvalidDomain(
                "Domain exceeds maximum length of 255 octets".to_string(),
            ));
        }
        if trimmed.starts_with('.') || trimmed.ends_with('.') {
            return Err(IdentityError::InvalidDomain(
                "Domain cannot begin or end with a dot".to_string(),
            ));
        }
        if trimmed.contains("..") {
            return Err(IdentityError::InvalidDomain(
                "Domain cannot contain consecutive dots".to_string(),
            ));
        }
        // Verify valid domain characters (ASCII alphanumeric, hyphen, dot, wildcard prefix)
        for ch in trimmed.chars() {
            if !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '.' || ch == '_') {
                return Err(IdentityError::InvalidDomain(format!(
                    "Domain contains invalid character: {ch}"
                )));
            }
        }
        Ok(trimmed.to_ascii_lowercase())
    }

    /// Constructs a validated `HostnameObservation`, enforcing provenance and confidence invariants.
    ///
    /// # Trust Boundaries
    /// - `PassiveDnsObservation`, `ReverseDnsLookup`, and `Manual` are restricted to [`HostnameConfidence::Untrusted`].
    ///   Any attempt to construct trusted observations via these origins returns [`IdentityError::InconsistentTrust`].
    /// - `ProtocolDeclared` allows up to [`HostnameConfidence::ClientDeclared`].
    /// - `DnsProxySynthetic` allows up to [`HostnameConfidence::Correlated`].
    /// - `AdminConfigured` allows up to [`HostnameConfidence::ClientDeclared`].
    pub fn new(
        name: impl Into<String>,
        provenance: HostnameProvenance,
        confidence: HostnameConfidence,
    ) -> Result<Self, IdentityError> {
        let validated_name = Self::validate_domain(&name.into())?;

        // Enforce strict trust boundaries:
        // Passive observation, reverse DNS, and ad-hoc manual input can NEVER be ClientDeclared or Correlated
        match provenance {
            HostnameProvenance::PassiveDnsObservation
            | HostnameProvenance::ReverseDnsLookup
            | HostnameProvenance::Manual => {
                if confidence > HostnameConfidence::Untrusted {
                    return Err(IdentityError::InconsistentTrust {
                        provenance,
                        confidence,
                    });
                }
            }
            HostnameProvenance::ProtocolDeclared => {
                // Protocol-declared can be ClientDeclared or Untrusted (if caller explicitly demoted it)
                if confidence > HostnameConfidence::ClientDeclared {
                    return Err(IdentityError::InconsistentTrust {
                        provenance,
                        confidence,
                    });
                }
            }
            HostnameProvenance::DnsProxySynthetic => {
                if confidence > HostnameConfidence::Correlated {
                    return Err(IdentityError::InconsistentTrust {
                        provenance,
                        confidence,
                    });
                }
            }
            HostnameProvenance::AdminConfigured => {
                if confidence > HostnameConfidence::ClientDeclared {
                    return Err(IdentityError::InconsistentTrust {
                        provenance,
                        confidence,
                    });
                }
            }
        }

        Ok(Self {
            name: validated_name,
            confidence,
            provenance,
        })
    }

    /// Constructs a client-declared hostname (e.g. SOCKS5 domain ATYP 0x03 or HTTP CONNECT).
    ///
    /// Authorized only for protocol decoders parsing explicit application connection requests.
    pub fn new_client_declared(name: impl Into<String>) -> Result<Self, IdentityError> {
        Self::new(
            name,
            HostnameProvenance::ProtocolDeclared,
            HostnameConfidence::ClientDeclared,
        )
    }

    /// Constructs a correlated hostname from a local DNS proxy or synthetic IP mapping.
    ///
    /// Authorized only for the local DNS proxy subsystem. Does not imply external DNSSEC verification.
    pub fn new_dns_correlated(name: impl Into<String>) -> Result<Self, IdentityError> {
        Self::new(
            name,
            HostnameProvenance::DnsProxySynthetic,
            HostnameConfidence::Correlated,
        )
    }

    /// Constructs a statically configured hostname observation authorized by administrative policy.
    ///
    /// Authorized for explicit administrative routing rules and static profile configurations.
    pub fn new_admin_configured(name: impl Into<String>) -> Result<Self, IdentityError> {
        Self::new(
            name,
            HostnameProvenance::AdminConfigured,
            HostnameConfidence::ClientDeclared,
        )
    }

    /// Constructs an untrusted candidate hostname observation (e.g. from passive DNS or reverse PTR).
    pub fn new_untrusted(
        name: impl Into<String>,
        provenance: HostnameProvenance,
    ) -> Result<Self, IdentityError> {
        Self::new(name, provenance, HostnameConfidence::Untrusted)
    }

    /// Returns the raw hostname string.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the trusted hostname only if confidence is Correlated or ClientDeclared.
    /// Returns `None` if confidence is Untrusted.
    pub fn trusted_name(&self) -> Option<&str> {
        if self.confidence >= HostnameConfidence::Correlated {
            Some(&self.name)
        } else {
            None
        }
    }

    /// Returns the confidence level of this hostname observation.
    pub fn confidence(&self) -> HostnameConfidence {
        self.confidence
    }

    /// Returns the provenance source of this hostname observation.
    pub fn provenance(&self) -> HostnameProvenance {
        self.provenance
    }

    /// Returns `true` if this observation is untrusted or ambiguous.
    pub fn is_ambiguous(&self) -> bool {
        self.confidence == HostnameConfidence::Untrusted
    }
}

/// Categorizes the resolution nature and origin intent of a destination endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EndpointResolution {
    /// Destination was intentionally targeted as a raw IP address (e.g. direct socket connect).
    #[default]
    IntentionalIp,
    /// Destination resulted from transparent interception where the original hostname was missing or unresolvable.
    MissingHostname,
}

/// Represents the network destination identity of an outbound connection.
///
/// Unlike mutually exclusive representations, `DestinationIdentity` simultaneously preserves:
/// 1. The target IP endpoint address (`endpoint_ip`), if known or resolved.
/// 2. The destination port (`port`).
/// 3. The hostname observation (`hostname`), if declared or observed.
/// 4. The endpoint resolution nature ([`EndpointResolution`]) distinguishing intentional IP targets
///    from intercepted flows with missing hostname metadata.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DestinationIdentity {
    endpoint_ip: Option<IpAddr>,
    port: u16,
    hostname: Option<HostnameObservation>,
    resolution: EndpointResolution,
}

impl DestinationIdentity {
    /// Creates a `DestinationIdentity` with default intentional IP resolution.
    pub fn new(
        endpoint_ip: Option<IpAddr>,
        port: u16,
        hostname: Option<HostnameObservation>,
    ) -> Result<Self, IdentityError> {
        Self::with_resolution(
            endpoint_ip,
            port,
            hostname,
            EndpointResolution::IntentionalIp,
        )
    }

    /// Creates a `DestinationIdentity` with explicit endpoint resolution nature.
    pub fn with_resolution(
        endpoint_ip: Option<IpAddr>,
        port: u16,
        hostname: Option<HostnameObservation>,
        resolution: EndpointResolution,
    ) -> Result<Self, IdentityError> {
        if port == 0 {
            return Err(IdentityError::InvalidPort);
        }
        if endpoint_ip.is_none() && hostname.is_none() {
            return Err(IdentityError::MissingEndpointAndHostname);
        }
        Ok(Self {
            endpoint_ip,
            port,
            hostname,
            resolution,
        })
    }

    /// Constructs an identity intentionally targeted by raw IP address and port (no hostname requested).
    pub fn from_intentional_ip(ip: IpAddr, port: u16) -> Result<Self, IdentityError> {
        Self::with_resolution(Some(ip), port, None, EndpointResolution::IntentionalIp)
    }

    /// Constructs an identity from transparent interception where hostname information was required but missing.
    pub fn from_intercepted_ip_missing_hostname(
        ip: IpAddr,
        port: u16,
    ) -> Result<Self, IdentityError> {
        Self::with_resolution(Some(ip), port, None, EndpointResolution::MissingHostname)
    }

    /// Constructs an identity with strictly an IP address and port (defaults to intentional IP).
    pub fn from_ip_and_port(ip: IpAddr, port: u16) -> Result<Self, IdentityError> {
        Self::from_intentional_ip(ip, port)
    }

    /// Convenience constructor for client-declared domains without pre-resolved IP.
    pub fn from_explicit_domain(domain: impl Into<String>, port: u16) -> Self {
        Self::from_client_declared(domain, port, None).expect("Valid domain")
    }

    /// Convenience constructor for correlated domains without pre-resolved IP.
    pub fn from_correlated_domain(domain: impl Into<String>, port: u16) -> Self {
        let obs = HostnameObservation::new_dns_correlated(domain).expect("Valid domain");
        Self::new(None, port, Some(obs)).expect("Valid destination")
    }

    /// Convenience constructor for IP with untrusted candidate hostname.
    pub fn from_ip_with_candidate(
        ip: IpAddr,
        port: u16,
        candidate_name: impl Into<String>,
        provenance: HostnameProvenance,
    ) -> Self {
        Self::from_ip_with_untrusted_candidate(ip, port, candidate_name, provenance)
            .expect("Valid observation")
    }

    /// Constructs an identity from a standard socket address.
    pub fn from_socket_addr(addr: SocketAddr) -> Self {
        Self {
            endpoint_ip: Some(addr.ip()),
            port: addr.port(),
            hostname: None,
            resolution: EndpointResolution::IntentionalIp,
        }
    }

    /// Constructs an identity with a client-declared domain name and an optional pre-resolved IP.
    pub fn from_client_declared(
        domain: impl Into<String>,
        port: u16,
        resolved_ip: Option<IpAddr>,
    ) -> Result<Self, IdentityError> {
        let obs = HostnameObservation::new_client_declared(domain)?;
        Self::new(resolved_ip, port, Some(obs))
    }

    /// Constructs an identity with an administrator-configured domain name and an optional pre-resolved IP.
    pub fn from_admin_configured(
        domain: impl Into<String>,
        port: u16,
        resolved_ip: Option<IpAddr>,
    ) -> Result<Self, IdentityError> {
        let obs = HostnameObservation::new_admin_configured(domain)?;
        Self::new(resolved_ip, port, Some(obs))
    }

    /// Constructs an identity from a verified DNS proxy or synthetic IP mapping.
    pub fn from_dns_correlated(
        ip: IpAddr,
        port: u16,
        domain: impl Into<String>,
    ) -> Result<Self, IdentityError> {
        let obs = HostnameObservation::new_dns_correlated(domain)?;
        Self::new(Some(ip), port, Some(obs))
    }

    /// Constructs an identity with an IP endpoint and an untrusted candidate hostname.
    pub fn from_ip_with_untrusted_candidate(
        ip: IpAddr,
        port: u16,
        candidate: impl Into<String>,
        provenance: HostnameProvenance,
    ) -> Result<Self, IdentityError> {
        let obs = HostnameObservation::new_untrusted(candidate, provenance)?;
        Self::new(Some(ip), port, Some(obs))
    }

    /// Returns the destination port.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Returns the destination IP address, if known.
    pub fn ip(&self) -> Option<IpAddr> {
        self.endpoint_ip
    }

    /// Returns the underlying hostname observation, if present.
    pub fn hostname_observation(&self) -> Option<&HostnameObservation> {
        self.hostname.as_ref()
    }

    /// Returns the trusted hostname string, or `None` if absent or untrusted.
    pub fn trusted_hostname(&self) -> Option<&str> {
        self.hostname.as_ref().and_then(|h| h.trusted_name())
    }

    /// Returns any candidate hostname associated with this connection, regardless of trust.
    pub fn candidate_hostname(&self) -> Option<&str> {
        self.hostname.as_ref().map(|h| h.name())
    }

    /// Returns the resolution nature of this destination endpoint.
    pub fn resolution(&self) -> EndpointResolution {
        self.resolution
    }

    /// Returns `true` if this destination was intentionally targeted by raw IP address.
    pub fn is_intentional_ip(&self) -> bool {
        self.endpoint_ip.is_some()
            && self.hostname.is_none()
            && self.resolution == EndpointResolution::IntentionalIp
    }

    /// Returns `true` if this destination represents an intercepted flow where hostname information is missing.
    pub fn is_missing_hostname(&self) -> bool {
        self.hostname.is_none() && self.resolution == EndpointResolution::MissingHostname
    }

    /// Returns `true` if the identity possesses a verified or client-declared trusted hostname.
    pub fn has_trusted_hostname(&self) -> bool {
        self.trusted_hostname().is_some()
    }

    /// Returns `true` if the connection has an untrusted or ambiguous hostname observation.
    pub fn is_ambiguous(&self) -> bool {
        self.hostname.as_ref().is_some_and(|h| h.is_ambiguous())
    }

    /// Returns `true` if the identity contains a known IP endpoint.
    pub fn has_ip(&self) -> bool {
        self.endpoint_ip.is_some()
    }

    /// Returns `true` if the identity contains a hostname observation.
    pub fn has_hostname(&self) -> bool {
        self.hostname.is_some()
    }

    /// Returns `true` if the identity simultaneously preserves both an IP endpoint and a hostname.
    pub fn has_both_ip_and_hostname(&self) -> bool {
        self.endpoint_ip.is_some() && self.hostname.is_some()
    }
}

impl fmt::Display for DestinationIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.endpoint_ip, &self.hostname) {
            (Some(ip), Some(host)) => {
                if host.is_ambiguous() {
                    write!(f, "{ip}:{} (~{})", self.port, host.name())
                } else {
                    write!(f, "{} ({ip}:{})", host.name(), self.port)
                }
            }
            (Some(ip), None) => write!(f, "{ip}:{}", self.port),
            (None, Some(host)) => write!(f, "{}:{}", host.name(), self.port),
            (None, None) => write!(f, "<empty>:{}", self.port),
        }
    }
}

/// Normalizes a Windows filesystem path for deterministic case-insensitive comparison.
pub fn normalize_windows_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    let path_str = path.to_string_lossy();
    // Normalize path separators: convert forward slashes to backslashes
    let sanitized = path_str.replace('/', "\\");
    // Windows file paths are case-insensitive; fold ASCII characters to lowercase
    normalized.push(sanitized.to_ascii_lowercase());
    normalized
}

/// Represents the execution identity of a Windows application process.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ApplicationIdentity {
    binary_name: Option<String>,
    normalized_path: Option<PathBuf>,
    process_id: Option<u32>,
}

impl ApplicationIdentity {
    /// Constructs an `ApplicationIdentity` from an executable binary name (e.g. `curl.exe`).
    pub fn from_binary_name(name: impl AsRef<str>) -> Self {
        let name_str = name.as_ref().trim().to_ascii_lowercase();
        Self {
            binary_name: if name_str.is_empty() {
                None
            } else {
                Some(name_str)
            },
            normalized_path: None,
            process_id: None,
        }
    }

    /// Constructs an `ApplicationIdentity` from a filesystem path.
    pub fn from_path(path: impl AsRef<Path>) -> Self {
        let p = path.as_ref();
        let binary_name = p
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.trim().to_ascii_lowercase());
        let normalized = Some(normalize_windows_path(p));

        Self {
            binary_name,
            normalized_path: normalized,
            process_id: None,
        }
    }

    /// Constructs an `ApplicationIdentity` with process metadata.
    pub fn from_process(pid: u32, path: Option<&Path>) -> Self {
        let mut id = path.map(Self::from_path).unwrap_or_else(|| Self {
            binary_name: None,
            normalized_path: None,
            process_id: None,
        });
        id.process_id = Some(pid);
        id
    }

    /// Returns the lowercase executable binary name, if known.
    pub fn binary_name(&self) -> Option<&str> {
        self.binary_name.as_deref()
    }

    /// Returns the normalized lowercase path, if known.
    pub fn normalized_path(&self) -> Option<&Path> {
        self.normalized_path.as_deref()
    }

    /// Returns the originating Windows Process ID (PID), if known.
    pub fn process_id(&self) -> Option<u32> {
        self.process_id
    }

    /// Evaluates if this application identity matches a binary name (case-insensitive).
    pub fn matches_binary_name(&self, expected: &str) -> bool {
        if let Some(name) = &self.binary_name {
            name.eq_ignore_ascii_case(expected.trim())
        } else {
            false
        }
    }

    /// Evaluates if this application identity matches a path (case and separator normalized).
    pub fn matches_path(&self, expected: &Path) -> bool {
        if let Some(norm_path) = &self.normalized_path {
            let expected_norm = normalize_windows_path(expected);
            norm_path == &expected_norm
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    #[test]
    fn test_destination_identity_preserves_both_ip_and_hostname() {
        let ip = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 5));
        let dest = DestinationIdentity::from_client_declared("api.example.com", 443, Some(ip))
            .expect("Valid destination");

        assert_eq!(dest.port(), 443);
        assert_eq!(dest.ip(), Some(ip));
        assert_eq!(dest.trusted_hostname(), Some("api.example.com"));
        assert_eq!(dest.candidate_hostname(), Some("api.example.com"));
        assert!(dest.has_ip());
        assert!(dest.has_hostname());
        assert!(dest.has_both_ip_and_hostname());
        assert!(!dest.is_ambiguous());
    }

    #[test]
    fn test_trust_boundary_rejects_inconsistent_confidence() {
        // Reverse DNS cannot claim ClientDeclared confidence
        let err = HostnameObservation::new(
            "example.com",
            HostnameProvenance::ReverseDnsLookup,
            HostnameConfidence::ClientDeclared,
        )
        .unwrap_err();

        match err {
            IdentityError::InconsistentTrust {
                provenance,
                confidence,
            } => {
                assert_eq!(provenance, HostnameProvenance::ReverseDnsLookup);
                assert_eq!(confidence, HostnameConfidence::ClientDeclared);
            }
            other => panic!("Unexpected error: {other:?}"),
        }

        // Passive DNS cannot claim Correlated confidence
        let err2 = HostnameObservation::new(
            "example.com",
            HostnameProvenance::PassiveDnsObservation,
            HostnameConfidence::Correlated,
        )
        .unwrap_err();
        assert!(matches!(err2, IdentityError::InconsistentTrust { .. }));

        // Manual provenance CANNOT claim ClientDeclared or Correlated (blocks loophole)
        let err_manual_client = HostnameObservation::new(
            "example.com",
            HostnameProvenance::Manual,
            HostnameConfidence::ClientDeclared,
        )
        .unwrap_err();
        assert_eq!(
            err_manual_client,
            IdentityError::InconsistentTrust {
                provenance: HostnameProvenance::Manual,
                confidence: HostnameConfidence::ClientDeclared,
            }
        );

        let err_manual_corr = HostnameObservation::new(
            "example.com",
            HostnameProvenance::Manual,
            HostnameConfidence::Correlated,
        )
        .unwrap_err();
        assert_eq!(
            err_manual_corr,
            IdentityError::InconsistentTrust {
                provenance: HostnameProvenance::Manual,
                confidence: HostnameConfidence::Correlated,
            }
        );

        // Manual with Untrusted is permitted
        let manual_untrusted = HostnameObservation::new(
            "example.com",
            HostnameProvenance::Manual,
            HostnameConfidence::Untrusted,
        )
        .expect("Valid untrusted manual observation");
        assert!(manual_untrusted.is_ambiguous());
        assert_eq!(manual_untrusted.trusted_name(), None);

        // Admin-configured is authorized and trusted
        let admin_obs = HostnameObservation::new_admin_configured("admin.internal")
            .expect("Valid admin configuration");
        assert_eq!(admin_obs.trusted_name(), Some("admin.internal"));
        assert_eq!(admin_obs.provenance(), HostnameProvenance::AdminConfigured);
        assert_eq!(admin_obs.confidence(), HostnameConfidence::ClientDeclared);

        let admin_dest = DestinationIdentity::from_admin_configured("admin.internal", 443, None)
            .expect("Valid admin destination");
        assert_eq!(admin_dest.trusted_hostname(), Some("admin.internal"));
    }

    #[test]
    fn test_invalid_domain_syntax_rejected() {
        assert!(matches!(
            HostnameObservation::new_client_declared(""),
            Err(IdentityError::InvalidDomain(_))
        ));
        assert!(matches!(
            HostnameObservation::new_client_declared(".example.com"),
            Err(IdentityError::InvalidDomain(_))
        ));
        assert!(matches!(
            HostnameObservation::new_client_declared("example..com"),
            Err(IdentityError::InvalidDomain(_))
        ));
        assert!(matches!(
            HostnameObservation::new_client_declared("exam ple.com"),
            Err(IdentityError::InvalidDomain(_))
        ));
    }

    #[test]
    fn test_untrusted_candidate_does_not_produce_trusted_hostname() {
        let ip = IpAddr::V4(Ipv4Addr::new(104, 26, 10, 1));
        let dest = DestinationIdentity::from_ip_with_untrusted_candidate(
            ip,
            443,
            "login.bank.com",
            HostnameProvenance::PassiveDnsObservation,
        )
        .expect("Valid observation");

        assert_eq!(dest.ip(), Some(ip));
        assert_eq!(dest.trusted_hostname(), None);
        assert_eq!(dest.candidate_hostname(), Some("login.bank.com"));
        assert!(dest.is_ambiguous());
    }

    #[test]
    fn test_application_identity_windows_normalization() {
        let path1 = Path::new("C:\\Program Files\\App\\Tool.EXE");
        let path2 = Path::new("c:/program files/app/tool.exe");

        let app1 = ApplicationIdentity::from_path(path1);
        let app2 = ApplicationIdentity::from_path(path2);

        assert_eq!(app1.binary_name(), Some("tool.exe"));
        assert_eq!(app2.binary_name(), Some("tool.exe"));
        assert!(app1.matches_binary_name("TOOL.exe"));
        assert!(app1.matches_path(path2));
        assert!(app2.matches_path(path1));
    }

    #[test]
    fn test_destination_identity_invalid_port() {
        let ip = IpAddr::V6(Ipv6Addr::LOCALHOST);
        let err = DestinationIdentity::from_ip_and_port(ip, 0).unwrap_err();
        assert_eq!(err, IdentityError::InvalidPort);
    }
}
