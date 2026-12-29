# Plan: Local Loopback Router (`TASK-M4-02`) — Completed Archive

- **Issue:** [`#78`](https://github.com/TheMRVX/proxlyn/issues/78)
- **Specs / ADRs:** [loopback-router-product-spec.md](../../specs/loopback-router-product-spec.md), [loopback-router-technical-spec.md](../../specs/loopback-router-technical-spec.md), [ADR-0004](../../architecture/adr/ADR-0004-loopback-router-runtime-and-socket-tagging.md)
- **Worktree / Branch:** `.worktrees/78-loopback-router` (`feat/78-loopback-router`)

## Wave 1 (Must Have)

- [x] **T-01: Extend `proxlyn-core` with `ProxyConfig::protocol` and `RuleEngine` registry getters**
  - **Priority:** Must
  - **Files:** `crates/proxlyn-core/src/protocol.rs`, `crates/proxlyn-core/src/rule.rs`
  - **Scope:** Add `pub protocol: ProxyProtocol` (default `Socks5` in existing constructors) plus `with_protocol`, `anonymous_with_protocol`, and `with_auth_and_protocol` on `ProxyConfig`. Add `RuleEngine::proxy_registry(&self) -> &ProxyRegistry` and `RuleEngine::get_proxy(&self, id: u32) -> Option<&ProxyConfig>`. Add unit tests covering `AC-008`.
  - **Verify:** `$env:CARGO_BUILD_JOBS="2"; cargo test -p proxlyn-core --locked; cargo clippy -p proxlyn-core --all-targets --locked -- -D warnings`

- [x] **T-02: Scaffold `crates/proxlyn-router` workspace crate and runtime/resolver traits**
  - **Priority:** Must
  - **Files:** `Cargo.toml`, `crates/proxlyn-router/Cargo.toml`, `crates/proxlyn-router/src/lib.rs`, `crates/proxlyn-router/src/runtime.rs`
  - **Scope:** Register `crates/proxlyn-router` in `[workspace].members`, enforce `#![deny(unsafe_code)]` and `#![deny(missing_docs)]`, implement `RedirectMetadata`, `RedirectRuntime`, `WfpRedirectRuntime` (`#[cfg(windows)]`, pre-connect `TcpSocket` + `WfpSocketExt`), `DestinationResolver`, and `IdentityDestinationResolver`.
  - **Verify:** `$env:CARGO_BUILD_JOBS="2"; cargo check -p proxlyn-router --locked; cargo clippy -p proxlyn-router --all-targets --locked -- -D warnings`

- [x] **T-03: Implement bidirectional TCP relay with activity-resetting idle timeout and half-close**
  - **Priority:** Must
  - **Files:** `crates/proxlyn-router/src/relay.rs`
  - **Scope:** Implement `RelayStats` and `relay_bidirectional` using two fixed 16 KiB buffers, proper `AsyncWriteExt::shutdown()` half-close handling, and a per-activity idle timeout reset on every read/write progress. Add Tier 1 unit tests for `AC-011` and `AC-012`.
  - **Verify:** `$env:CARGO_BUILD_JOBS="2"; cargo test -p proxlyn-router --lib --locked`

- [x] **T-04: Implement `LoopbackRouter` accept loop, dispatch, and failure policies**
  - **Priority:** Must
  - **Files:** `crates/proxlyn-router/src/router.rs`
  - **Scope:** Implement `RouterConfig`, `RouterError`, `LoopbackRouter`, `RouterHandle` with dual-bind (`127.0.0.1` + optional `[::1]`), `Arc<Semaphore>` concurrency bound, `tokio::sync::watch` graceful shutdown, short-locked `Arc<std::sync::RwLock<RuleEngine>>` (dropped before any `.await`), `Block`/`Direct`/`Proxy(SOCKS5|HTTP CONNECT)` dispatch, trusted-hostname `TargetAddr::Domain` selection, and single-hop `RuleEngine::decide_proxy_failure`.
  - **Verify:** `$env:CARGO_BUILD_JOBS="2"; cargo clippy -p proxlyn-router --all-targets --locked -- -D warnings`

- [x] **T-05: Add Tier 2 deterministic loopback integration tests (`AC-001`–`AC-015`)**
  - **Priority:** Must
  - **Files:** `crates/proxlyn-router/tests/router_integration.rs`
  - **Scope:** Implement in-process mock `RedirectRuntime` (recording pre-connect tag order and outbound connect counts), mock SOCKS5/HTTP CONNECT servers, and echo targets covering `AC-001`–`AC-007`, `AC-009`–`AC-010`, and `AC-013`–`AC-015`.
  - **Verify:** `$env:CARGO_BUILD_JOBS="2"; cargo fmt --all -- --check; cargo clippy --workspace --all-targets --locked -- -D warnings; cargo test --workspace --locked; cargo build --workspace --locked`

## Documentation Tasks

- [x] **D-01:** Run `proxlyn-doc-maintainer` to update `docs/architecture/overview.md`, `README.md`, `CHANGELOG.md`, and `docs/engineering/MVP_TASK_PLAN.md` (mark `TASK-M4-02` as `DONE`), update `ADR-0004` status to `accepted` and both specs to `implemented`, and archive this plan to `docs/archive/tracking/2026-12-28-loopback-router.md` prior to merge.
