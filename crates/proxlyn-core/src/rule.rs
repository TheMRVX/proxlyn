//! Sequential rule evaluation engine and matching contracts.
//!
//! Evaluates outbound connections against ordered user rules based on application,
//! destination identity ([`DestinationIdentity`]), and port ranges.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};

use crate::identity::{normalize_windows_path, ApplicationIdentity, DestinationIdentity};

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
    /// Parses an IPv4 CIDR string such as `192.168.1.0/24`.
    pub fn parse_cidr(s: &str) -> Option<Self> {
        let (ip_str, prefix_str) = s.split_once('/')?;
        let prefix: u8 = prefix_str.parse().ok()?;

        if let Ok(ipv4) = ip_str.parse::<Ipv4Addr>() {
            if prefix <= 32 {
                return Some(Self::Ipv4Net(ipv4, prefix));
            }
        } else if let Ok(ipv6) = ip_str.parse::<Ipv6Addr>() {
            if prefix <= 128 {
                return Some(Self::Ipv6Net(ipv6, prefix));
            }
        }
        None
    }

    /// Tests if an IP address falls within the specified network.
    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self, ip) {
            (Self::Exact(expected), actual) => *expected == actual,
            (Self::Ipv4Net(net, prefix), IpAddr::V4(actual)) => {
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

/// Domain pattern matcher supporting exact names and wildcard subdomains.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DomainPattern {
    /// Matches any hostname.
    Any,
    /// Exact match (case-insensitive), e.g. `example.com`.
    Exact(String),
    /// Wildcard suffix match, e.g. `*.example.com` matches `foo.example.com` and `example.com`.
    Wildcard(String),
}

impl DomainPattern {
    /// Parses a domain pattern string. If prefixed with `*.`, creates a wildcard matcher.
    pub fn parse(s: &str) -> Self {
        let trimmed = s.trim().to_ascii_lowercase();
        if trimmed == "*" {
            Self::Any
        } else if let Some(suffix) = trimmed.strip_prefix("*.") {
            Self::Wildcard(suffix.to_string())
        } else {
            Self::Exact(trimmed)
        }
    }

    /// Evaluates whether a candidate hostname matches this pattern.
    pub fn matches(&self, hostname: &str) -> bool {
        let host = hostname.trim().to_ascii_lowercase();
        match self {
            Self::Any => true,
            Self::Exact(expected) => host == *expected,
            Self::Wildcard(suffix) => {
                if host == *suffix {
                    true
                } else if let Some(prefix) = host.strip_suffix(suffix) {
                    prefix.ends_with('.')
                } else {
                    false
                }
            }
        }
    }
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
    /// Evaluates this matcher against a [`DestinationIdentity`].
    ///
    /// # Safety and Hostname Integrity
    /// Domain rules **only** match if `destination` carries a trusted hostname
    /// ([`DestinationIdentity::trusted_hostname`]). They will **never** match against bare IP addresses
    /// or ambiguous/untrusted candidate hostnames, preventing false-positive proxying on shared IPs.
    pub fn matches(&self, destination: &DestinationIdentity) -> bool {
        match self {
            Self::Any => true,
            Self::Domain(pattern) => {
                if let Some(trusted_host) = destination.trusted_hostname() {
                    pattern.matches(trusted_host)
                } else {
                    // Refuse to guess domain when only IP or untrusted candidate exists
                    false
                }
            }
            Self::Ip(net) => {
                if let Some(ip) = destination.ip() {
                    net.contains(ip)
                } else {
                    false
                }
            }
        }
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
    /// Tests if a port matches this criteria.
    pub fn matches(&self, port: u16) -> bool {
        match self {
            Self::Any => true,
            Self::Single(p) => *p == port,
            Self::Range(min, max) => port >= *min && port <= *max,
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
    /// Evaluates this rule against the given connection context.
    pub fn matches(&self, ctx: &ConnectionContext<'_>) -> bool {
        if !self.enabled {
            return false;
        }

        // 1. Application check
        let app_match =
            self.applications.is_empty() || self.applications.iter().any(|a| a.matches(ctx));
        if !app_match {
            return false;
        }

        // 2. Port check
        let port_match =
            self.ports.is_empty() || self.ports.iter().any(|p| p.matches(ctx.destination.port()));
        if !port_match {
            return false;
        }

        // 3. Target destination check
        let target_match =
            self.targets.is_empty() || self.targets.iter().any(|t| t.matches(ctx.destination));
        if !target_match {
            return false;
        }

        true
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

/// Ordered rule evaluation engine.
#[derive(Debug, Clone)]
pub struct RuleEngine {
    rules: Vec<Rule>,
    default_action: RuleAction,
}

impl RuleEngine {
    /// Creates a new `RuleEngine` with the specified default action.
    pub fn new(default_action: RuleAction) -> Self {
        Self {
            rules: Vec::new(),
            default_action,
        }
    }

    /// Adds a rule to the end of the evaluation list.
    pub fn add_rule(&mut self, rule: Rule) {
        self.rules.push(rule);
    }

    /// Evaluates the connection context sequentially.
    ///
    /// Returns the matched [`RuleAction`] and the matching rule name (or "Default").
    pub fn evaluate(&self, ctx: &ConnectionContext<'_>) -> (RuleAction, &str) {
        for rule in &self.rules {
            if rule.matches(ctx) {
                return (rule.action.clone(), rule.name.as_str());
            }
        }
        (self.default_action.clone(), "Default")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::HostnameProvenance;
    use std::net::{Ipv4Addr, Ipv6Addr};

    #[test]
    fn test_rule_ordering_first_match_wins() {
        let mut engine = RuleEngine::new(RuleAction::Direct);

        // Rule 1: High priority proxy rule for curl
        engine.add_rule(Rule {
            name: "Curl Proxy Rule".to_string(),
            enabled: true,
            applications: vec![ApplicationMatcher::BinaryName("curl.exe".to_string())],
            targets: vec![TargetMatcher::Any],
            ports: vec![],
            action: RuleAction::Proxy(1),
        });

        // Rule 2: Lower priority block rule for curl
        engine.add_rule(Rule {
            name: "Curl Block Rule".to_string(),
            enabled: true,
            applications: vec![ApplicationMatcher::BinaryName("curl.exe".to_string())],
            targets: vec![TargetMatcher::Any],
            ports: vec![],
            action: RuleAction::Block,
        });

        let dest = DestinationIdentity::from_explicit_domain("example.com", 80);
        let ctx = ConnectionContext::from_legacy(Some("curl.exe"), None, &dest);

        let (action, rule_name) = engine.evaluate(&ctx);
        assert_eq!(action, RuleAction::Proxy(1));
        assert_eq!(rule_name, "Curl Proxy Rule");
    }

    #[test]
    fn test_ambiguous_hostname_does_not_match_domain_rule() {
        let mut engine = RuleEngine::new(RuleAction::Direct);

        // Rule: Proxy all *.bank.com
        engine.add_rule(Rule {
            name: "Bank Domain Rule".to_string(),
            enabled: true,
            applications: vec![],
            targets: vec![TargetMatcher::Domain(DomainPattern::parse("*.bank.com"))],
            ports: vec![],
            action: RuleAction::Proxy(100),
        });

        let shared_ip = IpAddr::V4(Ipv4Addr::new(104, 26, 10, 1));

        // Connection carries untrusted candidate hostname
        let ambiguous_dest = DestinationIdentity::from_ip_with_candidate(
            shared_ip,
            443,
            "login.bank.com",
            HostnameProvenance::PassiveDnsObservation,
        );

        let ctx = ConnectionContext::from_legacy(None, None, &ambiguous_dest);

        // Must NOT match domain rule because candidate is untrusted; falls to Default
        let (action, rule_name) = engine.evaluate(&ctx);
        assert_eq!(action, RuleAction::Direct);
        assert_eq!(rule_name, "Default");
    }

    #[test]
    fn test_shared_destination_ip_different_domains() {
        let mut engine = RuleEngine::new(RuleAction::Direct);

        engine.add_rule(Rule {
            name: "Domain A".to_string(),
            enabled: true,
            applications: vec![],
            targets: vec![TargetMatcher::Domain(DomainPattern::parse("service-a.com"))],
            ports: vec![],
            action: RuleAction::Proxy(1),
        });

        engine.add_rule(Rule {
            name: "Domain B".to_string(),
            enabled: true,
            applications: vec![],
            targets: vec![TargetMatcher::Domain(DomainPattern::parse("service-b.com"))],
            ports: vec![],
            action: RuleAction::Block,
        });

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
    fn test_wildcard_matching() {
        let pattern = DomainPattern::parse("*.internal.net");
        assert!(pattern.matches("api.internal.net"));
        assert!(pattern.matches("deep.sub.api.internal.net"));
        assert!(pattern.matches("internal.net"));
        assert!(!pattern.matches("otherinternal.net"));
        assert!(!pattern.matches("external.net"));
    }

    #[test]
    fn test_ipv4_and_ipv6_cidr_matching() {
        let mut engine = RuleEngine::new(RuleAction::Direct);

        // IPv4 CIDR: 192.168.0.0/16
        engine.add_rule(Rule {
            name: "Local IPv4 Subnet".to_string(),
            enabled: true,
            applications: vec![],
            targets: vec![TargetMatcher::Ip(
                IpNetworkMatcher::parse_cidr("192.168.0.0/16").unwrap(),
            )],
            ports: vec![],
            action: RuleAction::Direct,
        });

        // IPv6 CIDR: fd00::/8
        engine.add_rule(Rule {
            name: "Private IPv6 Range".to_string(),
            enabled: true,
            applications: vec![],
            targets: vec![TargetMatcher::Ip(
                IpNetworkMatcher::parse_cidr("fd00::/8").unwrap(),
            )],
            ports: vec![],
            action: RuleAction::Proxy(2),
        });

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
    fn test_unknown_destination_default_rule() {
        let engine = RuleEngine::new(RuleAction::Block);

        let dest = DestinationIdentity::from_ip_and_port(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)), 53)
            .unwrap();
        let ctx = ConnectionContext::from_legacy(None, None, &dest);

        let (action, rule_name) = engine.evaluate(&ctx);
        assert_eq!(action, RuleAction::Block);
        assert_eq!(rule_name, "Default");
    }

    #[test]
    fn test_port_ranges_and_application_matching() {
        let mut engine = RuleEngine::new(RuleAction::Direct);

        engine.add_rule(Rule {
            name: "Game Ports".to_string(),
            enabled: true,
            applications: vec![ApplicationMatcher::BinaryName("game.exe".to_string())],
            targets: vec![TargetMatcher::Any],
            ports: vec![PortMatcher::Range(27000, 27050)],
            action: RuleAction::Proxy(9),
        });

        let dest_matching =
            DestinationIdentity::from_ip_and_port(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 27015)
                .unwrap();
        let ctx_matching = ConnectionContext::from_legacy(Some("game.exe"), None, &dest_matching);
        assert_eq!(engine.evaluate(&ctx_matching).0, RuleAction::Proxy(9));

        let dest_nonmatching =
            DestinationIdentity::from_ip_and_port(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 80)
                .unwrap();
        let ctx_nonmatching =
            ConnectionContext::from_legacy(Some("game.exe"), None, &dest_nonmatching);
        assert_eq!(engine.evaluate(&ctx_nonmatching).0, RuleAction::Direct);
    }

    #[test]
    fn test_destination_identity_simultaneous_ip_and_domain_matching() {
        let mut engine = RuleEngine::new(RuleAction::Direct);

        // Rule 1: Block malicious IP block 203.0.113.0/24
        engine.add_rule(Rule {
            name: "Block Evil CIDR".to_string(),
            enabled: true,
            applications: vec![],
            targets: vec![TargetMatcher::Ip(
                IpNetworkMatcher::parse_cidr("203.0.113.0/24").unwrap(),
            )],
            ports: vec![],
            action: RuleAction::Block,
        });

        // Rule 2: Proxy example.com
        engine.add_rule(Rule {
            name: "Proxy Example Domain".to_string(),
            enabled: true,
            applications: vec![],
            targets: vec![TargetMatcher::Domain(DomainPattern::parse("*.example.com"))],
            ports: vec![],
            action: RuleAction::Proxy(1),
        });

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

        engine.add_rule(Rule {
            name: "App Path Rule".to_string(),
            enabled: true,
            applications: vec![ApplicationMatcher::FullPath(PathBuf::from(
                "C:\\Tools\\Curl.exe",
            ))],
            targets: vec![TargetMatcher::Any],
            ports: vec![],
            action: RuleAction::Proxy(5),
        });

        let dest = DestinationIdentity::from_ip_and_port(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 80)
            .unwrap();

        // Originating app with lowercase and forward slashes (e.g. from MinGW / MSYS2)
        let app = ApplicationIdentity::from_path("c:/tools/curl.exe");
        let ctx = ConnectionContext::new(Some(&app), &dest);

        let (action, rule_name) = engine.evaluate(&ctx);
        assert_eq!(action, RuleAction::Proxy(5));
        assert_eq!(rule_name, "App Path Rule");
    }
}
