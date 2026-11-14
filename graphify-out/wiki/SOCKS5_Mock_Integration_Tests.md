# SOCKS5 Mock Integration Tests

> 13 nodes · cohesion 0.24

## Key Concepts

- **socks5_integration.rs** (17 connections) — `crates/proxlyn-core/tests/socks5_integration.rs`
- **spawn_mock_socks5()** (8 connections) — `crates/proxlyn-core/tests/socks5_integration.rs`
- **asyncreadext** (2 connections)
- **asyncwriteext** (2 connections)
- **SocketAddr** (2 connections)
- **test_anonymous_connect_domain_success()** (2 connections) — `crates/proxlyn-core/tests/socks5_integration.rs`
- **test_anonymous_connect_ipv4_success()** (2 connections) — `crates/proxlyn-core/tests/socks5_integration.rs`
- **test_auth_rejection()** (2 connections) — `crates/proxlyn-core/tests/socks5_integration.rs`
- **test_auth_success()** (2 connections) — `crates/proxlyn-core/tests/socks5_integration.rs`
- **test_connection_refused_reply()** (2 connections) — `crates/proxlyn-core/tests/socks5_integration.rs`
- **test_host_unreachable_reply()** (2 connections) — `crates/proxlyn-core/tests/socks5_integration.rs`
- **tcpstream** (2 connections)
- **tcplistener** (1 connections)

## Relationships

- [SOCKS5 Wire Constants](SOCKS5_Wire_Constants.md) (2 shared connections)
- [ProxyConfig & ProxySecret](ProxyConfig_&_ProxySecret.md) (2 shared connections)
- [TargetAddr Parsing](TargetAddr_Parsing.md) (1 shared connections)
- [Address & Error Tests](Address_&_Error_Tests.md) (1 shared connections)
- [ProxyClient Trait](ProxyClient_Trait.md) (1 shared connections)
- [CLI Commands & Secret Input](CLI_Commands_&_Secret_Input.md) (1 shared connections)

## Source Files

- `crates/proxlyn-core/tests/socks5_integration.rs`

## Audit Trail

- EXTRACTED: 27 (100%)
- INFERRED: 0 (0%)
- AMBIGUOUS: 0 (0%)

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*