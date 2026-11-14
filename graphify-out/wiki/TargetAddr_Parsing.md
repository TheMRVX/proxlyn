# TargetAddr Parsing

> 13 nodes · cohesion 0.23

## Key Concepts

- **TargetAddr** (22 connections) — `crates/proxlyn-core/src/address.rs`
- **.from_host_and_port()** (5 connections) — `crates/proxlyn-core/src/address.rs`
- **Ip** (4 connections) — `crates/proxlyn-core/src/address.rs`
- **SocketAddr** (3 connections)
- **.from()** (3 connections) — `crates/proxlyn-core/src/address.rs`
- **.from_str()** (3 connections) — `crates/proxlyn-core/src/address.rs`
- **.anonymous()** (3 connections) — `crates/proxlyn-core/src/protocol.rs`
- **Domain** (2 connections) — `crates/proxlyn-core/src/address.rs`
- **.fmt()** (2 connections) — `crates/proxlyn-core/src/address.rs`
- **test_proxy_config_anonymous()** (2 connections) — `crates/proxlyn-core/src/protocol.rs`
- **Formatter** (1 connections)
- **.host_str()** (1 connections) — `crates/proxlyn-core/src/address.rs`
- **.port()** (1 connections) — `crates/proxlyn-core/src/address.rs`

## Relationships

- [ProxyConfig & ProxySecret](ProxyConfig_&_ProxySecret.md) (6 shared connections)
- [Address & Error Tests](Address_&_Error_Tests.md) (4 shared connections)
- [SOCKS5 Wire Constants](SOCKS5_Wire_Constants.md) (2 shared connections)
- [CLI Commands & Secret Input](CLI_Commands_&_Secret_Input.md) (1 shared connections)
- [Rule Engine & Routing Policy](Rule_Engine_&_Routing_Policy.md) (1 shared connections)
- [SOCKS5 Mock Integration Tests](SOCKS5_Mock_Integration_Tests.md) (1 shared connections)
- [ProxyClient Trait](ProxyClient_Trait.md) (1 shared connections)

## Source Files

- `crates/proxlyn-core/src/address.rs`
- `crates/proxlyn-core/src/protocol.rs`

## Audit Trail

- EXTRACTED: 34 (100%)
- INFERRED: 0 (0%)
- AMBIGUOUS: 0 (0%)

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*