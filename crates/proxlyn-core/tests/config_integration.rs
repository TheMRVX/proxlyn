//! Deterministic Tier 2 integration tests for TOML profile loading and atomic reload (`TASK-M6-02`).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;

use proxlyn_core::{
    load_rule_engine_from_file, load_rule_engine_from_str, reload_rule_engine_from_file,
    reload_rule_engine_from_str, ApplicationIdentity, ConfigError, ConnectionContext,
    DestinationIdentity, NoopCredentialResolver, ProfileConfig, ProxyProtocol, ProxySecret,
    RuleAction, RuleValidationError,
};

fn runtime_test_token(seed: u32) -> String {
    std::process::id()
        .wrapping_mul(31)
        .wrapping_add(seed)
        .to_string()
}

struct TempProfileFile {
    path: PathBuf,
}

impl TempProfileFile {
    fn new(name: &str, contents: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("proxlyn-cfg-{}-{name}.toml", std::process::id()));
        std::fs::write(&path, contents).unwrap();
        Self { path }
    }
}

impl Drop for TempProfileFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

// AC-CFG-002
#[test]
fn test_load_full_profile_with_socks5_http_and_credential_ref() {
    let profile = r#"
schema_version = 1

[policy]
default_action = "block"
unknown_destination = "fail_closed"
proxy_failure = "proxy:2"
wildcard_apex = "include_apex"

[[proxies]]
id = 1
protocol = "socks5"
address = "127.0.0.1:1080"
username = "alice"
credential_ref = "corp-socks"

[[proxies]]
id = 2
protocol = "http"
address = "127.0.0.1:8080"

[[rules]]
name = "corp-domains"
action = "proxy:1"
applications = ["curl.exe"]
targets = ["*.example.com"]
ports = [443, "8000-8443"]

[[rules]]
name = "lan-direct"
action = "direct"
targets = ["10.0.0.0/8", "fd00::/8"]
"#;

    let token = runtime_test_token(10);
    let resolver = |cred_ref: &str| {
        if cred_ref == "corp-socks" {
            Ok(ProxySecret::new(token.clone()))
        } else {
            Err(format!("unknown ref {cred_ref}"))
        }
    };

    let engine = load_rule_engine_from_str(profile, &resolver).unwrap();
    assert_eq!(engine.rules().len(), 2);

    let p1 = engine.get_proxy(1).unwrap();
    assert_eq!(p1.protocol, ProxyProtocol::Socks5);
    assert!(!format!("{p1:?}").contains(&token));
    assert!(format!("{p1:?}").contains("[REDACTED]"));

    let p2 = engine.get_proxy(2).unwrap();
    assert_eq!(p2.protocol, ProxyProtocol::HttpConnect);

    let app = ApplicationIdentity::from_binary_name("CURL.EXE");
    let domain_dest = DestinationIdentity::from_dns_correlated(
        IpAddr::V4(Ipv4Addr::new(198, 18, 0, 5)),
        443,
        "api.example.com",
    )
    .unwrap();
    let (action, rule_name) = engine.evaluate(&ConnectionContext::new(Some(&app), &domain_dest));
    assert_eq!(action, RuleAction::Proxy(1));
    assert_eq!(rule_name, "corp-domains");

    let lan_dest = DestinationIdentity::from_intentional_ip(
        IpAddr::V6(Ipv6Addr::new(0xfd00, 0, 0, 0, 0, 0, 0, 1)),
        22,
    )
    .unwrap();
    let (lan_action, lan_rule) = engine.evaluate(&ConnectionContext::new(None, &lan_dest));
    assert_eq!(lan_action, RuleAction::Direct);
    assert_eq!(lan_rule, "lan-direct");
}

// AC-CFG-003
#[test]
fn test_validate_only_accepts_credential_ref_without_live_secrets() {
    let profile = r#"
schema_version = 1

[[proxies]]
id = 1
protocol = "socks5"
address = "127.0.0.1:1080"
username = "alice"
credential_ref = "stored-in-wincred"

[[rules]]
name = "all-proxy"
action = "proxy:1"
"#;

    let parsed = ProfileConfig::validate_str(profile).unwrap();
    assert_eq!(parsed.proxies.len(), 1);
    assert_eq!(parsed.rules.len(), 1);
}

// AC-CFG-006
#[test]
fn test_reject_invalid_cidr_port_domain_and_duplicate_proxy_id() {
    let bad_cidr = r#"
[[rules]]
name = "bad-cidr"
action = "direct"
targets = ["10.0.0.0/33"]
"#;
    assert!(ProfileConfig::validate_str(bad_cidr).is_err());

    let zero_port = r#"
[[rules]]
name = "zero-port"
action = "direct"
ports = [0]
"#;
    assert!(ProfileConfig::validate_str(zero_port).is_err());

    let reversed_range = r#"
[[rules]]
name = "rev-port"
action = "direct"
ports = ["9000-8000"]
"#;
    assert!(ProfileConfig::validate_str(reversed_range).is_err());

    let bad_domain = r#"
[[rules]]
name = "bad-dom"
action = "direct"
targets = ["bad..example.com"]
"#;
    assert!(ProfileConfig::validate_str(bad_domain).is_err());

    let dup_proxy = r#"
[[proxies]]
id = 1
address = "127.0.0.1:1080"

[[proxies]]
id = 1
address = "127.0.0.1:1081"
"#;
    assert!(matches!(
        ProfileConfig::validate_str(dup_proxy),
        Err(ConfigError::DuplicateProxyId(1))
    ));
}

// AC-CFG-007
#[test]
fn test_reject_dangling_proxy_references_in_rules_and_policy() {
    let in_rule = r#"
[[rules]]
name = "dangling"
action = "proxy:99"
"#;
    assert!(matches!(
        ProfileConfig::validate_str(in_rule),
        Err(ConfigError::Validation(
            RuleValidationError::UnknownProxyId(99)
        ))
    ));

    let in_default = r#"
[policy]
default_action = "proxy:99"
"#;
    assert!(matches!(
        ProfileConfig::validate_str(in_default),
        Err(ConfigError::Validation(
            RuleValidationError::DanglingProxyReference { proxy_id: 99, .. }
        ))
    ));

    let in_unknown = r#"
[policy]
unknown_destination = "proxy:99"
"#;
    assert!(matches!(
        ProfileConfig::validate_str(in_unknown),
        Err(ConfigError::Validation(
            RuleValidationError::DanglingProxyReference { proxy_id: 99, .. }
        ))
    ));

    let in_failure = r#"
[policy]
proxy_failure = "proxy:99"
"#;
    assert!(matches!(
        ProfileConfig::validate_str(in_failure),
        Err(ConfigError::Validation(
            RuleValidationError::DanglingProxyReference { proxy_id: 99, .. }
        ))
    ));
}

// AC-CFG-009
#[test]
fn test_atomic_reload_swaps_valid_profile_and_preserves_state_on_error() {
    let profile_a = r#"
schema_version = 1
[policy]
default_action = "direct"

[[proxies]]
id = 1
address = "127.0.0.1:1080"

[[rules]]
name = "rule-a"
action = "proxy:1"
"#;
    let invalid_dangling = r#"
schema_version = 1
[[rules]]
name = "broken"
action = "proxy:999"
"#;
    let invalid_secret = r#"
schema_version = 1
[[proxies]]
id = 2
address = "127.0.0.1:8080"
password = "should-be-rejected"
"#;
    let profile_c = r#"
schema_version = 1
[policy]
default_action = "block"

[[proxies]]
id = 2
protocol = "http"
address = "127.0.0.1:8080"

[[rules]]
name = "rule-c"
action = "proxy:2"
"#;

    let mut engine = load_rule_engine_from_str(profile_a, &NoopCredentialResolver).unwrap();
    let dest = DestinationIdentity::from_intentional_ip(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 443)
        .unwrap();
    assert_eq!(
        engine.evaluate(&ConnectionContext::new(None, &dest)),
        (RuleAction::Proxy(1), "rule-a")
    );

    // Failed reloads must leave Profile A intact.
    assert!(
        reload_rule_engine_from_str(&mut engine, invalid_dangling, &NoopCredentialResolver)
            .is_err()
    );
    assert!(
        reload_rule_engine_from_str(&mut engine, invalid_secret, &NoopCredentialResolver).is_err()
    );
    assert_eq!(
        engine.evaluate(&ConnectionContext::new(None, &dest)),
        (RuleAction::Proxy(1), "rule-a")
    );

    // Valid reload replaces registry, policy, and rules atomically.
    reload_rule_engine_from_str(&mut engine, profile_c, &NoopCredentialResolver).unwrap();
    assert_eq!(engine.get_proxy(1), None);
    assert_eq!(
        engine.get_proxy(2).unwrap().protocol,
        ProxyProtocol::HttpConnect
    );
    assert_eq!(engine.policy().default_action, RuleAction::Block);
    assert_eq!(
        engine.evaluate(&ConnectionContext::new(None, &dest)),
        (RuleAction::Proxy(2), "rule-c")
    );
}

// AC-CFG-010
#[test]
fn test_credential_resolution_failure_rejects_profile_load() {
    let profile = r#"
schema_version = 1
[[proxies]]
id = 1
address = "127.0.0.1:1080"
username = "alice"
credential_ref = "missing-ref"
"#;

    let err = load_rule_engine_from_str(profile, &NoopCredentialResolver).unwrap_err();
    assert!(matches!(
        err,
        ConfigError::CredentialResolution { credential_ref, .. } if credential_ref == "missing-ref"
    ));
}

// AC-CFG-012
#[test]
fn test_load_and_validate_profile_from_temp_file() {
    let profile_v1 = r#"
schema_version = 1
[[proxies]]
id = 1
address = "127.0.0.1:1080"
[[rules]]
name = "v1"
action = "proxy:1"
"#;
    let profile_v2 = r#"
schema_version = 1
[[rules]]
name = "v2"
action = "direct"
"#;

    let f1 = TempProfileFile::new("v1", profile_v1);
    let f2 = TempProfileFile::new("v2", profile_v2);

    ProfileConfig::validate_file(&f1.path).unwrap();
    let mut engine = load_rule_engine_from_file(&f1.path, &NoopCredentialResolver).unwrap();
    let dest = DestinationIdentity::from_intentional_ip(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)), 443)
        .unwrap();
    assert_eq!(
        engine.evaluate(&ConnectionContext::new(None, &dest)),
        (RuleAction::Proxy(1), "v1")
    );

    reload_rule_engine_from_file(&mut engine, &f2.path, &NoopCredentialResolver).unwrap();
    assert_eq!(
        engine.evaluate(&ConnectionContext::new(None, &dest)),
        (RuleAction::Direct, "v2")
    );
}
