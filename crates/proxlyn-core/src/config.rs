//! Declarative TOML profile configuration loader, validator, and atomic reload helpers.
//!
//! Enforces [ADR-0003] by rejecting any plaintext password or secret key anywhere in
//! the TOML document. Authenticated proxies store only a non-secret `credential_ref`
//! resolved at compile time via [`CredentialResolver`].

use std::collections::HashSet;
use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::address::TargetAddr;
use crate::protocol::{ProxyConfig, ProxyProtocol, ProxySecret};
use crate::rule::{
    ApplicationMatcher, DomainPattern, IpNetworkMatcher, PortMatcher, ProxyFailurePolicy,
    ProxyRegistry, RoutingPolicy, Rule, RuleAction, RuleEngine, RuleValidationError, TargetMatcher,
    UnknownDestinationPolicy, WildcardApexPolicy,
};

/// Current supported TOML profile schema version.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Maximum allowed size of a TOML profile file in bytes (1 MiB).
pub const MAX_CONFIG_FILE_BYTES: usize = 1024 * 1024;

/// Lowercase TOML key names strictly forbidden anywhere in profile files (ADR-0003).
const FORBIDDEN_SECRET_KEYS: &[&str] = &[
    "password",
    "pass",
    "passwd",
    "secret",
    "proxy_password",
    "auth_password",
    "token",
    "api_key",
    "apikey",
    "credential",
    "credentials",
    "private_key",
    "basic_auth",
];

/// Errors returned while reading, validating, or compiling a TOML profile configuration.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// Failed to read a configuration file from disk.
    #[error("I/O error reading profile configuration: {0}")]
    Io(#[from] io::Error),

    /// Input exceeded [`MAX_CONFIG_FILE_BYTES`].
    #[error("Profile configuration size ({size} bytes) exceeds maximum allowed ({max} bytes)")]
    FileTooLarge {
        /// Actual size in bytes.
        size: usize,
        /// Maximum permitted size in bytes.
        max: usize,
    },

    /// TOML syntax or schema deserialization error.
    #[error("TOML parse error: {0}")]
    TomlParse(#[from] toml::de::Error),

    /// A forbidden plaintext secret field was detected inside the TOML document.
    #[error(
        "Plaintext secret field '{key}' at '{path}' is forbidden in profile files (ADR-0003); use 'credential_ref' instead"
    )]
    PlaintextSecretForbidden {
        /// Offending TOML key name.
        key: String,
        /// Logical path inside the TOML document.
        path: String,
    },

    /// The `schema_version` field is not supported by this build.
    #[error("Unsupported profile schema_version {0} (expected {CURRENT_SCHEMA_VERSION})")]
    UnsupportedSchemaVersion(u32),

    /// Two `[[proxies]]` entries declared the same numeric ID.
    #[error("Duplicate proxy ID {0} in profile configuration")]
    DuplicateProxyId(u32),

    /// Invalid field in a `[[proxies]]` entry.
    #[error("Invalid proxy entry id={id}: {reason}")]
    InvalidProxy {
        /// Proxy identifier.
        id: u32,
        /// Description of the validation failure.
        reason: String,
    },

    /// Invalid field in the `[policy]` section.
    #[error("Invalid routing policy: {0}")]
    InvalidPolicy(String),

    /// Invalid field in a `[[rules]]` entry.
    #[error("Invalid rule '{name}': {reason}")]
    InvalidRule {
        /// Rule name.
        name: String,
        /// Description of the validation failure.
        reason: String,
    },

    /// Failed to resolve a `credential_ref` through [`CredentialResolver`].
    #[error("Failed to resolve credential_ref '{credential_ref}': {reason}")]
    CredentialResolution {
        /// The referenced credential identifier.
        credential_ref: String,
        /// Error message returned by the resolver.
        reason: String,
    },

    /// Compiled rule engine validation failed.
    #[error("Rule engine validation failed: {0}")]
    Validation(#[from] RuleValidationError),
}

/// OS-agnostic credential resolver turning a non-secret `credential_ref` into a [`ProxySecret`].
///
/// Production Windows integrations implement this trait on top of `proxlyn-secrets`
/// (`CredentialManagerStore` or `DpapiStore`) while keeping `proxlyn-core` free of `unsafe` code.
pub trait CredentialResolver {
    /// Resolves `credential_ref` to its corresponding zero-on-drop [`ProxySecret`].
    fn resolve(&self, credential_ref: &str) -> Result<ProxySecret, String>;
}

impl<F> CredentialResolver for F
where
    F: Fn(&str) -> Result<ProxySecret, String>,
{
    fn resolve(&self, credential_ref: &str) -> Result<ProxySecret, String> {
        self(credential_ref)
    }
}

/// Default [`CredentialResolver`] that rejects every credential reference.
///
/// Useful for anonymous-only profiles where any `credential_ref` should fail closed.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopCredentialResolver;

impl CredentialResolver for NoopCredentialResolver {
    fn resolve(&self, credential_ref: &str) -> Result<ProxySecret, String> {
        Err(format!(
            "No credential resolver configured for credential_ref '{credential_ref}'"
        ))
    }
}

fn default_schema_version() -> u32 {
    CURRENT_SCHEMA_VERSION
}

fn default_action_str() -> String {
    "direct".to_string()
}

fn default_fail_closed_str() -> String {
    "fail_closed".to_string()
}

fn default_wildcard_apex_str() -> String {
    "include_apex".to_string()
}

fn default_protocol_str() -> String {
    "socks5".to_string()
}

fn default_enabled() -> bool {
    true
}

/// Top-level declarative TOML profile configuration (`schema_version = 1`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileConfig {
    /// Schema version (must equal [`CURRENT_SCHEMA_VERSION`]).
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Global routing policy defaults.
    #[serde(default)]
    pub policy: PolicyConfig,
    /// Upstream proxy definitions.
    #[serde(default)]
    pub proxies: Vec<ProxyProfileEntry>,
    /// Ordered routing rules (first match wins).
    #[serde(default)]
    pub rules: Vec<RuleProfileEntry>,
}

/// Declarative `[policy]` section.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyConfig {
    /// Action when no rule matches (`"direct"`, `"block"`, or `"proxy:<id>"`).
    #[serde(default = "default_action_str")]
    pub default_action: String,
    /// Policy for ambiguous or missing hostnames (`"fail_closed"`, `"bypass_direct"`, `"fallback_to_default"`, or `"proxy:<id>"`).
    #[serde(default = "default_fail_closed_str")]
    pub unknown_destination: String,
    /// Policy when an upstream proxy fails (`"fail_closed"`, `"bypass_direct"`, or `"proxy:<id>"`).
    #[serde(default = "default_fail_closed_str")]
    pub proxy_failure: String,
    /// Wildcard domain apex matching behavior (`"include_apex"` or `"subdomains_only"`).
    #[serde(default = "default_wildcard_apex_str")]
    pub wildcard_apex: String,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            default_action: default_action_str(),
            unknown_destination: default_fail_closed_str(),
            proxy_failure: default_fail_closed_str(),
            wildcard_apex: default_wildcard_apex_str(),
        }
    }
}

/// Declarative `[[proxies]]` entry.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProxyProfileEntry {
    /// Unique numeric proxy identifier referenced by rules and policies.
    pub id: u32,
    /// Upstream protocol (`"socks5"`, `"http"`, or `"http_connect"`).
    #[serde(default = "default_protocol_str")]
    pub protocol: String,
    /// Upstream proxy address (`host:port` or `[ipv6]:port`).
    pub address: String,
    /// Optional username for upstream authentication (must be paired with `credential_ref`).
    pub username: Option<String>,
    /// Optional non-secret credential reference resolved via [`CredentialResolver`].
    pub credential_ref: Option<String>,
}

/// Declarative port matcher entry supporting either a numeric port or string range/wildcard.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum PortSpec {
    /// Single numeric port (e.g. `443`).
    Number(u16),
    /// String port specification (`"*"`, `"443"`, or `"8000-8443"`).
    Text(String),
}

/// Declarative `[[rules]]` entry.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleProfileEntry {
    /// Human-readable rule name.
    pub name: String,
    /// Whether this rule is active (default: `true`).
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// Rule action (`"direct"`, `"block"`, or `"proxy:<id>"`).
    pub action: String,
    /// Optional application matchers (binary name or full Windows path; empty implies any).
    #[serde(default)]
    pub applications: Vec<String>,
    /// Optional target matchers (exact IP, CIDR, domain, wildcard domain, or `"*"`; empty implies any).
    #[serde(default)]
    pub targets: Vec<String>,
    /// Optional port matchers (empty implies any).
    #[serde(default)]
    pub ports: Vec<PortSpec>,
}

/// Validated, compiled profile ready to instantiate or atomically reload a [`RuleEngine`].
#[derive(Debug, Clone)]
pub struct CompiledProfile {
    proxy_registry: ProxyRegistry,
    policy: RoutingPolicy,
    rules: Vec<Rule>,
}

impl CompiledProfile {
    /// Consumes this compiled profile into a validated [`RuleEngine`].
    pub fn into_rule_engine(self) -> Result<RuleEngine, ConfigError> {
        let mut engine = RuleEngine::with_registry_and_policy(self.proxy_registry, self.policy)?;
        engine.set_rules(self.rules)?;
        engine.validate_configuration()?;
        Ok(engine)
    }

    /// Atomically applies this compiled profile to an existing [`RuleEngine`].
    ///
    /// If validation fails for any reason, `engine` remains unmodified.
    pub fn apply_to(self, engine: &mut RuleEngine) -> Result<(), ConfigError> {
        engine.apply_configuration(self.proxy_registry, self.policy, self.rules)?;
        Ok(())
    }
}

impl ProfileConfig {
    /// Parses a TOML string, rejecting forbidden plaintext secret keys, unknown fields, and
    /// unsupported schema versions.
    pub fn parse_str(input: &str) -> Result<Self, ConfigError> {
        if input.len() > MAX_CONFIG_FILE_BYTES {
            return Err(ConfigError::FileTooLarge {
                size: input.len(),
                max: MAX_CONFIG_FILE_BYTES,
            });
        }

        let raw: toml::Value = toml::from_str(input)?;
        reject_forbidden_secret_keys(&raw, "$")?;

        let config: Self = toml::from_str(input)?;
        if config.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion(config.schema_version));
        }

        Ok(config)
    }

    /// Reads and parses a TOML profile file from disk (bounded to [`MAX_CONFIG_FILE_BYTES`]).
    pub fn parse_file(path: &Path) -> Result<Self, ConfigError> {
        let metadata = std::fs::metadata(path)?;
        if metadata.len() > MAX_CONFIG_FILE_BYTES as u64 {
            return Err(ConfigError::FileTooLarge {
                size: metadata.len() as usize,
                max: MAX_CONFIG_FILE_BYTES,
            });
        }

        let contents = std::fs::read_to_string(path)?;
        Self::parse_str(&contents)
    }

    /// Performs dry-run structural and semantic validation without resolving live credentials.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let compiled = self.compile_internal(None)?;
        let _engine = compiled.into_rule_engine()?;
        Ok(())
    }

    /// Parses and validates a TOML string without requiring live credentials.
    pub fn validate_str(input: &str) -> Result<Self, ConfigError> {
        let cfg = Self::parse_str(input)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Reads, parses, and validates a TOML file without requiring live credentials.
    pub fn validate_file(path: &Path) -> Result<Self, ConfigError> {
        let cfg = Self::parse_file(path)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Compiles this profile into a [`CompiledProfile`], resolving every `credential_ref` via `resolver`.
    pub fn compile(
        &self,
        resolver: &dyn CredentialResolver,
    ) -> Result<CompiledProfile, ConfigError> {
        let compiled = self.compile_internal(Some(resolver))?;
        // Validate the compiled configuration before returning it.
        compiled.policy.validate(&compiled.proxy_registry)?;
        for rule in &compiled.rules {
            rule.validate(Some(&compiled.proxy_registry))?;
        }
        Ok(compiled)
    }

    fn compile_internal(
        &self,
        resolver: Option<&dyn CredentialResolver>,
    ) -> Result<CompiledProfile, ConfigError> {
        if self.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion(self.schema_version));
        }

        let mut seen_ids = HashSet::new();
        let mut registry = ProxyRegistry::new();
        for entry in &self.proxies {
            if !seen_ids.insert(entry.id) {
                return Err(ConfigError::DuplicateProxyId(entry.id));
            }
            let proxy_cfg = compile_proxy_entry(entry, resolver)?;
            registry.register(entry.id, proxy_cfg);
        }

        let (policy, apex_policy) = compile_policy(&self.policy)?;
        let mut rules = Vec::with_capacity(self.rules.len());
        for entry in &self.rules {
            rules.push(compile_rule_entry(entry, apex_policy)?);
        }

        Ok(CompiledProfile {
            proxy_registry: registry,
            policy,
            rules,
        })
    }
}

/// Parses, resolves credentials, validates, and constructs a [`RuleEngine`] from a TOML string.
pub fn load_rule_engine_from_str(
    input: &str,
    resolver: &dyn CredentialResolver,
) -> Result<RuleEngine, ConfigError> {
    let cfg = ProfileConfig::parse_str(input)?;
    cfg.compile(resolver)?.into_rule_engine()
}

/// Reads, parses, resolves credentials, validates, and constructs a [`RuleEngine`] from a TOML file.
pub fn load_rule_engine_from_file(
    path: &Path,
    resolver: &dyn CredentialResolver,
) -> Result<RuleEngine, ConfigError> {
    let cfg = ProfileConfig::parse_file(path)?;
    cfg.compile(resolver)?.into_rule_engine()
}

/// Atomically reloads `engine` from a TOML string. On error, `engine` is left unchanged.
pub fn reload_rule_engine_from_str(
    engine: &mut RuleEngine,
    input: &str,
    resolver: &dyn CredentialResolver,
) -> Result<(), ConfigError> {
    let cfg = ProfileConfig::parse_str(input)?;
    cfg.compile(resolver)?.apply_to(engine)
}

/// Atomically reloads `engine` from a TOML file. On error, `engine` is left unchanged.
pub fn reload_rule_engine_from_file(
    engine: &mut RuleEngine,
    path: &Path,
    resolver: &dyn CredentialResolver,
) -> Result<(), ConfigError> {
    let cfg = ProfileConfig::parse_file(path)?;
    cfg.compile(resolver)?.apply_to(engine)
}

fn reject_forbidden_secret_keys(value: &toml::Value, path: &str) -> Result<(), ConfigError> {
    match value {
        toml::Value::Table(table) => {
            for (key, child) in table {
                let child_path = format!("{path}.{key}");
                let key_lower = key.to_ascii_lowercase();
                if FORBIDDEN_SECRET_KEYS.contains(&key_lower.as_str()) {
                    return Err(ConfigError::PlaintextSecretForbidden {
                        key: key.clone(),
                        path: child_path,
                    });
                }
                reject_forbidden_secret_keys(child, &child_path)?;
            }
            Ok(())
        }
        toml::Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}[{idx}]");
                reject_forbidden_secret_keys(item, &item_path)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn compile_proxy_entry(
    entry: &ProxyProfileEntry,
    resolver: Option<&dyn CredentialResolver>,
) -> Result<ProxyConfig, ConfigError> {
    let protocol = parse_protocol(&entry.protocol).map_err(|reason| ConfigError::InvalidProxy {
        id: entry.id,
        reason,
    })?;

    let server_addr =
        entry
            .address
            .parse::<TargetAddr>()
            .map_err(|err| ConfigError::InvalidProxy {
                id: entry.id,
                reason: format!("invalid proxy address '{}': {err}", entry.address),
            })?;

    match (&entry.username, &entry.credential_ref) {
        (None, None) => Ok(ProxyConfig::anonymous_with_protocol(protocol, server_addr)),
        (Some(_), None) => Err(ConfigError::InvalidProxy {
            id: entry.id,
            reason: "username requires a paired credential_ref".to_string(),
        }),
        (None, Some(_)) => Err(ConfigError::InvalidProxy {
            id: entry.id,
            reason: "credential_ref requires a paired username".to_string(),
        }),
        (Some(user), Some(cred_ref)) => {
            let trimmed_user = user.trim();
            let trimmed_ref = cred_ref.trim();
            if trimmed_user.is_empty() {
                return Err(ConfigError::InvalidProxy {
                    id: entry.id,
                    reason: "username cannot be empty".to_string(),
                });
            }
            if trimmed_ref.is_empty() {
                return Err(ConfigError::InvalidProxy {
                    id: entry.id,
                    reason: "credential_ref cannot be empty".to_string(),
                });
            }

            if let Some(res) = resolver {
                let secret = res.resolve(trimmed_ref).map_err(|reason| {
                    ConfigError::CredentialResolution {
                        credential_ref: trimmed_ref.to_string(),
                        reason,
                    }
                })?;
                Ok(ProxyConfig::with_auth_and_protocol(
                    protocol,
                    server_addr,
                    trimmed_user.to_string(),
                    secret,
                ))
            } else {
                // Dry-run validation: avoid allocating any dummy ProxySecret.
                Ok(ProxyConfig::anonymous_with_protocol(protocol, server_addr))
            }
        }
    }
}

fn compile_policy(cfg: &PolicyConfig) -> Result<(RoutingPolicy, WildcardApexPolicy), ConfigError> {
    let default_action = parse_action(&cfg.default_action).map_err(ConfigError::InvalidPolicy)?;
    let unknown_destination_policy = parse_unknown_destination_policy(&cfg.unknown_destination)
        .map_err(ConfigError::InvalidPolicy)?;
    let proxy_failure_policy =
        parse_proxy_failure_policy(&cfg.proxy_failure).map_err(ConfigError::InvalidPolicy)?;
    let apex_policy =
        parse_wildcard_apex_policy(&cfg.wildcard_apex).map_err(ConfigError::InvalidPolicy)?;

    Ok((
        RoutingPolicy {
            default_action,
            unknown_destination_policy,
            proxy_failure_policy,
        },
        apex_policy,
    ))
}

fn compile_rule_entry(
    entry: &RuleProfileEntry,
    apex_policy: WildcardApexPolicy,
) -> Result<Rule, ConfigError> {
    let action = parse_action(&entry.action).map_err(|reason| ConfigError::InvalidRule {
        name: entry.name.clone(),
        reason,
    })?;

    let mut rule = Rule::new(entry.name.clone(), action)?;
    rule.enabled = entry.enabled;

    for app in &entry.applications {
        rule.applications.push(parse_application_matcher(app)?);
    }

    for target in &entry.targets {
        rule.targets
            .push(parse_target_matcher(target, apex_policy)?);
    }

    for port in &entry.ports {
        rule.ports.push(
            parse_port_spec(port).map_err(|reason| ConfigError::InvalidRule {
                name: entry.name.clone(),
                reason,
            })?,
        );
    }

    Ok(rule)
}

fn parse_protocol(raw: &str) -> Result<ProxyProtocol, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "socks5" => Ok(ProxyProtocol::Socks5),
        "http" | "http_connect" | "http-connect" => Ok(ProxyProtocol::HttpConnect),
        other => Err(format!(
            "unsupported proxy protocol '{other}' (expected 'socks5' or 'http')"
        )),
    }
}

fn parse_action(raw: &str) -> Result<RuleAction, String> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized == "direct" {
        return Ok(RuleAction::Direct);
    }
    if normalized == "block" {
        return Ok(RuleAction::Block);
    }
    if let Some(id_str) = normalized.strip_prefix("proxy:") {
        let id = id_str
            .trim()
            .parse::<u32>()
            .map_err(|_| format!("invalid proxy ID in action '{raw}'"))?;
        return Ok(RuleAction::Proxy(id));
    }
    Err(format!(
        "invalid action '{raw}' (expected 'direct', 'block', or 'proxy:<id>')"
    ))
}

fn parse_unknown_destination_policy(raw: &str) -> Result<UnknownDestinationPolicy, String> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized == "fail_closed" || normalized == "fail-closed" {
        return Ok(UnknownDestinationPolicy::FailClosed);
    }
    if normalized == "bypass_direct" || normalized == "bypass-direct" {
        return Ok(UnknownDestinationPolicy::BypassDirect);
    }
    if normalized == "fallback_to_default" || normalized == "fallback-to-default" {
        return Ok(UnknownDestinationPolicy::FallbackToDefault);
    }
    if let Some(id_str) = normalized.strip_prefix("proxy:") {
        let id = id_str
            .trim()
            .parse::<u32>()
            .map_err(|_| format!("invalid proxy ID in unknown_destination '{raw}'"))?;
        return Ok(UnknownDestinationPolicy::RouteToProxy(id));
    }
    Err(format!(
        "invalid unknown_destination policy '{raw}' (expected 'fail_closed', 'bypass_direct', 'fallback_to_default', or 'proxy:<id>')"
    ))
}

fn parse_proxy_failure_policy(raw: &str) -> Result<ProxyFailurePolicy, String> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized == "fail_closed" || normalized == "fail-closed" {
        return Ok(ProxyFailurePolicy::FailClosed);
    }
    if normalized == "bypass_direct" || normalized == "bypass-direct" {
        return Ok(ProxyFailurePolicy::BypassDirect);
    }
    if let Some(id_str) = normalized.strip_prefix("proxy:") {
        let id = id_str
            .trim()
            .parse::<u32>()
            .map_err(|_| format!("invalid proxy ID in proxy_failure '{raw}'"))?;
        return Ok(ProxyFailurePolicy::FallbackProxy(id));
    }
    Err(format!(
        "invalid proxy_failure policy '{raw}' (expected 'fail_closed', 'bypass_direct', or 'proxy:<id>')"
    ))
}

fn parse_wildcard_apex_policy(raw: &str) -> Result<WildcardApexPolicy, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "include_apex" | "include-apex" => Ok(WildcardApexPolicy::IncludeApex),
        "subdomains_only" | "subdomains-only" => Ok(WildcardApexPolicy::SubdomainsOnly),
        other => Err(format!(
            "invalid wildcard_apex policy '{other}' (expected 'include_apex' or 'subdomains_only')"
        )),
    }
}

fn parse_application_matcher(raw: &str) -> Result<ApplicationMatcher, ConfigError> {
    let trimmed = raw.trim();
    if trimmed == "*" {
        return Ok(ApplicationMatcher::Any);
    }
    let matcher = if trimmed.contains('\\') || trimmed.contains('/') || trimmed.contains(':') {
        ApplicationMatcher::FullPath(PathBuf::from(trimmed))
    } else {
        ApplicationMatcher::BinaryName(trimmed.to_string())
    };
    matcher.validate()?;
    Ok(matcher)
}

fn parse_target_matcher(
    raw: &str,
    apex_policy: WildcardApexPolicy,
) -> Result<TargetMatcher, ConfigError> {
    let trimmed = raw.trim();
    if trimmed == "*" {
        return Ok(TargetMatcher::Any);
    }
    if trimmed.contains('/') {
        return Ok(TargetMatcher::Ip(IpNetworkMatcher::parse_cidr(trimmed)?));
    }
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return Ok(TargetMatcher::Ip(IpNetworkMatcher::Exact(ip)));
    }
    Ok(TargetMatcher::Domain(
        DomainPattern::parse_with_apex_policy(trimmed, apex_policy)?,
    ))
}

fn parse_port_spec(spec: &PortSpec) -> Result<PortMatcher, String> {
    match spec {
        PortSpec::Number(port) => PortMatcher::single(*port).map_err(|e| e.to_string()),
        PortSpec::Text(s) => {
            let trimmed = s.trim();
            if trimmed == "*" {
                return Ok(PortMatcher::Any);
            }
            if let Some((min_str, max_str)) = trimmed.split_once('-') {
                let min = min_str
                    .trim()
                    .parse::<u16>()
                    .map_err(|_| format!("invalid range start in port spec '{s}'"))?;
                let max = max_str
                    .trim()
                    .parse::<u16>()
                    .map_err(|_| format!("invalid range end in port spec '{s}'"))?;
                return PortMatcher::range(min, max).map_err(|e| e.to_string());
            }
            let port = trimmed
                .parse::<u16>()
                .map_err(|_| format!("invalid port spec '{s}'"))?;
            PortMatcher::single(port).map_err(|e| e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // AC-CFG-001
    #[test]
    fn test_parse_action_and_policy_variants() {
        assert_eq!(parse_action("direct").unwrap(), RuleAction::Direct);
        assert_eq!(parse_action("BLOCK").unwrap(), RuleAction::Block);
        assert_eq!(parse_action("proxy:42").unwrap(), RuleAction::Proxy(42));
        assert!(parse_action("proxy:abc").is_err());
        assert!(parse_action("unknown").is_err());

        assert_eq!(
            parse_unknown_destination_policy("fail_closed").unwrap(),
            UnknownDestinationPolicy::FailClosed
        );
        assert_eq!(
            parse_unknown_destination_policy("bypass-direct").unwrap(),
            UnknownDestinationPolicy::BypassDirect
        );
        assert_eq!(
            parse_unknown_destination_policy("fallback_to_default").unwrap(),
            UnknownDestinationPolicy::FallbackToDefault
        );
        assert_eq!(
            parse_unknown_destination_policy("proxy:7").unwrap(),
            UnknownDestinationPolicy::RouteToProxy(7)
        );

        assert_eq!(
            parse_proxy_failure_policy("fail_closed").unwrap(),
            ProxyFailurePolicy::FailClosed
        );
        assert_eq!(
            parse_proxy_failure_policy("bypass_direct").unwrap(),
            ProxyFailurePolicy::BypassDirect
        );
        assert_eq!(
            parse_proxy_failure_policy("proxy:3").unwrap(),
            ProxyFailurePolicy::FallbackProxy(3)
        );

        assert_eq!(
            parse_wildcard_apex_policy("include_apex").unwrap(),
            WildcardApexPolicy::IncludeApex
        );
        assert_eq!(
            parse_wildcard_apex_policy("subdomains_only").unwrap(),
            WildcardApexPolicy::SubdomainsOnly
        );
    }

    // AC-CFG-004
    #[test]
    fn test_reject_plaintext_password_keys_nested_and_case_insensitive() {
        let samples = [
            "password = \"x\"\n",
            "[[proxies]]\nid = 1\naddress = \"127.0.0.1:1080\"\nPassword = \"x\"\n",
            "[[proxies]]\nid = 1\naddress = \"127.0.0.1:1080\"\nsecret = \"x\"\n",
            "[[proxies]]\nid = 1\naddress = \"127.0.0.1:1080\"\napi_key = \"x\"\n",
            "[[proxies]]\nid = 1\naddress = \"127.0.0.1:1080\"\ntoken = \"x\"\n",
            "[[rules]]\nname = \"r\"\naction = \"direct\"\nproxy_password = \"x\"\n",
        ];

        for toml_text in samples {
            let err = ProfileConfig::parse_str(toml_text).unwrap_err();
            assert!(
                matches!(err, ConfigError::PlaintextSecretForbidden { .. }),
                "Expected PlaintextSecretForbidden for:\n{toml_text}\nGot: {err:?}"
            );
        }
    }

    // AC-CFG-005
    #[test]
    fn test_reject_username_without_credential_ref_and_vice_versa() {
        let user_only = r#"
schema_version = 1
[[proxies]]
id = 1
address = "127.0.0.1:1080"
username = "alice"
"#;
        assert!(matches!(
            ProfileConfig::validate_str(user_only),
            Err(ConfigError::InvalidProxy { id: 1, .. })
        ));

        let ref_only = r#"
schema_version = 1
[[proxies]]
id = 2
address = "127.0.0.1:1080"
credential_ref = "my-ref"
"#;
        assert!(matches!(
            ProfileConfig::validate_str(ref_only),
            Err(ConfigError::InvalidProxy { id: 2, .. })
        ));

        let empty_ref = r#"
schema_version = 1
[[proxies]]
id = 3
address = "127.0.0.1:1080"
username = "alice"
credential_ref = "   "
"#;
        assert!(matches!(
            ProfileConfig::validate_str(empty_ref),
            Err(ConfigError::InvalidProxy { id: 3, .. })
        ));
    }

    // AC-CFG-008
    #[test]
    fn test_reject_unknown_fields_and_unsupported_schema_version() {
        let unknown_field = r#"
schema_version = 1
unexpected_option = true
"#;
        assert!(matches!(
            ProfileConfig::parse_str(unknown_field),
            Err(ConfigError::TomlParse(_))
        ));

        let bad_version = "schema_version = 2\n";
        assert!(matches!(
            ProfileConfig::parse_str(bad_version),
            Err(ConfigError::UnsupportedSchemaVersion(2))
        ));
    }

    // AC-CFG-011
    #[test]
    fn test_reject_oversized_config_input() {
        let huge = " ".repeat(MAX_CONFIG_FILE_BYTES + 1);
        assert!(matches!(
            ProfileConfig::parse_str(&huge),
            Err(ConfigError::FileTooLarge { .. })
        ));
    }
}
