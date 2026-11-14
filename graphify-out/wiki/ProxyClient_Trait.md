# ProxyClient Trait

> 4 nodes · cohesion 0.50

## Key Concepts

- **ProxyClient** (7 connections) — `crates/proxlyn-core/src/protocol.rs`
- **.handshake()** (5 connections) — `crates/proxlyn-core/src/protocol.rs`
- **TcpStream** (2 connections)
- **Output** (1 connections)

## Relationships

- [ProxyConfig & ProxySecret](ProxyConfig_&_ProxySecret.md) (3 shared connections)
- [CLI Commands & Secret Input](CLI_Commands_&_Secret_Input.md) (1 shared connections)
- [Rule Engine & Routing Policy](Rule_Engine_&_Routing_Policy.md) (1 shared connections)
- [SOCKS5 Wire Constants](SOCKS5_Wire_Constants.md) (1 shared connections)
- [SOCKS5 Mock Integration Tests](SOCKS5_Mock_Integration_Tests.md) (1 shared connections)
- [Address & Error Tests](Address_&_Error_Tests.md) (1 shared connections)
- [TargetAddr Parsing](TargetAddr_Parsing.md) (1 shared connections)

## Source Files

- `crates/proxlyn-core/src/protocol.rs`

## Audit Trail

- EXTRACTED: 12 (100%)
- INFERRED: 0 (0%)
- AMBIGUOUS: 0 (0%)

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*