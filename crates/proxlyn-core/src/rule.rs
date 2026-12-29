//! Sequential rule evaluation engine and matching contracts.
//!
//! Evaluates outbound connections against ordered user rules based on application,
//! destination identity ([`DestinationIdentity`]), and port ranges.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};

use crate::identity::{normalize_windows_path, ApplicationIdentity, DestinationIdentity};
use crate::protocol::ProxyConfig;

/// Errors arising during rule specification or validation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RuleValidationError {
    /// Rule name cannot be empty.
    #[error("Rule name cannot be empty")]
    EmptyRuleName,

    /// Domain pattern syntax is invalid.
    #[error("Invalid domain pattern '{0}': {1}")]
    InvalidDomainPattern(String, String),

    /// Port 0 is invalid for socket routing rules.
    #[error("Invalid port: 0")]
    ZeroPort,

    /// Reversed port range (min > max).
    #[error("Reversed port range: min ({min}) > max ({max})")]
    ReversedPortRange {
        /// Lower port boundary.
        min: u16,
        /// Upper port boundary.
        max: u16,
    },

    /// Invalid CIDR network specification.
    #[error("Invalid CIDR prefix: {0}")]
    InvalidCidr(String),

    /// Referenced proxy ID is not registered in the proxy pool.
    #[error("Referenced proxy ID {0} is not registered in the proxy pool")]
    UnknownProxyId(u32),

    /// Application matcher specification is invalid.
    #[error("Invalid application specification: {0}")]
    InvalidApplication(String),

    /// Dangling proxy reference in policy configuration or rule action.
    #[error("Dangling proxy reference in {location}: proxy ID {proxy_id} is not registered")]
    DanglingProxyReference {
        /// Where the dangling proxy reference occurred.
        location: &'static str,
        /// The unregistered proxy ID.
        proxy_id: u32,
    },
}

/// IP network CIDR representation for IPv4 and IPv6 matching.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum IpNetworkMatcher {
    /// Exact IP address.
    Exact(IpAddr),
    /// IPv4 CIDR prefix (network, prefix length).
    Ipv4Net(Ipv4Addr, u8),
    /// IPv6 CIDR prefix (network, prefix length).
    Ipv6Net(Ipv6Addr, u8),
}

impl IpNetworkMatcher {
    /// Validates the network matcher prefix length invariants.
    pub fn validate(&self) -> Result<(), RuleValidationError> {
        match self {
            Self::Exact(_) => Ok(()),
            Self::Ipv4Net(_, prefix) => {
                if *prefix > 32 {
                    Err(RuleValidationError::InvalidCidr(format!(
                        "IPv4 prefix {prefix} exceeds 32"
                    )))
                } else {
                    Ok(())
                }
            }
            Self::Ipv6Net(_, prefix) => {
                if *prefix > 128 {
                    Err(RuleValidationError::InvalidCidr(format!(
                        "IPv6 prefix {prefix} exceeds 128"
                    )))
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Parses an IPv4 or IPv6 CIDR string such as `192.168.1.0/24` or `fd00::/8`.
    pub fn parse_cidr(s: &str) -> Result<Self, RuleValidationError> {
        let (ip_str, prefix_str) = s
            .split_once('/')
            .ok_or_else(|| RuleValidationError::InvalidCidr(format!("{s} missing '/'")))?;

        let prefix: u8 = prefix_str.parse().map_err(|_| {
            RuleValidationError::InvalidCidr(format!("Invalid prefix '{prefix_str}'"))
        })?;

        if let Ok(ipv4) = ip_str.parse::<Ipv4Addr>() {
            if prefix <= 32 {
                return Ok(Self::Ipv4Net(ipv4, prefix));
            } else {
                return Err(RuleValidationError::InvalidCidr(format!(
                    "IPv4 prefix {prefix} exceeds 32"
                )));
            }
        } else if let Ok(ipv6) = ip_str.parse::<Ipv6Addr>() {
            if prefix <= 128 {
                return Ok(Self::Ipv6Net(ipv6, prefix));
            } else {
                return Err(RuleValidationError::InvalidCidr(format!(
                    "IPv6 prefix {prefix} exceeds 128"
                )));
            }
        }

        Err(RuleValidationError::InvalidCidr(format!(
            "Invalid IP address '{ip_str}' in CIDR"
        )))
    }

    /// Tests if an IP address falls within the specified network.
    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self, ip) {
            (Self::Exact(expected), actual) => *expected == actual,
            (Self::Ipv4Net(net, prefix), IpAddr::V4(actual)) => {
                if *prefix > 32 {
                    return false;
                }
                let mask = if *prefix == 0 {
                    0u32
                } else {
                    !0u32 << (32 - *prefix)
                };
                let net_u32 = u32::from(*net) & mask;
                let actual_u32 = u32::from(actual) & mask;
                net_u32 == actual_u32
            }
            (Self::Ipv6Net(net, prefix), IpAddr::V6(actual)) => {
                if *prefix > 128 {
                    return false;
                }
                let mask = if *prefix == 0 {
                    0u128
                } else {
                    !0u128 << (128 - *prefix)
                };
                let net_u128 = u128::from(*net) & mask;
                let actual_u128 = u128::from(actual) & mask;
                net_u128 == actual_u128
            }
            _ => false,
        }
    }
}

/// Policy governing whether wildcard domain patterns match their apex domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WildcardApexPolicy {
    /// `*.example.com` matches both `sub.example.com` and the apex root `example.com`.
    #[default]
    IncludeApex,
    /// `*.example.com` strictly matches subdomains (e.g. `sub.example.com`), rejecting `example.com`.
    SubdomainsOnly,
}

/// Domain pattern matcher supporting exact names and wildcard subdomains.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DomainPattern {
    /// Matches any hostname.
    Any,
    /// Exact match (case-insensitive), e.g. `example.com`.
    Exact(String),
    /// Wildcard suffix match with explicit apex policy.
    Wildcard {
        /// The suffix to match against.
        suffix: String,
        /// Apex domain matching behavior.
        apex_policy: WildcardApexPolicy,
    },
}

impl DomainPattern {
    /// Parses and validates a domain pattern string using the default apex policy ([`WildcardApexPolicy::IncludeApex`]).
    pub fn parse(s: &str) -> Result<Self, RuleValidationError> {
        Self::parse_with_apex_policy(s, WildcardApexPolicy::IncludeApex)
    }

    /// Parses and validates a domain pattern string with an explicit [`WildcardApexPolicy`].
    pub fn parse_with_apex_policy(
        s: &str,
        apex_policy: WildcardApexPolicy,
    ) -> Result<Self, RuleValidationError> {
        let trimmed = s.trim().to_ascii_lowercase();
        if trimmed.is_empty() {
            return Err(RuleValidationError::InvalidDomainPattern(
                s.to_string(),
                "Pattern cannot be empty".to_string(),
            ));
        }

        if trimmed == "*" {
            return Ok(Self::Any);
        }

        if trimmed.starts_with('*') {
            if let Some(suffix) = trimmed.strip_prefix("*.") {
                if suffix.is_empty() {
                    return Err(RuleValidationError::InvalidDomainPattern(
                        s.to_string(),
                        "Wildcard prefix '*.' must be followed by a domain suffix".to_string(),
                    ));
                }
                Self::validate_domain_chars(suffix, s)?;
                return Ok(Self::Wildcard {
                    suffix: suffix.to_string(),
                    apex_policy,
                });
            } else {
                return Err(RuleValidationError::InvalidDomainPattern(
                    s.to_string(),
                    "Wildcard patterns must use '*.' prefix (e.g. '*.example.com')".to_string(),
                ));
            }
        }

        Self::validate_domain_chars(&trimmed, s)?;
        Ok(Self::Exact(trimmed))
    }

    fn validate_domain_chars(domain: &str, raw: &str) -> Result<(), RuleValidationError> {
        if domain.len() > 255 {
            return Err(RuleValidationError::InvalidDomainPattern(
                raw.to_string(),
                "Domain exceeds maximum length of 255 octets".to_string(),
            ));
        }
        if domain.starts_with('.') || domain.ends_with('.') {
            return Err(RuleValidationError::InvalidDomainPattern(
                raw.to_string(),
                "Domain cannot begin or end with a dot".to_string(),
            ));
        }
        if domain.contains("..") {
            return Err(RuleValidationError::InvalidDomainPattern(
                raw.to_string(),
                "Domain cannot contain consecutive dots".to_string(),
            ));
        }
        for ch in domain.chars() {
            if !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '.' || ch == '_') {
                return Err(RuleValidationError::InvalidDomainPattern(
                    raw.to_string(),
                    format!("Domain contains invalid character '{ch}'"),
                ));
            }
        }
        Ok(())
    }

    /// Validates the domain pattern invariants.
    pub fn validate(&self) -> Result<(), RuleValidationError> {
        match self {
            Self::Any => Ok(()),
            Self::Exact(domain) => {
                let trimmed = domain.trim();
                if trimmed.is_empty() {
                    return Err(RuleValidationError::InvalidDomainPattern(
                        domain.clone(),
                        "Pattern cannot be empty".to_string(),
                    ));
                }
                Self::validate_domain_chars(trimmed, domain)
            }
            Self::Wildcard { suffix, .. } => {
                let trimmed = suffix.trim();
                if trimmed.is_empty() {
                    return Err(RuleValidationError::InvalidDomainPattern(
                        suffix.clone(),
                        "Wildcard suffix cannot be empty".to_string(),
                    ));
                }
                Self::validate_domain_chars(trimmed, suffix)
            }
        }
    }

    /// Evaluates whether a candidate hostname matches this pattern.
    pub fn matches(&self, hostname: &str) -> bool {
        let host = hostname.trim().to_ascii_lowercase();
        match self {
            Self::Any => true,
            Self::Exact(expected) => host == *expected,
            Self::Wildcard {
                suffix,
                apex_policy,
            } => {
                if host == *suffix {
                    *apex_policy == WildcardApexPolicy::IncludeApex
                } else if let Some(prefix) = host.strip_suffix(suffix.as_str()) {
                    prefix.ends_with('.')
                } else {
                    false
                }
            }
        }
    }
}

/// Outcome of evaluating a rule or matcher against a connection context.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MatchOutcome {
    /// The matcher definitely matched the connection context.
    Match,
    /// The matcher definitely did not match (verified non-membership).
    NoMatch,
    /// The matcher cannot determine membership because required hostname information is missing or ambiguous.
    Indeterminate,
}

/// Destination target criteria for rule evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TargetMatcher {
    /// Matches any destination.
    Any,
    /// Matches trusted hostnames against a domain pattern.
    Domain(DomainPattern),
    /// Matches exact IP addresses or CIDR subnets.
    Ip(IpNetworkMatcher),
}

impl TargetMatcher {
    /// Validates the target matcher criteria.
    pub fn validate(&self) -> Result<(), RuleValidationError> {
        match self {
            Self::Any => Ok(()),
            Self::Domain(pattern) => pattern.validate(),
            Self::Ip(net) => net.validate(),
        }
    }

    /// Evaluates this matcher against a [`DestinationIdentity`] with explicit indeterminate awareness.
    ///
    /// # Safety and Incomplete-Destination Semantics
    /// - `Domain`:
    ///   - If `destination.has_trusted_hostname()`: evaluates pattern against trusted hostname (`Match` or `NoMatch`).
    ///   - If `destination.is_intentional_ip()`: client explicitly targeted raw IP, yielding verified `NoMatch`.
    ///   - If `destination.is_missing_hostname()` or `destination.is_ambiguous()`: domain membership cannot be verified,
    ///     yielding `Indeterminate` (never silently treated as verified non-membership).
    /// - `Ip`: evaluates network membership against `destination.ip()` (`Match` or `NoMatch`).
    /// - `Any`: always yields `Match`.
    pub fn evaluate_target(&self, destination: &DestinationIdentity) -> MatchOutcome {
        match self {
            Self::Any => MatchOutcome::Match,
            Self::Ip(net) => {
                if let Some(ip) = destination.ip() {
                    if net.contains(ip) {
                        MatchOutcome::Match
                    } else {
                        MatchOutcome::NoMatch
                    }
                } else {
                    MatchOutcome::NoMatch
                }
            }
            Self::Domain(pattern) => {
                if let Some(trusted_host) = destination.trusted_hostname() {
                    if pattern.matches(trusted_host) {
                        MatchOutcome::Match
                    } else {
                        MatchOutcome::NoMatch
                    }
                } else if destination.is_intentional_ip() {
                    MatchOutcome::NoMatch
                } else {
                    MatchOutcome::Indeterminate
                }
            }
        }
    }

    /// Evaluates this matcher against a [`DestinationIdentity`].
    ///
    /// # Safety and Hostname Integrity
    /// Domain rules **only** match if `destination` carries a trusted hostname
    /// ([`DestinationIdentity::trusted_hostname`]). They will **never** match against bare IP addresses
    /// or ambiguous/untrusted candidate hostnames, preventing false-positive proxying on shared IPs.
    pub fn matches(&self, destination: &DestinationIdentity) -> bool {
        self.evaluate_target(destination) == MatchOutcome::Match
    }
}

/// Application process criteria for rule evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ApplicationMatcher {
    /// Matches any process.
    Any,
    /// Matches binary executable name (e.g. `telegram.exe`, case-insensitive).
    BinaryName(String),
    /// Matches canonical absolute executable path.
    FullPath(PathBuf),
}

impl ApplicationMatcher {
    /// Validates the application matcher criteria.
    pub fn validate(&self) -> Result<(), RuleValidationError> {
        match self {
            Self::Any => Ok(()),
            Self::BinaryName(name) => {
                if name.trim().is_empty() {
                    Err(RuleValidationError::InvalidApplication(
                        "Binary executable name cannot be empty".to_string(),
                    ))
                } else {
                    Ok(())
                }
            }
            Self::FullPath(path) => {
                if path.as_os_str().is_empty() {
                    Err(RuleValidationError::InvalidApplication(
                        "Application full path cannot be empty".to_string(),
                    ))
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Evaluates if an application matches the given connection context.
    pub fn matches(&self, ctx: &ConnectionContext<'_>) -> bool {
        match self {
            Self::Any => true,
            Self::BinaryName(expected) => {
                if let Some(app) = ctx.application {
                    app.matches_binary_name(expected)
                } else if let Some(name) = ctx.app_name {
                    name.eq_ignore_ascii_case(expected)
                } else if let Some(path) = ctx.app_path {
                    if let Some(file_name) = path.file_name().and_then(|n| n.to_str()) {
                        file_name.eq_ignore_ascii_case(expected)
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
            Self::FullPath(expected_path) => {
                if let Some(app) = ctx.application {
                    app.matches_path(expected_path)
                } else if let Some(path) = ctx.app_path {
                    let norm_actual = normalize_windows_path(path);
                    let norm_expected = normalize_windows_path(expected_path);
                    norm_actual == norm_expected
                } else {
                    false
                }
            }
        }
    }
}

/// Destination port matcher.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PortMatcher {
    /// Matches any port.
    Any,
    /// Matches a single port.
    Single(u16),
    /// Matches an inclusive port range `min..=max`.
    Range(u16, u16),
}

impl PortMatcher {
    /// Validates the port matcher criteria.
    pub fn validate(&self) -> Result<(), RuleValidationError> {
        match self {
            Self::Any => Ok(()),
            Self::Single(port) => {
                if *port == 0 {
                    Err(RuleValidationError::ZeroPort)
                } else {
                    Ok(())
                }
            }
            Self::Range(min, max) => {
                if *min == 0 || *max == 0 {
                    Err(RuleValidationError::ZeroPort)
                } else if min > max {
                    Err(RuleValidationError::ReversedPortRange {
                        min: *min,
                        max: *max,
                    })
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Constructs a validated single-port matcher.
    pub fn single(port: u16) -> Result<Self, RuleValidationError> {
        if port == 0 {
            return Err(RuleValidationError::ZeroPort);
        }
        Ok(Self::Single(port))
    }

    /// Constructs a validated port range matcher.
    pub fn range(min: u16, max: u16) -> Result<Self, RuleValidationError> {
        if min == 0 || max == 0 {
            return Err(RuleValidationError::ZeroPort);
        }
        if min > max {
            return Err(RuleValidationError::ReversedPortRange { min, max });
        }
        if min == max {
            Ok(Self::Single(min))
        } else {
            Ok(Self::Range(min, max))
        }
    }

    /// Tests if a port matches this criteria.
    pub fn matches(&self, port: u16) -> bool {
        match self {
            Self::Any => true,
            Self::Single(p) => *p == port,
            Self::Range(min, max) => {
                if min > max || *min == 0 || *max == 0 {
                    false
                } else {
                    port >= *min && port <= *max
                }
            }
        }
    }
}

/// Action to apply when a rule matches.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RuleAction {
    /// Connect directly through default host network interface.
    Direct,
    /// Block or reject connection.
    Block,
    /// Tunnel connection through designated proxy configuration ID.
    Proxy(u32),
}

/// A single routing rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// Human-readable mnemonic rule name.
    pub name: String,
    /// Whether the rule is active.
    pub enabled: bool,
    /// Application conditions (empty implies any).
    pub applications: Vec<ApplicationMatcher>,
    /// Target destination conditions (empty implies any).
    pub targets: Vec<TargetMatcher>,
    /// Port conditions (empty implies any).
    pub ports: Vec<PortMatcher>,
    /// Routing action to perform on match.
    pub action: RuleAction,
}

impl Rule {
    /// Constructs a new `Rule` with input validation.
    pub fn new(name: impl Into<String>, action: RuleAction) -> Result<Self, RuleValidationError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(RuleValidationError::EmptyRuleName);
        }
        Ok(Self {
            name: name_str,
            enabled: true,
            applications: Vec::new(),
            targets: Vec::new(),
            ports: Vec::new(),
            action,
        })
    }

    /// Validates this rule against an optional [`ProxyRegistry`].
    pub fn validate(&self, registry: Option<&ProxyRegistry>) -> Result<(), RuleValidationError> {
        if self.name.trim().is_empty() {
            return Err(RuleValidationError::EmptyRuleName);
        }
        if let RuleAction::Proxy(id) = self.action {
            if let Some(reg) = registry {
                if !reg.contains(id) {
                    return Err(RuleValidationError::UnknownProxyId(id));
                }
            }
        }

        // Recursively validate matchers
        for app in &self.applications {
            app.validate()?;
        }
        for port in &self.ports {
            port.validate()?;
        }
        for target in &self.targets {
            target.validate()?;
        }

        Ok(())
    }

    /// Evaluates this rule against the connection context, returning whether the match is definite, negative, or indeterminate.
    pub fn evaluate_context(&self, ctx: &ConnectionContext<'_>) -> MatchOutcome {
        if !self.enabled {
            return MatchOutcome::NoMatch;
        }

        // 1. Application check: if application does not match, the rule does not apply
        let app_match =
            self.applications.is_empty() || self.applications.iter().any(|a| a.matches(ctx));
        if !app_match {
            return MatchOutcome::NoMatch;
        }

        // 2. Port check: if port does not match, the rule does not apply
        let port_match =
            self.ports.is_empty() || self.ports.iter().any(|p| p.matches(ctx.destination.port()));
        if !port_match {
            return MatchOutcome::NoMatch;
        }

        // 3. Target destination check
        if self.targets.is_empty() {
            return MatchOutcome::Match;
        }

        let mut has_indeterminate = false;
        for target in &self.targets {
            match target.evaluate_target(ctx.destination) {
                MatchOutcome::Match => return MatchOutcome::Match,
                MatchOutcome::Indeterminate => has_indeterminate = true,
                MatchOutcome::NoMatch => {}
            }
        }

        if has_indeterminate {
            MatchOutcome::Indeterminate
        } else {
            MatchOutcome::NoMatch
        }
    }

    /// Evaluates this rule against the given connection context.
    pub fn matches(&self, ctx: &ConnectionContext<'_>) -> bool {
        self.evaluate_context(ctx) == MatchOutcome::Match
    }
}

/// Registry of configured upstream proxies.
#[derive(Debug, Clone, Default)]
pub struct ProxyRegistry {
    proxies: HashMap<u32, ProxyConfig>,
}

impl ProxyRegistry {
    /// Creates a new empty `ProxyRegistry`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a proxy configuration under the given ID.
    pub fn register(&mut self, id: u32, config: ProxyConfig) {
        self.proxies.insert(id, config);
    }

    /// Checks if a proxy ID is registered.
    pub fn contains(&self, id: u32) -> bool {
        self.proxies.contains_key(&id)
    }

    /// Retrieves the proxy configuration for an ID.
    pub fn get(&self, id: u32) -> Option<&ProxyConfig> {
        self.proxies.get(&id)
    }

    /// Returns the number of registered proxies.
    pub fn count(&self) -> usize {
        self.proxies.len()
    }

    /// Removes a proxy configuration by ID, returning it if present.
    pub fn remove(&mut self, id: u32) -> Option<ProxyConfig> {
        self.proxies.remove(&id)
    }
}

/// Policy governing connections where the destination hostname is ambiguous, unresolvable, or unverified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UnknownDestinationPolicy {
    /// Drop or block the connection immediately (fail-closed, zero-leak enterprise mode).
    #[default]
    FailClosed,
    /// Connect directly through the default network interface.
    BypassDirect,
    /// Fall back to normal sequential rule evaluation and default action.
    FallbackToDefault,
    /// Forward unknown destinations through a designated fallback proxy ID.
    RouteToProxy(u32),
}

/// Policy governing routing behavior when a target proxy server is unreachable or offline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ProxyFailurePolicy {
    /// Terminate or reject the connection (fail-closed).
    #[default]
    FailClosed,
    /// Attempt direct connection through the default network interface.
    BypassDirect,
    /// Fail over to a secondary proxy ID.
    FallbackProxy(u32),
}

/// Composite routing policy configuration for the rule engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingPolicy {
    /// Action taken when no rule in the ruleset matches the connection.
    pub default_action: RuleAction,
    /// Policy for connections with ambiguous or untrusted hostnames.
    pub unknown_destination_policy: UnknownDestinationPolicy,
    /// Policy when an upstream proxy fails.
    pub proxy_failure_policy: ProxyFailurePolicy,
}

impl RoutingPolicy {
    /// Constructs a `RoutingPolicy` with custom default action and default fail-closed policies.
    pub fn new(default_action: RuleAction) -> Self {
        Self {
            default_action,
            unknown_destination_policy: UnknownDestinationPolicy::default(),
            proxy_failure_policy: ProxyFailurePolicy::default(),
        }
    }

    /// Strict enterprise zero-leak policy (fail-closed for unknown destinations and default block).
    pub fn enterprise_fail_closed() -> Self {
        Self {
            default_action: RuleAction::Block,
            unknown_destination_policy: UnknownDestinationPolicy::FailClosed,
            proxy_failure_policy: ProxyFailurePolicy::FailClosed,
        }
    }

    /// Permissive desktop policy (fallback to direct for unknown destinations and unmatching flows).
    pub fn desktop_permissive() -> Self {
        Self {
            default_action: RuleAction::Direct,
            unknown_destination_policy: UnknownDestinationPolicy::FallbackToDefault,
            proxy_failure_policy: ProxyFailurePolicy::BypassDirect,
        }
    }

    /// Validates that all proxy references within the policy exist in the provided registry.
    pub fn validate(&self, registry: &ProxyRegistry) -> Result<(), RuleValidationError> {
        if let RuleAction::Proxy(id) = self.default_action {
            if !registry.contains(id) {
                return Err(RuleValidationError::DanglingProxyReference {
                    location: "Default action",
                    proxy_id: id,
                });
            }
        }

        if let UnknownDestinationPolicy::RouteToProxy(id) = self.unknown_destination_policy {
            if !registry.contains(id) {
                return Err(RuleValidationError::DanglingProxyReference {
                    location: "UnknownDestinationPolicy::RouteToProxy",
                    proxy_id: id,
                });
            }
        }

        if let ProxyFailurePolicy::FallbackProxy(id) = self.proxy_failure_policy {
            if !registry.contains(id) {
                return Err(RuleValidationError::DanglingProxyReference {
                    location: "ProxyFailurePolicy::FallbackProxy",
                    proxy_id: id,
                });
            }
        }

        Ok(())
    }
}

/// Connection evaluation context passed to the rule engine.
#[derive(Debug, Clone)]
pub struct ConnectionContext<'a> {
    /// Originating application identity, if available.
    pub application: Option<&'a ApplicationIdentity>,
    /// Originating application executable name (e.g. `curl.exe`).
    pub app_name: Option<&'a str>,
    /// Originating application executable path.
    pub app_path: Option<&'a Path>,
    /// Connection destination identity.
    pub destination: &'a DestinationIdentity,
}

impl<'a> ConnectionContext<'a> {
    /// Creates a connection context from an application identity and destination identity.
    pub fn new(
        application: Option<&'a ApplicationIdentity>,
        destination: &'a DestinationIdentity,
    ) -> Self {
        Self {
            application,
            app_name: application.and_then(|a| a.binary_name()),
            app_path: application.and_then(|a| a.normalized_path()),
            destination,
        }
    }

    /// Creates a connection context from legacy application string and destination identity.
    pub fn from_legacy(
        app_name: Option<&'a str>,
        app_path: Option<&'a Path>,
        destination: &'a DestinationIdentity,
    ) -> Self {
        Self {
            application: None,
            app_name,
            app_path,
            destination,
        }
    }
}

/// Errors occurring during proxy failure decision evaluation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProxyFailureError {
    /// Target proxy is not registered in the proxy pool.
    #[error("Proxy ID {0} is not registered in the proxy pool")]
    UnregisteredProxy(u32),

    /// Fallback proxy chain resulted in a cycle or self-referential loop.
    #[error("Proxy fallback cycle detected involving proxy ID {0}")]
    FallbackCycle(u32),

    /// Fallback proxy target is unavailable.
    #[error("Fallback proxy ID {0} is unavailable")]
    FallbackUnavailable(u32),

    /// Connection rejected by fail-closed proxy failure policy.
    #[error("Connection rejected by fail-closed proxy failure policy")]
    FailClosed,
}

/// Ordered rule evaluation engine.
#[derive(Debug, Clone)]
pub struct RuleEngine {
    rules: Vec<Rule>,
    policy: RoutingPolicy,
    proxy_registry: ProxyRegistry,
}

impl RuleEngine {
    /// Creates a new `RuleEngine` with the specified default action and default policy.
    pub fn new(default_action: RuleAction) -> Self {
        Self::with_policy(RoutingPolicy::new(default_action))
    }

    /// Creates a new `RuleEngine` with a custom [`RoutingPolicy`].
    pub fn with_policy(policy: RoutingPolicy) -> Self {
        Self {
            rules: Vec::new(),
            policy,
            proxy_registry: ProxyRegistry::new(),
        }
    }

    /// Creates a new `RuleEngine` with a pre-populated proxy registry and validated policy.
    pub fn with_registry_and_policy(
        proxy_registry: ProxyRegistry,
        policy: RoutingPolicy,
    ) -> Result<Self, RuleValidationError> {
        policy.validate(&proxy_registry)?;
        Ok(Self {
            rules: Vec::new(),
            policy,
            proxy_registry,
        })
    }

    /// Registers a proxy configuration into the engine's registry.
    pub fn register_proxy(&mut self, id: u32, config: ProxyConfig) {
        self.proxy_registry.register(id, config);
    }

    /// Deregisters a proxy configuration from the registry.
    ///
    /// Rejects deregistration if the proxy ID is actively referenced in any rule,
    /// the default action, unknown destination policy, or proxy failure policy.
    pub fn deregister_proxy(&mut self, id: u32) -> Result<(), RuleValidationError> {
        // Check active rules
        for rule in &self.rules {
            if let RuleAction::Proxy(ref_id) = rule.action {
                if ref_id == id {
                    return Err(RuleValidationError::DanglingProxyReference {
                        location: "Active rule action",
                        proxy_id: id,
                    });
                }
            }
        }

        // Check policy references
        if let RuleAction::Proxy(ref_id) = self.policy.default_action {
            if ref_id == id {
                return Err(RuleValidationError::DanglingProxyReference {
                    location: "Default action",
                    proxy_id: id,
                });
            }
        }
        if let UnknownDestinationPolicy::RouteToProxy(ref_id) =
            self.policy.unknown_destination_policy
        {
            if ref_id == id {
                return Err(RuleValidationError::DanglingProxyReference {
                    location: "UnknownDestinationPolicy::RouteToProxy",
                    proxy_id: id,
                });
            }
        }
        if let ProxyFailurePolicy::FallbackProxy(ref_id) = self.policy.proxy_failure_policy {
            if ref_id == id {
                return Err(RuleValidationError::DanglingProxyReference {
                    location: "ProxyFailurePolicy::FallbackProxy",
                    proxy_id: id,
                });
            }
        }

        self.proxy_registry.remove(id);
        Ok(())
    }

    /// Validates and adds a rule to the end of the evaluation list.
    pub fn add_rule(&mut self, rule: Rule) -> Result<(), RuleValidationError> {
        rule.validate(Some(&self.proxy_registry))?;
        self.rules.push(rule);
        Ok(())
    }

    /// Atomically replaces or sets the active routing policy.
    ///
    /// Validates all proxy references against the current proxy registry before applying.
    /// If validation fails, the active policy is left intact and unmodified.
    pub fn set_policy(&mut self, policy: RoutingPolicy) -> Result<(), RuleValidationError> {
        policy.validate(&self.proxy_registry)?;
        self.policy = policy;
        Ok(())
    }

    /// Atomically replaces the active ruleset.
    ///
    /// Validates every rule against the current proxy registry before applying.
    /// If any rule fails validation, the active ruleset is left intact and unmodified.
    pub fn set_rules(&mut self, rules: Vec<Rule>) -> Result<(), RuleValidationError> {
        for rule in &rules {
            rule.validate(Some(&self.proxy_registry))?;
        }
        self.rules = rules;
        Ok(())
    }

    /// Validates the entire engine configuration (all rules and policy against registry).
    pub fn validate_configuration(&self) -> Result<(), RuleValidationError> {
        self.policy.validate(&self.proxy_registry)?;
        for rule in &self.rules {
            rule.validate(Some(&self.proxy_registry))?;
        }
        Ok(())
    }

    /// Atomically replaces the proxy registry, routing policy, and ruleset.
    ///
    /// Validates the entire candidate configuration before applying. If validation fails,
    /// the active registry, policy, and ruleset remain completely intact and unmodified.
    pub fn apply_configuration(
        &mut self,
        proxy_registry: ProxyRegistry,
        policy: RoutingPolicy,
        rules: Vec<Rule>,
    ) -> Result<(), RuleValidationError> {
        policy.validate(&proxy_registry)?;
        for rule in &rules {
            rule.validate(Some(&proxy_registry))?;
        }
        self.proxy_registry = proxy_registry;
        self.policy = policy;
        self.rules = rules;
        Ok(())
    }

    /// Returns a slice of the active ordered rules.
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// Returns a reference to the active routing policy.
    pub fn policy(&self) -> &RoutingPolicy {
        &self.policy
    }

    /// Returns a reference to the engine's proxy registry.
    pub fn proxy_registry(&self) -> &ProxyRegistry {
        &self.proxy_registry
    }

    /// Looks up a registered upstream proxy configuration by ID.
    pub fn get_proxy(&self, id: u32) -> Option<&ProxyConfig> {
        self.proxy_registry.get(id)
    }

    /// Evaluates the deterministic proxy failure decision for a failed upstream proxy.
    ///
    /// # Safety and Policy Adherence
    /// - `ProxyFailurePolicy::FailClosed`: returns `Ok(RuleAction::Block)`.
    /// - `ProxyFailurePolicy::BypassDirect`: returns `Ok(RuleAction::Direct)` (only when explicitly configured).
    /// - `ProxyFailurePolicy::FallbackProxy(target_id)`: validates that `target_id` is registered, is not
    ///   the failed proxy (cycle detection), and is reported available by `is_available`.
    ///
    /// Never silently falls back to `RuleAction::Direct` unless explicitly configured.
    pub fn decide_proxy_failure(
        &self,
        failed_proxy_id: u32,
        is_available: impl Fn(u32) -> bool,
    ) -> Result<RuleAction, ProxyFailureError> {
        if !self.proxy_registry.contains(failed_proxy_id) {
            return Err(ProxyFailureError::UnregisteredProxy(failed_proxy_id));
        }

        match self.policy.proxy_failure_policy {
            ProxyFailurePolicy::FailClosed => Ok(RuleAction::Block),
            ProxyFailurePolicy::BypassDirect => Ok(RuleAction::Direct),
            ProxyFailurePolicy::FallbackProxy(target_id) => {
                if target_id == failed_proxy_id {
                    return Err(ProxyFailureError::FallbackCycle(target_id));
                }
                if !self.proxy_registry.contains(target_id) {
                    return Err(ProxyFailureError::UnregisteredProxy(target_id));
                }
                if !is_available(target_id) {
                    return Err(ProxyFailureError::FallbackUnavailable(target_id));
                }
                Ok(RuleAction::Proxy(target_id))
            }
        }
    }

    /// Evaluates the connection context sequentially according to policy and rule precedence.
    ///
    /// Returns the matched [`RuleAction`] and the matching rule name or policy identifier.
    pub fn evaluate(&self, ctx: &ConnectionContext<'_>) -> (RuleAction, &str) {
        // 1. Enforce Unknown Destination Policy if the destination has an ambiguous hostname
        if ctx.destination.is_ambiguous() {
            match self.policy.unknown_destination_policy {
                UnknownDestinationPolicy::FailClosed => {
                    return (RuleAction::Block, "Policy:FailClosed(AmbiguousDestination)");
                }
                UnknownDestinationPolicy::BypassDirect => {
                    return (
                        RuleAction::Direct,
                        "Policy:BypassDirect(AmbiguousDestination)",
                    );
                }
                UnknownDestinationPolicy::RouteToProxy(id) => {
                    return (
                        RuleAction::Proxy(id),
                        "Policy:RouteToProxy(AmbiguousDestination)",
                    );
                }
                UnknownDestinationPolicy::FallbackToDefault => {
                    // Fall through to standard rule evaluation (domain rules will not match)
                }
            }
        }

        // 2. Sequential rule evaluation (first matching rule wins)
        for rule in &self.rules {
            match rule.evaluate_context(ctx) {
                MatchOutcome::Match => {
                    return (rule.action.clone(), rule.name.as_str());
                }
                MatchOutcome::Indeterminate => {
                    // Domain matching must never silently treat missing hostname information as verified non-membership.
                    // Under strict policy, an unresolved domain-dependent decision must not silently fall through to later rules.
                    match self.policy.unknown_destination_policy {
                        UnknownDestinationPolicy::FailClosed => {
                            return (
                                RuleAction::Block,
                                "Policy:FailClosed(IndeterminateDomainRule)",
                            );
                        }
                        UnknownDestinationPolicy::RouteToProxy(id) => {
                            return (
                                RuleAction::Proxy(id),
                                "Policy:RouteToProxy(IndeterminateDomainRule)",
                            );
                        }
                        UnknownDestinationPolicy::BypassDirect => {
                            return (
                                RuleAction::Direct,
                                "Policy:BypassDirect(IndeterminateDomainRule)",
                            );
                        }
                        UnknownDestinationPolicy::FallbackToDefault => {
                            // Explicit permissive policy: treat as non-matching and continue to subsequent rules
                        }
                    }
                }
                MatchOutcome::NoMatch => {}
            }
        }

        // 3. Fall through to Default action
        (self.policy.default_action.clone(), "Default")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::HostnameProvenance;
    use std::net::{Ipv4Addr, Ipv6Addr};

    fn dummy_proxy() -> ProxyConfig {
        ProxyConfig::anonymous("127.0.0.1:1080".parse().unwrap())
    }

    #[test]
    fn test_proxy_config_protocol_and_engine_getters() {
        use crate::protocol::ProxyProtocol;
        use crate::TargetAddr;

        let socks_addr: TargetAddr = "127.0.0.1:1080".parse().unwrap();
        let http_addr: TargetAddr = "127.0.0.1:8080".parse().unwrap();

        let default_anon = ProxyConfig::anonymous(socks_addr.clone());
        assert_eq!(default_anon.protocol, ProxyProtocol::Socks5);

        let tok1 = std::process::id()
            .wrapping_mul(31)
            .wrapping_add(1)
            .to_string();
        let tok2 = std::process::id()
            .wrapping_mul(31)
            .wrapping_add(2)
            .to_string();

        let default_auth = ProxyConfig::with_auth(socks_addr.clone(), "alice", tok1);
        assert_eq!(default_auth.protocol, ProxyProtocol::Socks5);

        let http_anon =
            ProxyConfig::anonymous_with_protocol(ProxyProtocol::HttpConnect, http_addr.clone());
        assert_eq!(http_anon.protocol, ProxyProtocol::HttpConnect);

        let http_via_builder =
            ProxyConfig::anonymous(http_addr.clone()).with_protocol(ProxyProtocol::HttpConnect);
        assert_eq!(http_via_builder, http_anon);

        let http_auth = ProxyConfig::with_auth_and_protocol(
            ProxyProtocol::HttpConnect,
            http_addr.clone(),
            "bob",
            tok2,
        );
        assert_eq!(http_auth.protocol, ProxyProtocol::HttpConnect);

        let mut engine = RuleEngine::new(RuleAction::Direct);
        engine.register_proxy(1, default_anon.clone());
        engine.register_proxy(2, http_auth.clone());

        assert_eq!(engine.proxy_registry().count(), 2);
        assert_eq!(engine.get_proxy(1), Some(&default_anon));
        assert_eq!(engine.get_proxy(2), Some(&http_auth));
        assert_eq!(engine.get_proxy(99), None);
    }

    #[test]
    fn test_rule_ordering_first_match_wins() {
        let mut engine = RuleEngine::new(RuleAction::Direct);
        engine.register_proxy(1, dummy_proxy());

        // Rule 1: High priority proxy rule for curl
        engine
            .add_rule(Rule {
                name: "Curl Proxy Rule".to_string(),
                enabled: true,
                applications: vec![ApplicationMatcher::BinaryName("curl.exe".to_string())],
                targets: vec![TargetMatcher::Any],
                ports: vec![],
                action: RuleAction::Proxy(1),
            })
            .unwrap();

        // Rule 2: Lower priority block rule for curl
        engine
            .add_rule(Rule {
                name: "Curl Block Rule".to_string(),
                enabled: true,
                applications: vec![ApplicationMatcher::BinaryName("curl.exe".to_string())],
                targets: vec![TargetMatcher::Any],
                ports: vec![],
                action: RuleAction::Block,
            })
            .unwrap();

        let dest = DestinationIdentity::from_explicit_domain("example.com", 80);
        let ctx = ConnectionContext::from_legacy(Some("curl.exe"), None, &dest);

        let (action, rule_name) = engine.evaluate(&ctx);
        assert_eq!(action, RuleAction::Proxy(1));
        assert_eq!(rule_name, "Curl Proxy Rule");
    }

    #[test]
    fn test_fail_closed_unknown_destination_policy() {
        let policy = RoutingPolicy::enterprise_fail_closed();
        let mut engine = RuleEngine::with_policy(policy);
        engine.register_proxy(1, dummy_proxy());

        engine
            .add_rule(Rule {
                name: "Internal Proxy".to_string(),
                enabled: true,
                applications: vec![],
                targets: vec![TargetMatcher::Domain(
                    DomainPattern::parse("*.internal").unwrap(),
                )],
                ports: vec![],
                action: RuleAction::Proxy(1),
            })
            .unwrap();

        let shared_ip = IpAddr::V4(Ipv4Addr::new(104, 26, 10, 1));
        let ambiguous_dest = DestinationIdentity::from_ip_with_candidate(
            shared_ip,
            443,
            "secret.internal",
            HostnameProvenance::PassiveDnsObservation,
        );

        let ctx = ConnectionContext::from_legacy(None, None, &ambiguous_dest);

        // Under FailClosed enterprise policy, ambiguous hostname MUST block immediately!
        let (action, rule_name) = engine.evaluate(&ctx);
        assert_eq!(action, RuleAction::Block);
        assert_eq!(rule_name, "Policy:FailClosed(AmbiguousDestination)");
    }

    #[test]
    fn test_permissive_unknown_destination_fallback() {
        let policy = RoutingPolicy::desktop_permissive();
        let mut engine = RuleEngine::with_policy(policy);
        engine.register_proxy(100, dummy_proxy());

        engine
            .add_rule(Rule {
                name: "Bank Domain Rule".to_string(),
                enabled: true,
                applications: vec![],
                targets: vec![TargetMatcher::Domain(
                    DomainPattern::parse("*.bank.com").unwrap(),
                )],
                ports: vec![],
                action: RuleAction::Proxy(100),
            })
            .unwrap();

        let shared_ip = IpAddr::V4(Ipv4Addr::new(104, 26, 10, 1));
        let ambiguous_dest = DestinationIdentity::from_ip_with_candidate(
            shared_ip,
            443,
            "login.bank.com",
            HostnameProvenance::PassiveDnsObservation,
        );

        let ctx = ConnectionContext::from_legacy(None, None, &ambiguous_dest);

        // Under permissive desktop policy, domain rule doesn't match and falls through to Default
        let (action, rule_name) = engine.evaluate(&ctx);
        assert_eq!(action, RuleAction::Direct);
        assert_eq!(rule_name, "Default");
    }

    #[test]
    fn test_shared_destination_ip_different_domains() {
        let mut engine = RuleEngine::new(RuleAction::Direct);
        engine.register_proxy(1, dummy_proxy());

        engine
            .add_rule(Rule {
                name: "Domain A".to_string(),
                enabled: true,
                applications: vec![],
                targets: vec![TargetMatcher::Domain(
                    DomainPattern::parse("service-a.com").unwrap(),
                )],
                ports: vec![],
                action: RuleAction::Proxy(1),
            })
            .unwrap();

        engine
            .add_rule(Rule {
                name: "Domain B".to_string(),
                enabled: true,
                applications: vec![],
                targets: vec![TargetMatcher::Domain(
                    DomainPattern::parse("service-b.com").unwrap(),
                )],
                ports: vec![],
                action: RuleAction::Block,
            })
            .unwrap();

        // Case A: Client explicitly targets service-a.com
        let dest_a = DestinationIdentity::from_explicit_domain("service-a.com", 443);
        let ctx_a = ConnectionContext::from_legacy(None, None, &dest_a);
        assert_eq!(engine.evaluate(&ctx_a).0, RuleAction::Proxy(1));

        // Case B: Client explicitly targets service-b.com
        let dest_b = DestinationIdentity::from_explicit_domain("service-b.com", 443);
        let ctx_b = ConnectionContext::from_legacy(None, None, &dest_b);
        assert_eq!(engine.evaluate(&ctx_b).0, RuleAction::Block);

        // Case C: Shared IP with no trusted domain falls through to Default
        let dest_ip =
            DestinationIdentity::from_ip_and_port(IpAddr::V4(Ipv4Addr::new(104, 26, 10, 1)), 443)
                .expect("Valid IP");
        let ctx_c = ConnectionContext::from_legacy(None, None, &dest_ip);
        assert_eq!(engine.evaluate(&ctx_c).0, RuleAction::Direct);
    }

    #[test]
    fn test_wildcard_apex_domain_semantics() {
        // Test 1: IncludeApex (default)
        let pattern_apex = DomainPattern::parse("*.example.com").unwrap();
        assert!(pattern_apex.matches("api.example.com"));
        assert!(pattern_apex.matches("example.com"));

        // Test 2: SubdomainsOnly
        let pattern_sub_only = DomainPattern::parse_with_apex_policy(
            "*.example.com",
            WildcardApexPolicy::SubdomainsOnly,
        )
        .unwrap();
        assert!(pattern_sub_only.matches("api.example.com"));
        assert!(!pattern_sub_only.matches("example.com")); // Apex rejected
    }

    #[test]
    fn test_rule_validation_rejections() {
        // Empty rule name
        assert!(matches!(
            Rule::new("", RuleAction::Direct),
            Err(RuleValidationError::EmptyRuleName)
        ));

        // Invalid domain pattern (consecutive dots)
        assert!(matches!(
            DomainPattern::parse("*.example..com"),
            Err(RuleValidationError::InvalidDomainPattern(_, _))
        ));

        // Invalid wildcard (missing dot)
        assert!(matches!(
            DomainPattern::parse("*example.com"),
            Err(RuleValidationError::InvalidDomainPattern(_, _))
        ));

        // Zero port
        assert!(matches!(
            PortMatcher::single(0),
            Err(RuleValidationError::ZeroPort)
        ));

        // Reversed port range
        assert!(matches!(
            PortMatcher::range(8080, 80),
            Err(RuleValidationError::ReversedPortRange { min: 8080, max: 80 })
        ));

        // Invalid CIDR prefix
        assert!(matches!(
            IpNetworkMatcher::parse_cidr("192.168.1.0/35"),
            Err(RuleValidationError::InvalidCidr(_))
        ));
    }

    #[test]
    fn test_proxy_registry_validation() {
        let mut engine = RuleEngine::new(RuleAction::Direct);

        let rule = Rule {
            name: "Unregistered Proxy Rule".to_string(),
            enabled: true,
            applications: vec![],
            targets: vec![TargetMatcher::Any],
            ports: vec![],
            action: RuleAction::Proxy(999),
        };

        // Engine must reject adding rule referencing unconfigured proxy ID 999
        let err = engine.add_rule(rule).unwrap_err();
        assert_eq!(err, RuleValidationError::UnknownProxyId(999));

        // Now register proxy 999
        let config = ProxyConfig::anonymous("127.0.0.1:1080".parse().unwrap());
        engine.register_proxy(999, config);

        let rule2 = Rule {
            name: "Registered Proxy Rule".to_string(),
            enabled: true,
            applications: vec![],
            targets: vec![TargetMatcher::Any],
            ports: vec![],
            action: RuleAction::Proxy(999),
        };
        assert!(engine.add_rule(rule2).is_ok());
    }

    #[test]
    fn test_ipv4_and_ipv6_cidr_matching() {
        let mut engine = RuleEngine::new(RuleAction::Direct);
        engine.register_proxy(2, dummy_proxy());

        // IPv4 CIDR: 192.168.0.0/16
        engine
            .add_rule(Rule {
                name: "Local IPv4 Subnet".to_string(),
                enabled: true,
                applications: vec![],
                targets: vec![TargetMatcher::Ip(
                    IpNetworkMatcher::parse_cidr("192.168.0.0/16").unwrap(),
                )],
                ports: vec![],
                action: RuleAction::Direct,
            })
            .unwrap();

        // IPv6 CIDR: fd00::/8
        engine
            .add_rule(Rule {
                name: "Private IPv6 Range".to_string(),
                enabled: true,
                applications: vec![],
                targets: vec![TargetMatcher::Ip(
                    IpNetworkMatcher::parse_cidr("fd00::/8").unwrap(),
                )],
                ports: vec![],
                action: RuleAction::Proxy(2),
            })
            .unwrap();

        // IPv4 test
        let dest_v4 =
            DestinationIdentity::from_ip_and_port(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50)), 80)
                .unwrap();
        let ctx_v4 = ConnectionContext::from_legacy(None, None, &dest_v4);
        assert_eq!(engine.evaluate(&ctx_v4).0, RuleAction::Direct);

        // IPv6 test
        let dest_v6 = DestinationIdentity::from_ip_and_port(
            IpAddr::V6(Ipv6Addr::new(0xfd12, 0, 0, 0, 0, 0, 0, 1)),
            443,
        )
        .unwrap();
        let ctx_v6 = ConnectionContext::from_legacy(None, None, &dest_v6);
        assert_eq!(engine.evaluate(&ctx_v6).0, RuleAction::Proxy(2));
    }

    #[test]
    fn test_destination_identity_simultaneous_ip_and_domain_matching() {
        let mut engine = RuleEngine::new(RuleAction::Direct);
        engine.register_proxy(1, dummy_proxy());

        // Rule 1: Block malicious IP block 203.0.113.0/24
        engine
            .add_rule(Rule {
                name: "Block Evil CIDR".to_string(),
                enabled: true,
                applications: vec![],
                targets: vec![TargetMatcher::Ip(
                    IpNetworkMatcher::parse_cidr("203.0.113.0/24").unwrap(),
                )],
                ports: vec![],
                action: RuleAction::Block,
            })
            .unwrap();

        // Rule 2: Proxy example.com
        engine
            .add_rule(Rule {
                name: "Proxy Example Domain".to_string(),
                enabled: true,
                applications: vec![],
                targets: vec![TargetMatcher::Domain(
                    DomainPattern::parse("*.example.com").unwrap(),
                )],
                ports: vec![],
                action: RuleAction::Proxy(1),
            })
            .unwrap();

        // Connection carries BOTH the domain "api.example.com" AND the resolved IP 203.0.113.5
        let resolved_ip = "203.0.113.5".parse::<IpAddr>().unwrap();
        let dest =
            DestinationIdentity::from_client_declared("api.example.com", 443, Some(resolved_ip))
                .expect("Valid destination");

        let ctx = ConnectionContext::new(None, &dest);

        // Because Rule 1 is an IP rule matching 203.0.113.0/24, it MUST match the IP!
        let (action, rule_name) = engine.evaluate(&ctx);
        assert_eq!(action, RuleAction::Block);
        assert_eq!(rule_name, "Block Evil CIDR");

        // Now if the IP is clean (e.g. 93.184.216.34) but domain is api.example.com:
        let clean_ip = "93.184.216.34".parse::<IpAddr>().unwrap();
        let dest_clean =
            DestinationIdentity::from_client_declared("api.example.com", 443, Some(clean_ip))
                .expect("Valid destination");
        let ctx_clean = ConnectionContext::new(None, &dest_clean);

        // It bypasses Rule 1 and matches Rule 2 (Proxy Example Domain)
        let (action2, rule_name2) = engine.evaluate(&ctx_clean);
        assert_eq!(action2, RuleAction::Proxy(1));
        assert_eq!(rule_name2, "Proxy Example Domain");
    }

    #[test]
    fn test_application_identity_path_and_name_matching() {
        let mut engine = RuleEngine::new(RuleAction::Direct);
        engine.register_proxy(5, dummy_proxy());

        engine
            .add_rule(Rule {
                name: "App Path Rule".to_string(),
                enabled: true,
                applications: vec![ApplicationMatcher::FullPath(PathBuf::from(
                    "C:\\Tools\\Curl.exe",
                ))],
                targets: vec![TargetMatcher::Any],
                ports: vec![],
                action: RuleAction::Proxy(5),
            })
            .unwrap();

        let dest = DestinationIdentity::from_ip_and_port(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 80)
            .unwrap();

        // Originating app with lowercase and forward slashes (e.g. from MinGW / MSYS2)
        let app = ApplicationIdentity::from_path("c:/tools/curl.exe");
        let ctx = ConnectionContext::new(Some(&app), &dest);

        let (action, rule_name) = engine.evaluate(&ctx);
        assert_eq!(action, RuleAction::Proxy(5));
        assert_eq!(rule_name, "App Path Rule");
    }

    #[test]
    fn test_direct_matcher_validation_bypasses_caught() {
        let mut engine = RuleEngine::new(RuleAction::Direct);

        // 1. Reversed port range: PortMatcher::Range(500, 100)
        let reversed_port = PortMatcher::Range(500, 100);
        assert_eq!(
            reversed_port.validate(),
            Err(RuleValidationError::ReversedPortRange { min: 500, max: 100 })
        );
        let mut rule1 = Rule::new("Reversed Port Rule", RuleAction::Direct).unwrap();
        rule1.ports.push(reversed_port);
        assert_eq!(
            engine.add_rule(rule1),
            Err(RuleValidationError::ReversedPortRange { min: 500, max: 100 })
        );

        // 2. Zero port: PortMatcher::Single(0)
        let zero_port = PortMatcher::Single(0);
        assert_eq!(zero_port.validate(), Err(RuleValidationError::ZeroPort));
        let mut rule2 = Rule::new("Zero Port Rule", RuleAction::Direct).unwrap();
        rule2.ports.push(zero_port);
        assert_eq!(engine.add_rule(rule2), Err(RuleValidationError::ZeroPort));

        // 3. Invalid IPv4 prefix > 32: IpNetworkMatcher::Ipv4Net(ip, 33)
        let invalid_ipv4 = IpNetworkMatcher::Ipv4Net(Ipv4Addr::new(10, 0, 0, 0), 33);
        assert_eq!(
            invalid_ipv4.validate(),
            Err(RuleValidationError::InvalidCidr(
                "IPv4 prefix 33 exceeds 32".to_string()
            ))
        );
        let mut rule3 = Rule::new("Invalid IPv4 CIDR Rule", RuleAction::Direct).unwrap();
        rule3.targets.push(TargetMatcher::Ip(invalid_ipv4));
        assert_eq!(
            engine.add_rule(rule3),
            Err(RuleValidationError::InvalidCidr(
                "IPv4 prefix 33 exceeds 32".to_string()
            ))
        );

        // 4. Invalid IPv6 prefix > 128: IpNetworkMatcher::Ipv6Net(ip, 129)
        let invalid_ipv6 = IpNetworkMatcher::Ipv6Net(Ipv6Addr::LOCALHOST, 129);
        assert_eq!(
            invalid_ipv6.validate(),
            Err(RuleValidationError::InvalidCidr(
                "IPv6 prefix 129 exceeds 128".to_string()
            ))
        );
        let mut rule4 = Rule::new("Invalid IPv6 CIDR Rule", RuleAction::Direct).unwrap();
        rule4.targets.push(TargetMatcher::Ip(invalid_ipv6));
        assert_eq!(
            engine.add_rule(rule4),
            Err(RuleValidationError::InvalidCidr(
                "IPv6 prefix 129 exceeds 128".to_string()
            ))
        );

        // 5. Empty domain pattern: DomainPattern::Exact(String::new())
        let empty_domain = DomainPattern::Exact(String::new());
        assert_eq!(
            empty_domain.validate(),
            Err(RuleValidationError::InvalidDomainPattern(
                String::new(),
                "Pattern cannot be empty".to_string()
            ))
        );
        let mut rule5 = Rule::new("Empty Domain Rule", RuleAction::Direct).unwrap();
        rule5.targets.push(TargetMatcher::Domain(empty_domain));
        assert_eq!(
            engine.add_rule(rule5),
            Err(RuleValidationError::InvalidDomainPattern(
                String::new(),
                "Pattern cannot be empty".to_string()
            ))
        );

        // 6. Empty wildcard suffix: DomainPattern::Wildcard
        let empty_wildcard = DomainPattern::Wildcard {
            suffix: String::new(),
            apex_policy: WildcardApexPolicy::IncludeApex,
        };
        assert_eq!(
            empty_wildcard.validate(),
            Err(RuleValidationError::InvalidDomainPattern(
                String::new(),
                "Wildcard suffix cannot be empty".to_string()
            ))
        );

        // 7. Empty binary name application matcher
        let empty_app = ApplicationMatcher::BinaryName("   ".to_string());
        assert_eq!(
            empty_app.validate(),
            Err(RuleValidationError::InvalidApplication(
                "Binary executable name cannot be empty".to_string()
            ))
        );
        let mut rule7 = Rule::new("Empty App Name Rule", RuleAction::Direct).unwrap();
        rule7.applications.push(empty_app);
        assert_eq!(
            engine.add_rule(rule7),
            Err(RuleValidationError::InvalidApplication(
                "Binary executable name cannot be empty".to_string()
            ))
        );
    }

    #[test]
    fn test_dangling_proxy_reference_locations() {
        let registry = ProxyRegistry::new(); // empty

        // Location 1: Default action with unregistered proxy
        let policy1 = RoutingPolicy::new(RuleAction::Proxy(99));
        assert_eq!(
            policy1.validate(&registry),
            Err(RuleValidationError::DanglingProxyReference {
                location: "Default action",
                proxy_id: 99,
            })
        );

        // Location 2: UnknownDestinationPolicy::RouteToProxy(88)
        let mut policy2 = RoutingPolicy::desktop_permissive();
        policy2.unknown_destination_policy = UnknownDestinationPolicy::RouteToProxy(88);
        assert_eq!(
            policy2.validate(&registry),
            Err(RuleValidationError::DanglingProxyReference {
                location: "UnknownDestinationPolicy::RouteToProxy",
                proxy_id: 88,
            })
        );

        // Location 3: ProxyFailurePolicy::FallbackProxy(77)
        let mut policy3 = RoutingPolicy::desktop_permissive();
        policy3.proxy_failure_policy = ProxyFailurePolicy::FallbackProxy(77);
        assert_eq!(
            policy3.validate(&registry),
            Err(RuleValidationError::DanglingProxyReference {
                location: "ProxyFailurePolicy::FallbackProxy",
                proxy_id: 77,
            })
        );
    }

    #[test]
    fn test_configuration_update_atomicity_and_deregistration() {
        let mut engine = RuleEngine::new(RuleAction::Direct);
        engine.register_proxy(1, dummy_proxy());

        // Add valid rule
        let mut rule = Rule::new("Valid Rule", RuleAction::Proxy(1)).unwrap();
        rule.ports.push(PortMatcher::single(80).unwrap());
        assert!(engine.add_rule(rule).is_ok());

        // Attempting to set an invalid policy with dangling proxy 999 must leave policy intact
        let invalid_policy = RoutingPolicy::new(RuleAction::Proxy(999));
        assert!(engine.set_policy(invalid_policy).is_err());
        assert_eq!(engine.policy().default_action, RuleAction::Direct);

        // Attempting to deregister proxy 1 while actively used by rule must fail
        let dereg_err = engine.deregister_proxy(1).unwrap_err();
        assert_eq!(
            dereg_err,
            RuleValidationError::DanglingProxyReference {
                location: "Active rule action",
                proxy_id: 1,
            }
        );
    }

    #[test]
    fn test_deterministic_proxy_failure_decisions() {
        let mut engine = RuleEngine::new(RuleAction::Direct);
        engine.register_proxy(1, dummy_proxy());
        engine.register_proxy(2, dummy_proxy());

        // 1. FailClosed policy
        let mut fc_engine = RuleEngine::with_policy(RoutingPolicy::enterprise_fail_closed());
        fc_engine.register_proxy(1, dummy_proxy());
        assert_eq!(
            fc_engine.decide_proxy_failure(1, |_| true),
            Ok(RuleAction::Block)
        );

        // 2. BypassDirect policy
        let mut bd_engine = RuleEngine::with_policy(RoutingPolicy::desktop_permissive());
        bd_engine.register_proxy(1, dummy_proxy());
        assert_eq!(
            bd_engine.decide_proxy_failure(1, |_| true),
            Ok(RuleAction::Direct)
        );

        // 3. FallbackProxy with available target
        let mut fb_policy = RoutingPolicy::new(RuleAction::Block);
        fb_policy.proxy_failure_policy = ProxyFailurePolicy::FallbackProxy(2);
        let mut fb_engine = RuleEngine::with_policy(fb_policy);
        fb_engine.register_proxy(1, dummy_proxy());
        fb_engine.register_proxy(2, dummy_proxy());

        // Available fallback
        assert_eq!(
            fb_engine.decide_proxy_failure(1, |id| id == 2),
            Ok(RuleAction::Proxy(2))
        );

        // Unavailable fallback
        assert_eq!(
            fb_engine.decide_proxy_failure(1, |_| false),
            Err(ProxyFailureError::FallbackUnavailable(2))
        );

        // 4. Fallback cycle: failed proxy is proxy 2, and fallback target is also proxy 2
        assert_eq!(
            fb_engine.decide_proxy_failure(2, |_| true),
            Err(ProxyFailureError::FallbackCycle(2))
        );

        // 5. Unregistered failed proxy
        assert_eq!(
            fb_engine.decide_proxy_failure(999, |_| true),
            Err(ProxyFailureError::UnregisteredProxy(999))
        );
    }

    #[test]
    fn test_incomplete_destination_contract_and_ordering_semantics() {
        let mut engine = RuleEngine::with_policy(RoutingPolicy::enterprise_fail_closed());
        engine.register_proxy(1, dummy_proxy());

        // Rule 1: High priority proxy rule for internal domain
        let mut rule1 = Rule::new("Internal Domain Rule", RuleAction::Proxy(1)).unwrap();
        rule1.targets.push(TargetMatcher::Domain(
            DomainPattern::parse("*.internal").unwrap(),
        ));
        engine.add_rule(rule1).unwrap();

        // Rule 2: Fallback Direct rule
        let rule2 = Rule::new("Permissive Direct Rule", RuleAction::Direct).unwrap();
        engine.add_rule(rule2).unwrap();

        let target_ip = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5));

        // 1. Missing hostname under strict policy (intercepted flow without DNS correlation)
        // Must NOT silently treat missing hostname as non-membership and fall through to Rule 2 (Direct)!
        let missing_host_dest =
            DestinationIdentity::from_intercepted_ip_missing_hostname(target_ip, 80).unwrap();
        let ctx_missing = ConnectionContext::new(None, &missing_host_dest);
        let (action, rule_name) = engine.evaluate(&ctx_missing);
        assert_eq!(action, RuleAction::Block);
        assert_eq!(rule_name, "Policy:FailClosed(IndeterminateDomainRule)");

        // 2. Ambiguous hostname under strict policy
        let ambiguous_dest = DestinationIdentity::from_ip_with_candidate(
            target_ip,
            80,
            "secret.internal",
            HostnameProvenance::PassiveDnsObservation,
        );
        let ctx_ambiguous = ConnectionContext::new(None, &ambiguous_dest);
        let (action, rule_name) = engine.evaluate(&ctx_ambiguous);
        assert_eq!(action, RuleAction::Block);
        assert_eq!(rule_name, "Policy:FailClosed(AmbiguousDestination)");

        // 3. Intentional IP-only routing: Client explicitly targeted raw IP
        // Domain rule is verified non-membership; evaluates cleanly to Rule 2 (Direct)
        let intentional_ip_dest = DestinationIdentity::from_intentional_ip(target_ip, 80).unwrap();
        let ctx_intentional = ConnectionContext::new(None, &intentional_ip_dest);
        let (action, rule_name) = engine.evaluate(&ctx_intentional);
        assert_eq!(action, RuleAction::Direct);
        assert_eq!(rule_name, "Permissive Direct Rule");

        // 4. Combined IP and Hostname routing
        let trusted_dest =
            DestinationIdentity::from_client_declared("corp.internal", 80, Some(target_ip))
                .unwrap();
        let ctx_trusted = ConnectionContext::new(None, &trusted_dest);
        let (action, rule_name) = engine.evaluate(&ctx_trusted);
        assert_eq!(action, RuleAction::Proxy(1));
        assert_eq!(rule_name, "Internal Domain Rule");

        // 5. Explicit permissive fallback (e.g. desktop permissive policy)
        // Under FallbackToDefault, indeterminate domain rule falls through to Rule 2 (Direct)
        let mut permissive_engine = RuleEngine::with_policy(RoutingPolicy::desktop_permissive());
        permissive_engine.register_proxy(1, dummy_proxy());
        let mut p_rule1 = Rule::new("Internal Domain Rule", RuleAction::Proxy(1)).unwrap();
        p_rule1.targets.push(TargetMatcher::Domain(
            DomainPattern::parse("*.internal").unwrap(),
        ));
        permissive_engine.add_rule(p_rule1).unwrap();
        let p_rule2 = Rule::new("Permissive Direct Rule", RuleAction::Direct).unwrap();
        permissive_engine.add_rule(p_rule2).unwrap();

        let (p_action, p_rule_name) = permissive_engine.evaluate(&ctx_missing);
        assert_eq!(p_action, RuleAction::Direct);
        assert_eq!(p_rule_name, "Permissive Direct Rule");

        // 6. Default action when no rule matches
        let empty_engine = RuleEngine::new(RuleAction::Block);
        let (d_action, d_rule_name) = empty_engine.evaluate(&ctx_intentional);
        assert_eq!(d_action, RuleAction::Block);
        assert_eq!(d_rule_name, "Default");
    }
}
