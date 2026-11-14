# Address & Error Tests

> 12 nodes · cohesion 0.20

## Key Concepts

- **ProxyError** (18 connections) — `crates/proxlyn-core/src/error.rs`
- **super** (8 connections)
- **error.rs** (5 connections) — `crates/proxlyn-core/src/error.rs`
- **test_error_display()** (3 connections) — `crates/proxlyn-core/src/error.rs`
- **AuthenticationFailed** (2 connections) — `crates/proxlyn-core/src/error.rs`
- **InvalidAddress** (2 connections) — `crates/proxlyn-core/src/error.rs`
- **ConnectionRefused** (1 connections) — `crates/proxlyn-core/src/error.rs`
- **Io** (1 connections) — `crates/proxlyn-core/src/error.rs`
- **ProtocolError** (1 connections) — `crates/proxlyn-core/src/error.rs`
- **Timeout** (1 connections) — `crates/proxlyn-core/src/error.rs`
- **test_io_error_conversion()** (1 connections) — `crates/proxlyn-core/src/error.rs`
- **io** (1 connections)

## Relationships

- [ProxyConfig & ProxySecret](ProxyConfig_&_ProxySecret.md) (6 shared connections)
- [Address & Error Tests](Address_&_Error_Tests.md) (2 shared connections)
- [Rule Engine & Routing Policy](Rule_Engine_&_Routing_Policy.md) (2 shared connections)
- [SOCKS5 Wire Constants](SOCKS5_Wire_Constants.md) (2 shared connections)
- [TargetAddr Parsing](TargetAddr_Parsing.md) (1 shared connections)
- [ProxyClient Trait](ProxyClient_Trait.md) (1 shared connections)
- [SOCKS5 Mock Integration Tests](SOCKS5_Mock_Integration_Tests.md) (1 shared connections)
- [CLI Commands & Secret Input](CLI_Commands_&_Secret_Input.md) (1 shared connections)
- [Destination & Hostname Identity](Destination_&_Hostname_Identity.md) (1 shared connections)
- [Cluster 3](Cluster_3.md) (1 shared connections)

## Source Files

- `crates/proxlyn-core/src/error.rs`

## Audit Trail

- EXTRACTED: 31 (100%)
- INFERRED: 0 (0%)
- AMBIGUOUS: 0 (0%)

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*