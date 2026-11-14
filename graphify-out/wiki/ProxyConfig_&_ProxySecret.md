# ProxyConfig & ProxySecret

> 23 nodes · cohesion 0.12

## Key Concepts

- **ProxySecret** (19 connections) — `crates/proxlyn-core/src/protocol.rs`
- **protocol.rs** (14 connections) — `crates/proxlyn-core/src/protocol.rs`
- **ProxyAuth** (7 connections) — `crates/proxlyn-core/src/protocol.rs`
- **.with_auth()** (5 connections) — `crates/proxlyn-core/src/protocol.rs`
- **.from()** (4 connections) — `crates/proxlyn-core/src/protocol.rs`
- **Zeroizing** (4 connections)
- **Architecture Overview** (4 connections) — `docs/architecture/overview.md`
- **.from_zeroizing()** (3 connections) — `crates/proxlyn-core/src/protocol.rs`
- **.new()** (3 connections) — `crates/proxlyn-core/src/protocol.rs`
- **test_proxy_secret_debug_redacted()** (3 connections) — `crates/proxlyn-core/src/protocol.rs`
- **fmt** (3 connections)
- **.fmt()** (2 connections) — `crates/proxlyn-core/src/protocol.rs`
- **test_proxy_config_with_auth()** (2 connections) — `crates/proxlyn-core/src/protocol.rs`
- **ADR-0002 WFP Interception & Loop Prevention** (2 connections) — `docs/architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md`
- **ADR-0003 Credential Protection & WinCred** (2 connections) — `docs/architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md`
- **None** (1 connections) — `crates/proxlyn-core/src/protocol.rs`
- **UsernamePassword** (1 connections) — `crates/proxlyn-core/src/protocol.rs`
- **.expose_secret()** (1 connections) — `crates/proxlyn-core/src/protocol.rs`
- **.is_empty()** (1 connections) — `crates/proxlyn-core/src/protocol.rs`
- **.len()** (1 connections) — `crates/proxlyn-core/src/protocol.rs`
- **Formatter** (1 connections)
- **test_proxy_secret_conversions_and_len()** (1 connections) — `crates/proxlyn-core/src/protocol.rs`
- **ADR-0001 Native Rust & Win32** (1 connections) — `docs/architecture/adr/ADR-0001-native-architecture-selection.md`

## Relationships

- [ProxyConfig & ProxySecret](ProxyConfig_&_ProxySecret.md) (5 shared connections)
- [CLI Commands & Secret Input](CLI_Commands_&_Secret_Input.md) (4 shared connections)
- [Address & Error Tests](Address_&_Error_Tests.md) (3 shared connections)
- [TargetAddr Parsing](TargetAddr_Parsing.md) (3 shared connections)
- [ProxyClient Trait](ProxyClient_Trait.md) (2 shared connections)
- [Rule Engine & Routing Policy](Rule_Engine_&_Routing_Policy.md) (2 shared connections)
- [SOCKS5 Wire Constants](SOCKS5_Wire_Constants.md) (2 shared connections)
- [Destination & Hostname Identity](Destination_&_Hostname_Identity.md) (2 shared connections)

## Source Files

- `crates/proxlyn-core/src/protocol.rs`
- `docs/architecture/adr/ADR-0001-native-architecture-selection.md`
- `docs/architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md`
- `docs/architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md`
- `docs/architecture/overview.md`

## Audit Trail

- EXTRACTED: 54 (100%)
- INFERRED: 0 (0%)
- AMBIGUOUS: 0 (0%)

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*