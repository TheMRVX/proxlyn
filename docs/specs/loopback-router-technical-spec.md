---
title: "Local Loopback Router — Technical Specification"
status: implemented
owner: "TheMRVX"
last_updated: 2026-12-28
related_specs:
  - docs/specs/loopback-router-product-spec.md
  - docs/architecture/adr/ADR-0004-loopback-router-runtime-and-socket-tagging.md
---

# Local Loopback Router — Technical Specification

## 1. Overview and Context

This document specifies the architecture, public Rust interfaces, security invariants, resource budgets, and verification matrix for `crates/proxlyn-router` (`TASK-M4-02`, [Issue #78](https://github.com/TheMRVX/proxlyn/issues/78)). It implements the requirements in the approved [Local Loopback Router — Product Specification](loopback-router-product-spec.md) and aligns with:

- [Proxlyn Architecture Overview](../architecture/overview.md)
- [ADR-0002: Dual-Component WFP Interception, Original Destination Recovery, and Loop Prevention](../architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md)
- [ADR-0003: Command-Line and Configuration Credential Protection](../architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md)
- [ADR-0004: Loopback Router Runtime, Pre-Connect Socket Tagging, and Single-Source Proxy Registry](../architecture/adr/ADR-0004-loopback-router-runtime-and-socket-tagging.md)

## 2. Goals, Constraints, and Non-Goals

- **Technical Goals:**
  - Conform to RFC 1928/1929 (SOCKS5), RFC 9110 §9.3.6 / RFC 9112 (HTTP CONNECT), and Microsoft Winsock WFP redirection IOCTL ordering (`SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` executed before `connect()`).
  - Enforce `#![deny(unsafe_code)]` and `#![deny(missing_docs)]` in both `crates/proxlyn-core` and `crates/proxlyn-router`.
  - Add zero new external crates to `Cargo.lock`; reuse workspace-resolved `tokio`, `thiserror`, `tracing`, `proxlyn-core`, and `proxlyn-windows`.
  - Keep compilation lightweight under `CARGO_BUILD_JOBS=2` and all Tier 1 / Tier 2 tests 100% deterministic without a kernel driver loaded.
- **Technical Non-Goals:**
  - No modifications to `driver/ProxlynDrv/shared_abi.h` or `ProxlynRedirectContextRaw` (40-byte ABI).
  - No synthetic DNS cache (`TASK-M4-03`), TOML loader (`TASK-M6-02`), or Windows Service / BFE / Named Pipe host (`TASK-M6-03`).
  - No `crates/proxlyn-cli` changes.

## 3. Architecture and C4 Diagrams

```mermaid
C4Component
    title Proxlyn Loopback Router Component View (TASK-M4-02)

    Person_Ext(app, "Local Windows App", "Redirected outbound TCP client")
    System_Ext(wfp, "WFP / ProxlynDrv", "ALE_CONNECT_REDIRECT_V4/V6 (or mock in CI)")

    Container_Boundary(router_box, "crates/proxlyn-router (#![deny(unsafe_code)])") {
        Component(listener, "LoopbackRouter", "Tokio TcpListener", "Dual-bind 127.0.0.1 / optional [::1], Semaphore bound, watch shutdown")
        Component(runtime, "RedirectRuntime", "Trait + WfpRedirectRuntime", "Extracts context/records; tags TcpSocket pre-connect")
        Component(resolver, "DestinationResolver", "Trait + IdentityDestinationResolver", "Maps redirect context to DestinationIdentity (seam for TASK-M4-03)")
        Component(relay, "BidirectionalRelay", "Async relay loop", "2x 16 KiB buffers, activity idle timeout, half-close")
    }

    Container_Boundary(core_box, "crates/proxlyn-core (#![deny(unsafe_code)])") {
        Component(engine, "RuleEngine", "std::sync::RwLock", "Ordered rule evaluation, ProxyRegistry with protocol, decide_proxy_failure")
        Component(clients, "Socks5Client / HttpConnectClient", "ProxyClient", "RFC 1928/1929 and RFC 9110/9112 handshakes")
    }

    Container_Boundary(win_box, "crates/proxlyn-windows") {
        Component(wfp_ext, "WfpSocketExt", "Win32 WSAIoctl", "SIO_QUERY/SET_WFP_CONNECTION_REDIRECT_* wrappers")
    }

    System_Ext(direct, "Destination Host", "Direct TCP target")
    System_Ext(proxy, "Upstream Proxy", "SOCKS5 or HTTP CONNECT server")

    Rel(app, wfp, "TCP connect")
    Rel(wfp, listener, "Redirected loopback socket")
    Rel(listener, runtime, "extract_redirect(inbound)")
    Rel(runtime, wfp_ext, "Query context & records")
    Rel(listener, resolver, "resolve(context)")
    Rel(listener, engine, "Short read-lock evaluate / get_proxy / decide_proxy_failure")
    Rel(listener, runtime, "connect_outbound(addr, records)")
    Rel(runtime, wfp_ext, "Set records pre-connect")
    Rel(listener, clients, "handshake(outbound, target)")
    Rel(listener, relay, "relay_bidirectional(inbound, outbound)")
    Rel(relay, direct, "Direct flow")
    Rel(relay, proxy, "Proxied flow")
```

### Crate and Module Ownership

| Path | Status | Responsibility |
| --- | --- | --- |
| `Cargo.toml` | Existing | Add `crates/proxlyn-router` to `[workspace].members`. |
| `crates/proxlyn-core/src/protocol.rs` | Existing | Add `pub protocol: ProxyProtocol` to `ProxyConfig` (default `Socks5`) and protocol-aware constructors. |
| `crates/proxlyn-core/src/rule.rs` | Existing | Add `RuleEngine::proxy_registry(&self) -> &ProxyRegistry` and `RuleEngine::get_proxy(&self, id: u32) -> Option<&ProxyConfig>`. |
| `crates/proxlyn-router/Cargo.toml` | New | Workspace-inherited metadata; deps: `proxlyn-core`, `proxlyn-windows`, `tokio` (`net`, `io-util`, `sync`, `rt`, `macros`, `time`), `thiserror`, `tracing`. |
| `crates/proxlyn-router/src/lib.rs` | New | Crate root enforcing `#![deny(unsafe_code)]` and `#![deny(missing_docs)]`; public re-exports. |
| `crates/proxlyn-router/src/runtime.rs` | New | `RedirectMetadata`, `RedirectRuntime`, `WfpRedirectRuntime` (`#[cfg(windows)]`), `DestinationResolver`, `IdentityDestinationResolver`. |
| `crates/proxlyn-router/src/relay.rs` | New | `RelayStats` and `relay_bidirectional` with two fixed 16 KiB buffers, activity-resetting idle timeout, and clean half-close shutdown. |
| `crates/proxlyn-router/src/router.rs` | New | `RouterConfig`, `RouterError`, `LoopbackRouter`, `RouterHandle`, dual-bind accept loop, `Semaphore` bound, `watch` shutdown, short-locked `RwLock<RuleEngine>`, and single-hop `decide_proxy_failure`. |
| `crates/proxlyn-router/tests/router_integration.rs` | New | Tier 2 deterministic loopback mock integration tests covering `AC-001`–`AC-015`. |

## 4. Interfaces, Wire Protocols, and ABI Contracts

### 4.1 `proxlyn-core` Backward-Compatible Extensions

In `crates/proxlyn-core/src/protocol.rs`:

```rust
pub struct ProxyConfig {
    /// Upstream proxy protocol (defaults to `ProxyProtocol::Socks5`).
    pub protocol: ProxyProtocol,
    /// Proxy server host address and port.
    pub server_addr: TargetAddr,
    /// Authentication credentials.
    pub auth: ProxyAuth,
}

impl ProxyConfig {
    pub fn anonymous(server_addr: TargetAddr) -> Self; // protocol: Socks5
    pub fn with_auth(server_addr: TargetAddr, username: impl Into<String>, password: impl Into<ProxySecret>) -> Self; // protocol: Socks5
    pub fn with_protocol(mut self, protocol: ProxyProtocol) -> Self;
    pub fn anonymous_with_protocol(protocol: ProxyProtocol, server_addr: TargetAddr) -> Self;
    pub fn with_auth_and_protocol(
        protocol: ProxyProtocol,
        server_addr: TargetAddr,
        username: impl Into<String>,
        password: impl Into<ProxySecret>,
    ) -> Self;
}
```

In `crates/proxlyn-core/src/rule.rs`:

```rust
impl RuleEngine {
    pub fn proxy_registry(&self) -> &ProxyRegistry;
    pub fn get_proxy(&self, id: u32) -> Option<&ProxyConfig>;
}
```

### 4.2 `proxlyn-router` Runtime and Resolver Traits

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedirectMetadata {
    pub context: ProxlynRedirectContext,
    pub redirect_records: Vec<u8>,
}

pub trait RedirectRuntime: Send + Sync + 'static {
    fn extract_redirect(&self, inbound: &TcpStream) -> io::Result<RedirectMetadata>;

    fn connect_outbound(
        &self,
        addr: SocketAddr,
        redirect_records: &[u8],
    ) -> impl Future<Output = io::Result<TcpStream>> + Send;
}

pub trait DestinationResolver: Send + Sync + 'static {
    fn resolve(&self, context: &ProxlynRedirectContext) -> DestinationIdentity;
}
```

Default implementations:
- `WfpRedirectRuntime` (`#[cfg(windows)]`):
  1. `extract_redirect`: queries `WfpSocketExt::query_redirect_context` and `WfpSocketExt::query_redirect_records` on the accepted `TcpStream`.
  2. `connect_outbound`: constructs `tokio::net::TcpSocket::new_v4()` or `new_v6()` matching `addr`, calls `WfpSocketExt::set_redirect_records(&socket, redirect_records)` **before** calling `socket.connect(addr).await`.
- `IdentityDestinationResolver`: delegates directly to `ProxlynRedirectContext::destination_identity()`. `TASK-M4-03` will plug in a synthetic-IP DNS correlator implementing `DestinationResolver` without modifying `LoopbackRouter`.

### 4.3 `LoopbackRouter`, `RouterConfig`, `RouterError`, and `RelayStats`

```rust
pub struct RouterConfig {
    pub bind_v4: SocketAddr,             // default: 127.0.0.1:0
    pub bind_v6: Option<SocketAddr>,     // default: None (opt-in e.g. Some([::1]:0))
    pub max_connections: usize,          // default: 1024
    pub connect_timeout: Duration,       // default: 10s
    pub handshake_timeout: Duration,     // default: 10s
    pub idle_timeout: Option<Duration>,  // default: Some(300s)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelayStats {
    pub client_to_upstream_bytes: u64,
    pub upstream_to_client_bytes: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum RouterError {
    #[error("Failed to bind loopback listener on {addr}: {source}")]
    BindFailed { addr: SocketAddr, #[source] source: io::Error },
    #[error("Redirect metadata missing or invalid: {0}")]
    RedirectMetadataFailed(io::Error),
    #[error("Destination blocked by rule '{rule}'")]
    Blocked { rule: String },
    #[error("Referenced proxy ID {0} is not registered")]
    UnknownProxy(u32),
    #[error("Failed to resolve upstream proxy address '{addr}': {reason}")]
    ProxyAddressResolution { addr: String, reason: String },
    #[error("Outbound connection failed: {0}")]
    OutboundConnect(io::Error),
    #[error("Upstream proxy handshake failed: {0}")]
    ProxyHandshake(#[from] ProxyError),
    #[error("Proxy failure policy rejected connection: {0}")]
    ProxyFailurePolicy(#[from] ProxyFailureError),
    #[error("Connection timed out during {stage}")]
    Timeout { stage: &'static str },
    #[error("Relay I/O error: {0}")]
    RelayIo(io::Error),
    #[error("Rule engine validation failed: {0}")]
    InvalidConfiguration(#[from] RuleValidationError),
    #[error("Rule engine lock poisoned")]
    LockPoisoned,
}
```

Key `LoopbackRouter` API:
- `bind(config, engine, runtime, resolver) -> Result<Self, RouterError>`
- `local_addr_v4(&self) -> SocketAddr`
- `local_addr_v6(&self) -> Option<SocketAddr>`
- `rule_engine_handle(&self) -> Arc<RwLock<RuleEngine>>`
- `update_rules(&self, rules: Vec<Rule>) -> Result<(), RouterError>` (atomic via `RuleEngine::set_rules`)
- `update_policy(&self, policy: RoutingPolicy) -> Result<(), RouterError>` (atomic via `RuleEngine::set_policy`)
- `serve(self, shutdown_rx: watch::Receiver<bool>) -> Result<(), RouterError>`
- `spawn(self) -> RouterHandle` (exposes `shutdown(&self)` and `join(self)`)

### 4.4 Outbound Target Selection and Pre-Connect Sequence

1. Accept inbound socket after acquiring an owned permit from `Arc<Semaphore>`.
2. Call `runtime.extract_redirect(&inbound)`. On error, drop socket immediately (fail closed).
3. Build `ApplicationIdentity` via `context.application_identity()` and `DestinationIdentity` via `resolver.resolve(&context)`.
4. Acquire short read lock on `std::sync::RwLock<RuleEngine>`, run `engine.evaluate(&conn_ctx)`, clone the matched `RuleAction` and (if `RuleAction::Proxy(id)`) the `ProxyConfig`, and **drop the read lock before any `.await`**.
5. Dispatch:
   - `RuleAction::Block`: drop socket immediately.
   - `RuleAction::Direct`: `runtime.connect_outbound(context.destination, &redirect_records)` bounded by `connect_timeout`.
   - `RuleAction::Proxy(id)`:
     - Resolve proxy `server_addr` (direct `SocketAddr` for `TargetAddr::Ip`, or `tokio::net::lookup_host` bounded by `connect_timeout` for `TargetAddr::Domain`).
     - Select tunnel target: `TargetAddr::Domain(host, port)` when `destination.trusted_hostname()` is `Some(host)`, otherwise `TargetAddr::Ip(context.destination)`.
     - Connect outbound socket with `runtime.connect_outbound(proxy_sockaddr, &redirect_records)` bounded by `connect_timeout`.
     - Run `Socks5Client::handshake` or `HttpConnectClient::handshake` per `proxy_cfg.protocol` bounded by `handshake_timeout`.
     - On connect, DNS, or handshake failure: acquire short read lock, call `engine.decide_proxy_failure(id, |_| true)` (single-hop retry for `FallbackProxy(id2)`, returning `ProxyFailureError` if `id2` fails or cycles), drop lock before any `.await`.
6. Relay bytes via `relay_bidirectional(inbound, outbound, config.idle_timeout)`.

### 4.5 ABI Compatibility

`driver/ProxlynDrv/shared_abi.h` and `ProxlynRedirectContextRaw` (40 bytes, 8-byte aligned) remain strictly untouched.

## 5. Resource and Performance Budgets

- **Relay memory budget:** Each active relay allocates two fixed `16 KiB` buffers (`32 KiB` total) plus ~`4 KiB` task metadata/state (`~36 KiB/connection`). At default `max_connections = 1024`, peak relay buffer memory is bounded to `~36 MiB`.
- **Lock hold budget:** `std::sync::RwLock<RuleEngine>` read locks cover purely in-memory rule evaluation and config cloning (`< 10 µs` typical); locks are never held across `.await`.
- **Timeout bounds:** `connect_timeout` (10s), `handshake_timeout` (10s), and activity-resetting `idle_timeout` (300s) cap stalled task and socket lifetimes.

## 6. Security and Threat Boundaries

- **Fail-closed loopback protection:** Any connection arriving on `127.0.0.1:<port>` or `[::1]:<port>` without valid WFP redirect context is dropped immediately; `proxlyn-router` never behaves as an open local proxy.
- **Credential protection (`ADR-0003`):** `ProxySecret` remains redacted in `Debug`, omitted from `Display`, zeroed on drop, and never logged by `tracing` events or formatted into `RouterError`.
- **No silent Direct leaks:** `RuleEngine::decide_proxy_failure` defaults to `FailClosed`. `BypassDirect` is executed solely when explicitly configured in `RoutingPolicy`.
- **Loop prevention:** `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` is invoked on the unbound `TcpSocket` **prior to `connect()`** for `Direct`, `Proxy`, and `FallbackProxy` sockets alike.
- **Memory safety boundary:** `crates/proxlyn-router` enforces `#![deny(unsafe_code)]`; Win32 `WSAIoctl` FFI stays strictly isolated inside `crates/proxlyn-windows`.

## 7. Alternatives Considered

1. **`ProxyConfig::protocol` + `RuleEngine::proxy_registry()` vs. parallel map in `proxlyn-router`:** Keeping a separate `HashMap<u32, (ProxyProtocol, ProxyConfig)>` in `proxlyn-router` would risk drift from `RuleEngine::proxy_registry` during live reloads. Storing `protocol` on `ProxyConfig` keeps one source of truth (recorded in [ADR-0004](../architecture/adr/ADR-0004-loopback-router-runtime-and-socket-tagging.md)).
2. **Pre-connect `TcpSocket` + `RedirectRuntime` vs. post-connect tagging or `RedirectContextSource`:** Calling `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` after `TcpStream::connect` is too late for WFP `ALE_CONNECT_REDIRECT`. Reusing `RedirectContextSource` directly conflates inbound metadata extraction with outbound socket creation and tagging.
3. **Custom activity-resetting relay loop vs. `tokio::time::timeout(copy_bidirectional)`:** Wrapping `tokio::io::copy_bidirectional` in one outer timeout would abort healthy, active long-lived TCP tunnels once total wall-clock elapsed time hits `idle_timeout`. Resetting a single timer whenever bytes transfer enforces a true idle timeout.
4. **Short-locked `std::sync::RwLock<RuleEngine>` vs. `tokio::sync::RwLock` or `arc-swap`:** Because the lock is never held across `.await`, `std::sync::RwLock` has lower overhead than `tokio::sync::RwLock` and requires no new dependency (`arc-swap`) in `Cargo.lock`.

## 8. Rollout, Compatibility, and Rollback

- Additive pre-1.0 workspace crate (`crates/proxlyn-router`).
- `ProxyConfig::anonymous` and `ProxyConfig::with_auth` keep identical signatures and default `protocol` to `ProxyProtocol::Socks5`, preserving full compatibility with existing callers (`proxlyn-cli`, integration tests).
- Rollback requires only reverting the squash merge commit; no persistent state, registry keys, or driver binaries are modified.

## 9. Acceptance Criteria (`AC-ID` Table)

Per `.agents/rules/critical-modules.md` and [TESTING.md](../engineering/TESTING.md), every `P0` row maps to a named automated test (Tier 1 unit test or Tier 2 deterministic loopback mock test).

| AC-ID | Priority | Type | Condition (Given / When) | Expected Result (Observable) | Verification (Named Test) |
| --- | --- | --- | --- | --- | --- |
| AC-001 | P0 | Happy | Redirected flow matches `RuleAction::Direct` | Connects to original destination, applies `redirect_records` **before** `connect()`, relays bytes both ways | `cargo test -p proxlyn-router --test router_integration test_direct_route_tags_records_before_connect_and_relays` |
| AC-002 | P0 | Happy | Redirected flow matches `RuleAction::Proxy(id)` with `ProxyProtocol::Socks5` | Connects to SOCKS5 proxy, tags outbound socket pre-connect, completes RFC 1928 handshake (plus auth when configured), relays bytes | `cargo test -p proxlyn-router --test router_integration test_proxy_route_socks5_success_and_tagging` |
| AC-003 | P0 | Happy | Redirected flow matches `RuleAction::Proxy(id)` with `ProxyProtocol::HttpConnect` | Connects to HTTP proxy, tags outbound socket pre-connect, completes RFC 9110 `CONNECT` handshake (plus Basic auth when configured), relays bytes | `cargo test -p proxlyn-router --test router_integration test_proxy_route_http_connect_success_and_tagging` |
| AC-004 | P0 | Happy | `DestinationResolver` returns a trusted hostname (`HostnameConfidence::Correlated` or `ClientDeclared`) | Router passes `TargetAddr::Domain` (not raw IP) to upstream SOCKS5 / HTTP CONNECT handshake | `cargo test -p proxlyn-router --test router_integration test_trusted_hostname_sent_as_domain_target` |
| AC-005 | P0 | Happy | Redirected flow matches `RuleAction::Block` | Inbound socket closed immediately; zero outbound `connect()` calls recorded | `cargo test -p proxlyn-router --test router_integration test_block_rule_drops_without_outbound_connect` |
| AC-006 | P0 | Happy | Primary proxy fails under `ProxyFailurePolicy::FallbackProxy(id2)` | Single-hop retry connects to `id2` with `redirect_records` applied pre-connect and relays bytes | `cargo test -p proxlyn-router --test router_integration test_proxy_failure_fallback_proxy_succeeds` |
| AC-007 | P1 | Happy | `update_rules` called with a new valid ruleset while router is serving | Subsequent accepted connections evaluate the new ruleset without restarting listener | `cargo test -p proxlyn-router --test router_integration test_atomic_rule_reload_affects_new_connections` |
| AC-008 | P1 | Happy | `ProxyConfig::anonymous` / `with_auth` / `with_protocol` and `RuleEngine::get_proxy` / `proxy_registry` called | Existing constructors default to `ProxyProtocol::Socks5`; explicit `HttpConnect` preserved; registry getters return expected config | `cargo test -p proxlyn-core test_proxy_config_protocol_and_engine_getters` |
| AC-009 | P0 | Boundary/Error | Inbound connection has no valid WFP redirect context (`extract_redirect` returns error) | Router closes inbound socket immediately with zero outbound connects | `cargo test -p proxlyn-router --test router_integration test_missing_redirect_context_fails_closed` |
| AC-010 | P0 | Boundary/Error | Outbound connect or upstream handshake stalls beyond configured timeout | Router returns timeout error and closes client socket without leaking task | `cargo test -p proxlyn-router --test router_integration test_handshake_timeout_closes_client` |
| AC-011 | P0 | Boundary/Error | Bidirectional relay stays idle beyond `idle_timeout`, while an active trickle resets it | Idle stream terminates after timeout; active stream transferring bytes inside each interval completes without premature abort | `cargo test -p proxlyn-router test_relay_idle_timeout_resets_on_activity` |
| AC-012 | P0 | Boundary/Error | One peer sends TCP FIN (half-close) while the other peer continues writing | Remaining reverse-direction bytes are delivered intact before full close | `cargo test -p proxlyn-router test_relay_half_close_preserves_reverse_stream` |
| AC-013 | P0 | Negative | Primary proxy fails under default `ProxyFailurePolicy::FailClosed` | Client socket closes; zero `Direct` outbound connects are attempted | `cargo test -p proxlyn-router --test router_integration test_proxy_failure_fail_closed_never_leaks_direct` |
| AC-014 | P0 | Negative | Primary proxy fails under `ProxyFailurePolicy::BypassDirect` (explicit opt-in only) | Router connects directly to original destination with `redirect_records` applied pre-connect | `cargo test -p proxlyn-router --test router_integration test_proxy_failure_explicit_bypass_direct` |
| AC-015 | P1 | Boundary/Error | Active connections hit `max_connections`, or graceful shutdown signal fires | New connection waits/is bounded by semaphore; shutdown stops accept loop cleanly without panic | `cargo test -p proxlyn-router --test router_integration test_concurrency_limit_and_graceful_shutdown` |
