# ProxySecret

> God node · 19 connections · `crates/proxlyn-core/src/protocol.rs`

**Community:** [ProxyConfig & ProxySecret](ProxyConfig_&_ProxySecret.md)

## Connections by Relation

### contains
- protocol.rs `EXTRACTED`

### enforces
- ADR-0003 Credential Protection & WinCred `EXTRACTED`

### implements
- Zeroizing `EXTRACTED`

### imports_from
- socks5.rs `EXTRACTED`
- main.rs `EXTRACTED`
- lib.rs `EXTRACTED`

### method
- .from() `EXTRACTED`
- .new() `EXTRACTED`
- .from_zeroizing() `EXTRACTED`
- .fmt() `EXTRACTED`
- .expose_secret() `EXTRACTED`
- .len() `EXTRACTED`
- .is_empty() `EXTRACTED`

### references
- resolve_proxy_password_with() `EXTRACTED`
- ProxyAuth `EXTRACTED`
- .with_auth() `EXTRACTED`
- .authenticate_user_pass() `EXTRACTED`
- resolve_proxy_password() `EXTRACTED`
- run_test_proxy() `EXTRACTED`

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*