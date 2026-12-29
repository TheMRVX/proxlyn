---
status: accepted
date: 2026-12-28
---

# ADR-0004: Loopback Router Runtime, Pre-Connect Socket Tagging, and Single-Source Proxy Registry

## Context and Problem Statement

Implementing `crates/proxlyn-router` (`TASK-M4-02`) requires connecting `proxlyn-core` (`RuleEngine`, `Socks5Client`, `HttpConnectClient`) with `proxlyn-windows` (`WfpSocketExt`, `ProxlynRedirectContext`). Per Microsoft Windows Filtering Platform (WFP) documentation and [ADR-0002](ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md), `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` must be applied to an outbound socket **before** `connect()` triggers `ALE_CONNECT_REDIRECT`. In addition, `proxlyn-core::ProxyConfig` currently omits `ProxyProtocol`, and `RuleEngine::proxy_registry` is private, leaving the router unable to determine which upstream protocol handshake to run for `RuleAction::Proxy(id)`.

## Decision Drivers

- Enforce WFP loop-prevention ordering (`SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` strictly prior to `connect()`).
- Keep `crates/proxlyn-core` and `crates/proxlyn-router` `#![deny(unsafe_code)]`, OS-agnostic, and deterministically testable in CI without a kernel driver.
- Maintain a single source of truth for proxy definitions during atomic rule/policy reloads without introducing new external crates.
- Keep `driver/ProxlynDrv/shared_abi.h` and `ProxlynRedirectContextRaw` unchanged.

## Considered Options

- **Option 1 (Chosen):** Socket-aware `RedirectRuntime` trait backed by pre-connect `tokio::net::TcpSocket` tagging on Windows, plus `ProxyConfig::protocol` (default `Socks5`) and `RuleEngine::proxy_registry()` / `get_proxy()` guarded by a short-locked `std::sync::RwLock<RuleEngine>`.
- **Option 2:** Reuse `proxlyn-windows::RedirectContextSource` directly and store a parallel `HashMap<u32, (ProxyProtocol, ProxyConfig)>` inside `proxlyn-router`.
- **Option 3:** Use `tokio::sync::RwLock<RuleEngine>` or add `arc-swap` to `Cargo.toml` for lock-free rule reloads.

## Decision Outcome

Chosen option: **"Option 1"**, because it enforces correct pre-connect WFP socket tagging at the type boundary, eliminates proxy-registry drift across live reloads, preserves `#![deny(unsafe_code)]` across both `proxlyn-core` and `proxlyn-router`, and adds zero external dependencies to `Cargo.lock`.

### Consequences

- Good, because `WfpRedirectRuntime` constructs `tokio::net::TcpSocket`, tags `redirect_records`, and then connects — preventing recursive redirection loops on `Direct`, `Proxy`, and `FallbackProxy` outbound paths.
- Good, because `MockRedirectRuntime` in Tier 2 tests can assert exact pre-connect tagging order and simulate missing metadata, timeouts, and failures without a kernel driver.
- Good, because `ProxyConfig::anonymous` and `ProxyConfig::with_auth` remain backward-compatible by defaulting `protocol` to `ProxyProtocol::Socks5`.
- Bad, because callers cloning `ProxyConfig` during rule evaluation take a short `std::sync::RwLock` read lock, so `LoopbackRouter` must strictly maintain the invariant that locks are dropped before any `.await`.

### Confirmation

Verified by `proxlyn-core` unit tests (`test_proxy_config_protocol_and_engine_getters`), `#![deny(unsafe_code)]` in `crates/proxlyn-router/src/lib.rs`, and the Tier 2 integration tests defined in [loopback-router-technical-spec.md](../../specs/loopback-router-technical-spec.md#9-acceptance-criteria-ac-id-table) (`AC-001`–`AC-015`).

## Pros and Cons of the Options

### Option 1: `RedirectRuntime` (pre-connect `TcpSocket`) + `ProxyConfig::protocol` + `std::sync::RwLock`

- Good, because pre-connect tagging matches WFP kernel semantics directly.
- Good, because one `ProxyRegistry` serves both validation and runtime protocol dispatch.
- Good, because zero new Cargo dependencies are introduced.
- Bad, because requires a small backward-compatible addition to `proxlyn-core` (`ProxyConfig`, `RuleEngine`).

### Option 2: Reuse `RedirectContextSource` + parallel router proxy map

- Good, because avoids touching `proxlyn-core`.
- Bad, because `RedirectContextSource` does not model creating and tagging a new outbound `TcpSocket` prior to `connect()`.
- Bad, because duplicates proxy state across `RuleEngine` and `proxlyn-router`, creating reload skew bugs.

### Option 3: `tokio::sync::RwLock` or `arc-swap`

- Good, because `arc-swap` offers wait-free reads for high-core-count workloads.
- Bad, because `arc-swap` adds a new external dependency before profiling shows contention on a `< 10 µs` in-memory rule evaluation.
- Bad, because `tokio::sync::RwLock` adds async state-machine overhead with no benefit when locks are never held across `.await`.
