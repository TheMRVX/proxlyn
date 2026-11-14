# CLI Commands & Secret Input

> 34 nodes · cohesion 0.09

## Key Concepts

- **main.rs** (35 connections) — `crates/proxlyn-cli/src/main.rs`
- **resolve_proxy_password_with()** (13 connections) — `crates/proxlyn-cli/src/main.rs`
- **Commands** (4 connections) — `crates/proxlyn-cli/src/main.rs`
- **main()** (4 connections) — `crates/proxlyn-cli/src/main.rs`
- **resolve_proxy_password()** (4 connections) — `crates/proxlyn-cli/src/main.rs`
- **read_password_from_stdin()** (3 connections) — `crates/proxlyn-cli/src/main.rs`
- **run_test_proxy()** (3 connections) — `crates/proxlyn-cli/src/main.rs`
- **test_resolve_proxy_password_stdin()** (3 connections) — `crates/proxlyn-cli/src/main.rs`
- **trim_trailing_line_endings()** (3 connections) — `crates/proxlyn-cli/src/main.rs`
- **Cli** (2 connections) — `crates/proxlyn-cli/src/main.rs`
- **Zeroizing** (2 connections)
- **test_resolve_proxy_password_anonymous_without_username()** (2 connections) — `crates/proxlyn-cli/src/main.rs`
- **test_resolve_proxy_password_cli_precedence()** (2 connections) — `crates/proxlyn-cli/src/main.rs`
- **test_resolve_proxy_password_env_fallback()** (2 connections) — `crates/proxlyn-cli/src/main.rs`
- **test_resolve_proxy_password_interactive_prompt()** (2 connections) — `crates/proxlyn-cli/src/main.rs`
- **test_resolve_proxy_password_non_interactive_error()** (2 connections) — `crates/proxlyn-cli/src/main.rs`
- **test_resolve_proxy_password_rejects_password_without_username()** (2 connections) — `crates/proxlyn-cli/src/main.rs`
- **ExitCode** (2 connections)
- **bufread** (1 connections)
- **TestProxy** (1 connections) — `crates/proxlyn-cli/src/main.rs`
- **Version** (1 connections) — `crates/proxlyn-cli/src/main.rs`
- **test_cli_parse_password_stdin_and_conflict()** (1 connections) — `crates/proxlyn-cli/src/main.rs`
- **test_cli_parse_test_proxy()** (1 connections) — `crates/proxlyn-cli/src/main.rs`
- **test_cli_parse_test_proxy_with_auth()** (1 connections) — `crates/proxlyn-cli/src/main.rs`
- **test_cli_parse_version()** (1 connections) — `crates/proxlyn-cli/src/main.rs`
- *... and 9 more nodes in this community*

## Relationships

- [ProxyConfig & ProxySecret](ProxyConfig_&_ProxySecret.md) (6 shared connections)
- [TargetAddr Parsing](TargetAddr_Parsing.md) (1 shared connections)
- [ProxyClient Trait](ProxyClient_Trait.md) (1 shared connections)
- [SOCKS5 Mock Integration Tests](SOCKS5_Mock_Integration_Tests.md) (1 shared connections)
- [Address & Error Tests](Address_&_Error_Tests.md) (1 shared connections)

## Source Files

- `crates/proxlyn-cli/src/main.rs`

## Audit Trail

- EXTRACTED: 58 (100%)
- INFERRED: 0 (0%)
- AMBIGUOUS: 0 (0%)

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*