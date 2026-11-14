# ProxyConfig & ProxySecret

> 11 nodes · cohesion 0.33

## Key Concepts

- **ProxyConfig** (19 connections) — `crates/proxlyn-core/src/protocol.rs`
- **Socks5Client** (14 connections) — `crates/proxlyn-core/src/socks5.rs`
- **.handshake()** (7 connections) — `crates/proxlyn-core/src/socks5.rs`
- **TcpStream** (5 connections)
- **.authenticate_user_pass()** (5 connections) — `crates/proxlyn-core/src/socks5.rs`
- **.negotiate_auth()** (5 connections) — `crates/proxlyn-core/src/socks5.rs`
- **.evaluate_connect_reply()** (4 connections) — `crates/proxlyn-core/src/socks5.rs`
- **.register()** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **.get()** (2 connections) — `crates/proxlyn-core/src/rule.rs`
- **.config()** (2 connections) — `crates/proxlyn-core/src/socks5.rs`
- **.new()** (2 connections) — `crates/proxlyn-core/src/socks5.rs`

## Relationships

- [Rule Engine & Routing Policy](Rule_Engine_&_Routing_Policy.md) (6 shared connections)
- [ProxyConfig & ProxySecret](ProxyConfig_&_ProxySecret.md) (5 shared connections)
- [SOCKS5 Wire Constants](SOCKS5_Wire_Constants.md) (5 shared connections)
- [Cluster 3](Cluster_3.md) (4 shared connections)
- [Address & Error Tests](Address_&_Error_Tests.md) (4 shared connections)
- [TargetAddr Parsing](TargetAddr_Parsing.md) (3 shared connections)
- [CLI Commands & Secret Input](CLI_Commands_&_Secret_Input.md) (2 shared connections)
- [SOCKS5 Mock Integration Tests](SOCKS5_Mock_Integration_Tests.md) (2 shared connections)
- [ProxyClient Trait](ProxyClient_Trait.md) (1 shared connections)

## Source Files

- `crates/proxlyn-core/src/protocol.rs`
- `crates/proxlyn-core/src/rule.rs`
- `crates/proxlyn-core/src/socks5.rs`

## Audit Trail

- EXTRACTED: 50 (100%)
- INFERRED: 0 (0%)
- AMBIGUOUS: 0 (0%)

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*