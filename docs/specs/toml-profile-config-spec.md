---
title: "TOML Profile Configuration & Atomic Reload — Specification"
status: implemented
owner: "TheMRVX"
last_updated: 2026-12-29
related_specs:
  - docs/specs/loopback-router-technical-spec.md
---

# TOML Profile Configuration & Atomic Reload — Specification

## 1. Context and Problem Statement

Proxlyn's `RuleEngine` enforces ordered routing, proxy registry validation, and fail-closed policies in memory, but lacks a declarative on-disk profile format and loader. Per [ADR-0003](../architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md), persistent configuration files must never store plaintext passwords or statically keyed secrets; they may store only a non-secret `credential_ref` resolved at runtime by the Windows integration layer.

This specification defines `TASK-M6-02` from the [MVP Task Plan](../engineering/MVP_TASK_PLAN.md) (tracked in [Issue #82](https://github.com/TheMRVX/proxlyn/issues/82)) and unblocks the headless Windows Service (`TASK-M6-03`) and management CLI (`TASK-M6-04`).

## 2. Goals and Non-Goals

- **Goals:**
  - Define a versioned, strict TOML schema (`schema_version = 1`) covering `[policy]`, `[[proxies]]`, and ordered `[[rules]]`.
  - Reject any plaintext password/secret key anywhere in the TOML document (case-insensitively and recursively) with `ConfigError::PlaintextSecretForbidden`.
  - Reject unknown fields (`#[serde(deny_unknown_fields)]`), unsupported schema versions, and files exceeding `1 MiB` (`MAX_CONFIG_FILE_BYTES`).
  - Keep `crates/proxlyn-core` OS-agnostic and `#![deny(unsafe_code)]` via the `CredentialResolver` trait returning `ProxySecret`.
  - Support dry-run structural validation (`ProfileConfig::validate_str` / `validate_file`) without requiring live credentials.
  - Support atomic full-configuration reload (`RuleEngine::apply_configuration` / `CompiledProfile::apply_to`) so failed reloads leave the active engine completely untouched.
- **Non-Goals:**
  - Direct Win32 Credential Manager / DPAPI calls inside `proxlyn-core` (lives in `crates/proxlyn-secrets`).
  - CLI subcommands (`TASK-M6-04`) or Windows Service file watchers (`TASK-M6-03`).
  - Modifications to `driver/`, `crates/proxlyn-cli/`, `crates/proxlyn-windows/`, `crates/proxlyn-secrets/`, or `crates/proxlyn-router/`.

## 3. Architecture and Loading Pipeline

```mermaid
flowchart LR
    File["TOML Profile File (<= 1 MiB)"] --> Scan["Recursive Plaintext Secret Scanner (ADR-0003)"]
    Scan --> Parse["Strict Typed TOML Deserialize (deny_unknown_fields)"]
    Parse --> Validate["Dry-Run Validation (No Secrets Needed)"]
    Parse --> Resolve["CredentialResolver::resolve(credential_ref)"]
    Resolve --> Compile["CompiledProfile (ProxyRegistry + Policy + Rules)"]
    Compile --> Atomic["RuleEngine::apply_configuration (Atomic Swap)"]
```

## 4. TOML v1 Schema Example

```toml
schema_version = 1

[policy]
default_action = "direct"          # "direct" | "block" | "proxy:<id>"
unknown_destination = "fail_closed" # "fail_closed" | "bypass_direct" | "fallback_to_default" | "proxy:<id>"
proxy_failure = "fail_closed"       # "fail_closed" | "bypass_direct" | "proxy:<id>"
wildcard_apex = "include_apex"      # "include_apex" | "subdomains_only"

[[proxies]]
id = 1
protocol = "socks5"                 # "socks5" (default) | "http" | "http_connect"
address = "127.0.0.1:1080"
username = "alice"
credential_ref = "corp-socks"       # non-secret reference resolved via CredentialResolver

[[proxies]]
id = 2
protocol = "http"
address = "proxy.internal:8080"

[[rules]]
name = "corp-domains"
enabled = true
action = "proxy:1"
applications = ["curl.exe", "C:\\Program Files\\App\\Tool.exe"]
targets = ["*.example.com", "10.0.0.0/8", "fd00::/8"]
ports = [443, "8000-8443"]
```

## 5. Security Boundaries

- **Plaintext secret prohibition (`ADR-0003`):** Every table key at every nesting depth is checked case-insensitively against forbidden secret keys (`password`, `pass`, `passwd`, `secret`, `proxy_password`, `auth_password`, `token`, `api_key`, `apikey`, `credential`, `credentials`, `private_key`, `basic_auth`). Only `credential_ref` is allowed.
- **Credential pairing:** `username` and `credential_ref` must either both be provided (non-empty) or both be omitted. Resolution failures fail closed (`ConfigError::CredentialResolution`) and never downgrade to anonymous authentication.
- **Bounded input:** Inputs larger than `1 MiB` (`MAX_CONFIG_FILE_BYTES`) are rejected before deserialization.
- **Memory safety:** `proxlyn-core` retains `#![deny(unsafe_code)]` and `#![deny(missing_docs)]`. Secrets are returned strictly as zero-on-drop `ProxySecret`.

## 6. Acceptance Criteria (`AC-ID` Table)

| AC-ID | Priority | Type | Condition (Given / When) | Expected Result (Observable) | Verification (Named Test) |
| --- | --- | --- | --- | --- | --- |
| AC-CFG-001 | P0 | Happy | Valid action, policy, and wildcard apex strings parsed | Exact `RuleAction`, `UnknownDestinationPolicy`, `ProxyFailurePolicy`, and `WildcardApexPolicy` variants returned | `cargo test -p proxlyn-core test_parse_action_and_policy_variants` |
| AC-CFG-002 | P0 | Happy | Full multi-proxy (`socks5` + `http`), multi-rule TOML profile loaded with mock `CredentialResolver` | `RuleEngine` evaluates rules accurately, stores resolved `ProxySecret` with redacted `Debug`, and preserves `ProxyProtocol` | `cargo test -p proxlyn-core --test config_integration test_load_full_profile_with_socks5_http_and_credential_ref` |
| AC-CFG-003 | P0 | Happy | `ProfileConfig::validate_str` called on authenticated profile containing `credential_ref` | Succeeds without requiring live credentials or resolver | `cargo test -p proxlyn-core --test config_integration test_validate_only_accepts_credential_ref_without_live_secrets` |
| AC-CFG-004 | P0 | Negative | Plaintext `password` / `secret` / `token` / `api_key` keys placed at top-level or nested tables (mixed case) | Rejected with `ConfigError::PlaintextSecretForbidden` | `cargo test -p proxlyn-core test_reject_plaintext_password_keys_nested_and_case_insensitive` |
| AC-CFG-005 | P0 | Boundary/Error | `username` specified without `credential_ref`, or `credential_ref` without `username`, or empty value | Rejected with `ConfigError::InvalidProxy` | `cargo test -p proxlyn-core test_reject_username_without_credential_ref_and_vice_versa` |
| AC-CFG-006 | P0 | Boundary/Error | Invalid CIDR (`10.0.0.0/33`), port `0`, reversed port range (`9000-8000`), invalid domain, or duplicate proxy ID | Rejected with typed `ConfigError` | `cargo test -p proxlyn-core --test config_integration test_reject_invalid_cidr_port_domain_and_duplicate_proxy_id` |
| AC-CFG-007 | P0 | Boundary/Error | Dangling `proxy:99` in rule action, `default_action`, `unknown_destination`, or `proxy_failure` | Rejected with `ConfigError::Validation` | `cargo test -p proxlyn-core --test config_integration test_reject_dangling_proxy_references_in_rules_and_policy` |
| AC-CFG-008 | P1 | Boundary/Error | Unknown TOML field or unsupported `schema_version` | Rejected with `ConfigError::TomlParse` or `UnsupportedSchemaVersion` | `cargo test -p proxlyn-core test_reject_unknown_fields_and_unsupported_schema_version` |
| AC-CFG-009 | P0 | Happy | Atomic reload attempted with invalid profile then valid replacement profile | Active engine remains unchanged on error; swaps registry, policy, and rules atomically on valid profile | `cargo test -p proxlyn-core --test config_integration test_atomic_reload_swaps_valid_profile_and_preserves_state_on_error` |
| AC-CFG-010 | P0 | Negative | `CredentialResolver` returns error for referenced `credential_ref` | Fails closed with `ConfigError::CredentialResolution`; never downgrades to anonymous auth | `cargo test -p proxlyn-core --test config_integration test_credential_resolution_failure_rejects_profile_load` |
| AC-CFG-011 | P1 | Boundary/Error | TOML input exceeds `MAX_CONFIG_FILE_BYTES` (1 MiB) | Rejected with `ConfigError::FileTooLarge` | `cargo test -p proxlyn-core test_reject_oversized_config_input` |
| AC-CFG-012 | P1 | Happy | Profile validated, loaded, and reloaded from temp TOML files on disk | `validate_file`, `load_rule_engine_from_file`, and `reload_rule_engine_from_file` behave identically to string APIs | `cargo test -p proxlyn-core --test config_integration test_load_and_validate_profile_from_temp_file` |
