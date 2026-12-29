# Proxlyn Atomic MVP Task Plan (Milestones 3–6)

This document defines the complete, dependency-ordered catalog of atomic tasks required to carry **Proxlyn** from its current baseline (Milestones 1–2 and Issue #16 completed) to **MVP v1.0** (transparent per-application TCP proxy routing on Windows 10/11).

All tasks **must** be executed using isolated worktrees (`.worktrees/<issue-id>-<slug>`), strict file ownership, Conventional Commits, synchronized documentation, and green GitHub Actions `CI` and `Security` checks prior to squash merge.

---

## 1. Baseline State (Completed Before This Plan)

- **Milestone 1 (Completed):** Workspace layout (`proxlyn-core`, `proxlyn-cli`), `TargetAddr`, `ProxyError`, `ProxyConfig`, `ProxySecret` (zero-on-drop + redacted `Debug`), RFC 1928/1929 `Socks5Client`, interactive/stdin CLI auth, and deterministic mock SOCKS5 integration tests.
- **Milestone 2 (Completed):** Deterministic sequential `RuleEngine`, `DestinationIdentity` (`IntentionalIp` vs `MissingHostname`), `HostnameObservation` trust boundaries, `ApplicationIdentity`, `ProxyRegistry`, atomic config validation, and `decide_proxy_failure`.
- **Subsequent Completed Tasks:** Milestone 3 (`TASK-M3-01`..`03`), Milestone 4 (`TASK-M4-01` [`#38`](https://github.com/TheMRVX/proxlyn/issues/38), `TASK-M4-02` [`#78`](https://github.com/TheMRVX/proxlyn/issues/78), `TASK-M4-03` [`#80`](https://github.com/TheMRVX/proxlyn/issues/80)), `TASK-M5-01` ([`#39`](https://github.com/TheMRVX/proxlyn/issues/39)), `TASK-M6-01` ([`#33`](https://github.com/TheMRVX/proxlyn/issues/33)), `TASK-M6-02` ([`#82`](https://github.com/TheMRVX/proxlyn/issues/82)), and `TASK-M6-03` ([`#84`](https://github.com/TheMRVX/proxlyn/issues/84)) have since been completed (see Section 3).

---

## 2. Execution Waves & Dependency DAG

Tasks within the same wave that have **disjoint file ownership** may run concurrently in isolated `.worktrees/<id>-<slug>` directories.

```mermaid
flowchart TD
    subgraph W1["Wave 1: Protocol Completion (Milestone 3)"]
        M3_01["TASK-M3-01: HTTP CONNECT Client"]
        M3_02["TASK-M3-02: HTTP CONNECT Integration Tests"]
        M3_03["TASK-M3-03: CLI Multi-Protocol Support"]
    end

    subgraph W2["Wave 2: User-Mode Router & Win32 Bindings (Milestone 4)"]
        M4_01["TASK-M4-01: proxlyn-windows Win32/WFP Winsock Crate"]
        M4_02["TASK-M4-02: Local Loopback Router & Bidirectional Relay"]
        M4_03["TASK-M4-03: DNS Observation & Synthetic IP Mapper"]
    end

    subgraph W3["Wave 3: Kernel Callout Driver (Milestone 5)"]
        M5_01["TASK-M5-01: ProxlynDrv.sys KMDF + INF Scaffold"]
        M5_02["TASK-M5-02: ALE_CONNECT_REDIRECT_V4/V6 & Loop Prevention"]
        M5_03["TASK-M5-03: Emergency Watchdog & Driver Verification"]
    end

    subgraph W4["Wave 4: Persistent Service & Config (Milestone 6)"]
        M6_01["TASK-M6-01 (#33): WinCred & DPAPI Secret Store"]
        M6_02["TASK-M6-02: TOML Profile Loader & Validation"]
        M6_03["TASK-M6-03: Windows Service Runner & Named Pipe IPC"]
    end

    subgraph W5["Wave 5: Management CLI & v1.0.0 Release"]
        M6_04["TASK-M6-04: Management CLI & MVP v1.0.0 Release"]
    end

    M3_01 --> M3_02 --> M3_03
    M3_01 --> M4_02
    M4_01 --> M4_02
    M4_02 --> M4_03
    M4_01 --> M5_02
    M5_01 --> M5_02 --> M5_03
    M4_02 --> M6_03
    M6_01 --> M6_02 --> M6_03
    M3_03 --> M6_04
    M5_03 --> M6_04
    M6_03 --> M6_04
```

> **Cross-Wave Parallelism Note:** `TASK-M4-01` (Win32 Winsock IOCTL wrappers) and `TASK-M5-01` (KMDF driver scaffold) touch completely disjoint directories and can execute in parallel with Wave 1 (`TASK-M3-01`..`03`). `TASK-M6-01` (Issue `#33`) can also run in parallel if scoped to a separate `crates/proxlyn-secrets/` crate, or sequentially after `TASK-M4-01` if placed inside `crates/proxlyn-windows/`.

---

## 3. Atomic Task Catalog

### Wave 1 — Milestone 3: HTTP CONNECT Client (`RFC 9110` / `RFC 9112`)

#### `TASK-M3-01` (**Issue [`#37`](https://github.com/TheMRVX/proxlyn/issues/37)**): Implement HTTP CONNECT Protocol Client (`HttpConnectClient`)
- **Status:** `DONE` (Implemented in Issue [`#37`](https://github.com/TheMRVX/proxlyn/issues/37))
- **Issue Template:** `feat(http): implement RFC 9110 HTTP CONNECT protocol client`
- **Labels:** `type:feature`, `area:proxy`, `priority:p0`
- **Depends On:** None (ready immediately)
- **Parallelizable With:** `TASK-M4-01`, `TASK-M5-01`, `TASK-M6-01`
- **Exclusive File Ownership:**
  - Create `crates/proxlyn-core/src/http_connect.rs`
  - Modify `crates/proxlyn-core/src/lib.rs`, `crates/proxlyn-core/src/protocol.rs` (only if adding `ProxyProtocol` enum if needed), `crates/proxlyn-core/Cargo.toml` (only if lightweight base64 helper is added or implemented cleanly without bloat)
- **Must Not Touch:** `crates/proxlyn-core/src/rule.rs`, `crates/proxlyn-core/src/socks5.rs`, `crates/proxlyn-cli/`
- **Technical Specification:**
  - Implement `HttpConnectClient` implementing `ProxyClient` under `#![deny(unsafe_code)]` and `#![deny(missing_docs)]`.
  - Send `CONNECT <host>:<port> HTTP/1.1\r\nHost: <host>:<port>\r\n` (formatting IPv6 hosts with brackets `[::1]:443`).
  - When `ProxyAuth::UsernamePassword` is configured, encode `Proxy-Authorization: Basic <base64(user:pass)>` inside a `zeroize::Zeroizing` buffer so credentials are zeroed on drop and never logged.
  - Parse HTTP status line and response headers up to `\r\n\r\n` with bounded header size (e.g., max 8 KiB to prevent unbounded memory growth) and map `200` to `Ok(())`, `407` to `ProxyError::AuthenticationFailed`, `403`/`502`/`503` to `ProxyError::ConnectionRefused`, and malformed headers to `ProxyError::ProtocolError`.
- **Verification:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test -p proxlyn-core --locked`.

#### `TASK-M3-02`: Add Deterministic Mock HTTP CONNECT Integration Tests
- **Status:** `DONE` (Delivered alongside Issue [`#37`](https://github.com/TheMRVX/proxlyn/issues/37) in `crates/proxlyn-core/tests/http_connect_integration.rs`)
- **Issue Template:** `test(http): add deterministic mock HTTP CONNECT integration tests`
- **Labels:** `type:test`, `area:proxy`, `priority:p1`
- **Depends On:** `TASK-M3-01`
- **Parallelizable With:** `TASK-M4-01`, `TASK-M5-01`, `TASK-M6-01`
- **Exclusive File Ownership:**
  - Create `crates/proxlyn-core/tests/http_connect_integration.rs`
- **Must Not Touch:** Production source modules, `crates/proxlyn-core/tests/socks5_integration.rs`
- **Technical Specification:**
  - Mirror the loopback mock server pattern of `crates/proxlyn-core/tests/socks5_integration.rs` (`TcpListener::bind("127.0.0.1:0")`).
  - Cover: anonymous `CONNECT` IPv4/IPv6/domain `200 Connection Established`, Basic auth success, `407 Proxy Authentication Required`, `403 Forbidden`, `502 Bad Gateway`, truncated/oversized header rejection, and trailing body/pipelined bytes preservation after `\r\n\r\n`.
- **Verification:** `cargo test --workspace --locked`.

#### `TASK-M3-03` (**Issue [`#76`](https://github.com/TheMRVX/proxlyn/issues/76)**): Support `--protocol socks5|http` in `proxlyn-cli test-proxy`
- **Status:** `DONE` (Implemented in Issue [`#76`](https://github.com/TheMRVX/proxlyn/issues/76))
- **Issue Template:** `feat(cli): add HTTP CONNECT protocol support to test-proxy command`
- **Labels:** `type:feature`, `area:core`, `priority:p1`
- **Depends On:** `TASK-M3-01`, `TASK-M3-02`
- **Parallelizable With:** `TASK-M4-01`, `TASK-M5-01`, `TASK-M6-01`
- **Exclusive File Ownership:**
  - Modify `crates/proxlyn-cli/src/main.rs`
- **Must Not Touch:** `crates/proxlyn-core/`
- **Technical Specification:**
  - Add `--protocol` CLI flag (`socks5` default, `http` for HTTP CONNECT) using `clap::ValueEnum`.
  - Reuse existing `resolve_proxy_password` (`--password-stdin`, interactive no-echo prompt, `PROXLYN_PROXY_PASSWORD`) identically for both protocols.
  - Add CLI parsing unit tests for `--protocol http` and invalid protocol rejections.
- **Verification:** `cargo test -p proxlyn-cli --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings`.

---

### Wave 2 — Milestone 4: User-Mode Local Router & Windows Socket Interception

#### `TASK-M4-01` (**Issue [`#38`](https://github.com/TheMRVX/proxlyn/issues/38)**): Create `proxlyn-windows` Crate for WFP Winsock IOCTLs & Redirect Context ABI
- **Status:** `DONE` (Implemented in Issue [`#38`](https://github.com/TheMRVX/proxlyn/issues/38))
- **Issue Template:** `feat(windows): implement Winsock WFP redirect context and loop-prevention IOCTLs`
- **Labels:** `type:feature`, `area:windows`, `priority:p0`
- **Depends On:** None (can start in parallel with Wave 1)
- **Parallelizable With:** `TASK-M3-01`..`03`, `TASK-M5-01`, `TASK-M6-01`
- **Exclusive File Ownership:**
  - Modify `Cargo.toml` (add `crates/proxlyn-windows` to workspace members)
  - Create `crates/proxlyn-windows/Cargo.toml`, `crates/proxlyn-windows/src/lib.rs`, `crates/proxlyn-windows/src/redirect_context.rs`, `crates/proxlyn-windows/src/winsock.rs`
- **Must Not Touch:** `crates/proxlyn-core/src/*` (`proxlyn-core` stays `#![deny(unsafe_code)]` and OS-agnostic)
- **Technical Specification:**
  - Define `#[repr(C)]` ABI-stable `ProxlynRedirectContext` matching `ADR-0002` (`ProcessId`, `DestinationPort`, `AddressFamily`, IPv4/IPv6 layout) with safe Rust conversion to `DestinationIdentity` + `ApplicationIdentity` (process image path query via `QueryFullProcessImageNameW` with graceful fallback when process exits).
  - Wrap `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT`, `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`, and `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` using `windows-sys` (`WSAIoctl` on raw socket handle) behind safe abstractions that preserve ownership and drop safety.
  - Isolate all `unsafe` blocks inside `crates/proxlyn-windows` with explicit `// SAFETY:` invariants and unit tests for struct layout/size/alignment and `ProxlynRedirectContext` serialization/deserialization.
- **Verification:** `cargo test -p proxlyn-windows --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`.

#### `TASK-M4-02` (**Issue [`#78`](https://github.com/TheMRVX/proxlyn/issues/78)**): Implement Local Loopback Router & Bidirectional Async TCP Relay
- **Status:** `DONE` (Implemented in `crates/proxlyn-router/`, Issue [`#78`](https://github.com/TheMRVX/proxlyn/issues/78))
- **Issue Template:** `feat(proxy): implement local loopback routing server and bidirectional TCP relay`
- **Labels:** `type:feature`, `area:core`, `priority:p0`
- **Depends On:** `TASK-M3-01`, `TASK-M4-01`
- **Parallelizable With:** `TASK-M5-01`, `TASK-M6-01`
- **Exclusive File Ownership:**
  - Modify `Cargo.toml` (add `crates/proxlyn-router` or module in workspace)
  - Create `crates/proxlyn-router/Cargo.toml`, `crates/proxlyn-router/src/lib.rs`, `crates/proxlyn-router/src/relay.rs`, `crates/proxlyn-router/tests/router_integration.rs`
- **Must Not Touch:** `crates/proxlyn-cli/`, `driver/`
- **Technical Specification:**
  - Implement an async `tokio::net::TcpListener` binding `127.0.0.1:<port>` (and `[::1]:<port>`).
  - Accept redirected sockets, recover original destination & opaque redirect records via `proxlyn-windows` (or trait abstraction `RedirectContextSource` so cross-platform/in-memory mock tests run deterministically without a kernel driver).
  - Evaluate `RuleEngine::evaluate` -> handle `RuleAction::Block` (immediate drop/RST), `Direct` (outbound TCP connect tagged with redirect records to prevent WFP loop), `Proxy(id)` (connect to upstream via `Socks5Client` or `HttpConnectClient`, applying redirect records on the outbound proxy socket), and `ProxyFailurePolicy` via `RuleEngine::decide_proxy_failure`.
  - Forward bidirectional traffic via `tokio::io::copy_bidirectional` with clean half-close and bounded idle timeouts.
- **Verification:** In-process mock tests verifying `Direct`, `Block`, `Proxy(SOCKS5)`, `Proxy(HTTP CONNECT)`, and `FailClosed` fallback without needing the kernel driver loaded.

#### `TASK-M4-03` (**Issue [`#80`](https://github.com/TheMRVX/proxlyn/issues/80)**): Implement DNS Observation & Synthetic IP Correlation (`198.18.0.0/15`)
- **Status:** `DONE` (Implemented in `crates/proxlyn-router/src/dns_correlator.rs`, Issue [`#80`](https://github.com/TheMRVX/proxlyn/issues/80))
- **Issue Template:** `feat(dns): implement DNS proxy synthetic IP mapping and hostname correlation`
- **Labels:** `type:feature`, `area:core`, `priority:p1`
- **Depends On:** `TASK-M4-02`
- **Parallelizable With:** `TASK-M5-01`, `TASK-M5-02`, `TASK-M6-01`
- **Exclusive File Ownership:**
  - Create `crates/proxlyn-router/src/dns_correlator.rs`, `crates/proxlyn-router/tests/dns_integration.rs`
  - Modify `crates/proxlyn-router/src/lib.rs`
- **Must Not Touch:** `crates/proxlyn-core/src/identity.rs` (reuse existing `HostnameObservation::new_dns_correlated` with `HostnameProvenance::DnsProxySynthetic`)
- **Technical Specification:**
  - Implement deterministic synthetic carrier IP allocator (`198.18.0.0/15`, RFC 2544 benchmarking range) mapping `domain -> synthetic IP` with bounded LRU/TTL eviction, and producing `HostnameObservation::new_dns_correlated(..., HostnameProvenance::DnsProxySynthetic)` when `proxlyn-router` receives a redirected connection targeting a synthetic IP.
  - Ensure `ViaProxy` domain routing passes `TargetAddr::Domain` to upstream SOCKS5/HTTP proxies instead of leaking local DNS queries.
- **Verification:** Deterministic unit and loopback integration tests verifying synthetic IP round-trip, TTL expiry, and `DestinationIdentity` correlation.

---

### Wave 3 — Milestone 5: Kernel WFP Callout Driver (`ProxlynDrv.sys`)

> [!CAUTION]
> Per `AGENTS.md` Section 5 and `ADR-0002`, **never** install unsigned kernel drivers or run `bcdedit /set testsigning on` automatically in CI or without explicit owner authorization. Driver CI validates compilation/static checks or runs behind explicit manual/WDK gates.

#### `TASK-M5-01` (**Issue [`#39`](https://github.com/TheMRVX/proxlyn/issues/39)**): Scaffold KMDF WFP Callout Driver (`ProxlynDrv.sys`) & INF Package
- **Status:** `DONE` (Tracked in GitHub Issue [`#39`](https://github.com/TheMRVX/proxlyn/issues/39))
- **Issue Template:** `feat(driver): scaffold KMDF WFP callout driver and INF registration`
- **Labels:** `type:feature`, `area:driver`, `priority:p0`
- **Depends On:** None (can start in parallel with Waves 1–2)
- **Parallelizable With:** `TASK-M3-01`..`03`, `TASK-M4-01`..`03`, `TASK-M6-01`
- **Exclusive File Ownership:**
  - Create `driver/ProxlynDrv/ProxlynDrv.vcxproj`, `driver/ProxlynDrv/ProxlynDrv.inf`, `driver/ProxlynDrv/driver.c`, `driver/ProxlynDrv/driver.h`, `driver/ProxlynDrv/shared_abi.h`, `driver/README.md`
- **Must Not Touch:** `crates/`, `.github/workflows/ci.yml` (unless adding a non-failing conditional/documentation note)
- **Technical Specification:**
  - Follow `ADR-0002` and Microsoft WDK WFP callout specifications: KMDF driver (`WdfDriverCreate`, `WdfControlDeviceInitAllocate`), class `WFPCALLOUTS`, `Dependencies = BFE`, `SERVICE_DEMAND_START`, control device symlink `\\.\ProxlynDrv`.
  - Define `PROXLYN_REDIRECT_CONTEXT` in `driver/ProxlynDrv/shared_abi.h` matching `crates/proxlyn-windows/src/redirect_context.rs` byte-for-byte.
- **Verification:** Local WDK MSBuild compilation check (when WDK is installed) + static header/ABI layout alignment check against `proxlyn-windows`.

#### `TASK-M5-02` (**Issue [`#86`](https://github.com/TheMRVX/proxlyn/issues/86)**): Implement `ALE_CONNECT_REDIRECT_V4/V6` Callout & Loop Prevention
- **Status:** `DONE` (Implemented in Issue [`#86`](https://github.com/TheMRVX/proxlyn/issues/86); WDK `/W4 /WX` build pending WDK-equipped environment)
- **Issue Template:** `feat(driver): implement ALE_CONNECT_REDIRECT callouts and loop prevention`
- **Labels:** `type:feature`, `area:driver`, `priority:p0`
- **Depends On:** `TASK-M5-01`, `TASK-M4-01` (ABI alignment)
- **Parallelizable With:** `TASK-M4-03`, `TASK-M6-01`
- **Exclusive File Ownership:**
  - Create `driver/ProxlynDrv/callout.c`, `driver/ProxlynDrv/callout.h`
  - Modify `driver/ProxlynDrv/driver.c`, `driver/ProxlynDrv/ProxlynDrv.vcxproj`
- **Must Not Touch:** `crates/`
- **Technical Specification:**
  - Register callouts on `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4` and `_V6` via `FwpsCalloutRegister1` and `FwpsRedirectHandleCreate0` (destroyed on unload via `FwpsRedirectHandleDestroy0`).
  - In `classifyFn`:
    1. Check `FwpsQueryConnectionRedirectState0` for `FWPS_CONNECTION_REDIRECTED_BY_SELF` -> permit immediately (`FWP_ACTION_PERMIT`).
    2. Check `FWPS_METADATA_FIELD_PROCESS_ID` against configured `localRedirectTargetPID` -> permit immediately.
    3. Acquire writable data via `FwpsAcquireWritableLayerDataPointer0`, rewrite `remoteAddressAndPort` to `127.0.0.1:local_proxy_port` or `[::1]:local_proxy_port`, set `localRedirectTargetPID`, set `localRedirectHandle`, allocate non-paged `PROXLYN_REDIRECT_CONTEXT` (`ExAllocatePool2` / `ExAllocatePoolWithTag`) into `localRedirectContext` (transferring ownership to WFP on success per `ADR-0002`), call `FwpsApplyModifiedLayerData0` (returns `void`), and set `classifyOut->actionType = FWP_ACTION_PERMIT`.
    4. Never double-free `localRedirectContext` after `FwpsApplyModifiedLayerData0` succeeds; free only on error paths before apply.
- **Verification:** WDK build + Static Driver Verifier / Code Analysis (`/analyze`) + ABI size/offset verification test.

#### `TASK-M5-03` (**Issue [`#87`](https://github.com/TheMRVX/proxlyn/issues/87)**): Implement Emergency Watchdog Fail-Safe & Isolated Driver Test Guide
- **Status:** `DONE` (Implemented in Issue [`#87`](https://github.com/TheMRVX/proxlyn/issues/87); WDK `/W4 /WX` `/analyze` build and VM checklist pending WDK-equipped environment)
- **Issue Template:** `feat(driver): implement fail-safe watchdog bypass and VM test-signing runbook`
- **Labels:** `type:feature`, `area:driver`, `priority:p1`
- **Depends On:** `TASK-M5-02`
- **Parallelizable With:** `TASK-M6-01`, `TASK-M6-02`
- **Exclusive File Ownership:**
  - Create `driver/ProxlynDrv/watchdog.c`, `driver/ProxlynDrv/watchdog.h`, `docs/engineering/DRIVER_TESTING_RUNBOOK.md`
  - Modify `driver/ProxlynDrv/callout.c`, `driver/ProxlynDrv/driver.c`
- **Must Not Touch:** `crates/`, `.github/workflows/ci.yml`
- **Technical Specification:**
  - Implement pending redirection counter and heartbeat IOCTL from `proxlyn-service` via `\\.\ProxlynDrv`. If pending requests exceed threshold or service handle closes unexpectedly, enter fail-safe bypass mode (`FWP_ACTION_PERMIT` without modifying `remoteAddressAndPort`) so host networking never deadlocks.
  - Document isolated VM test-signing (`bcdedit /set testsigning on`) and Driver Verifier validation steps in `docs/engineering/DRIVER_TESTING_RUNBOOK.md`.
- **Verification:** WDK build `/analyze` clean + manual VM test execution checklist recorded by operator.

---

### Wave 4 — Milestone 6: System Service, Persistent Config & Secret Store

#### `TASK-M6-01` (**Existing Issue [`#33`](https://github.com/TheMRVX/proxlyn/issues/33)**): Implement Windows Credential Manager & DPAPI Secret Store
- **Status:** `DONE` (Implemented in `crates/proxlyn-secrets/`, Issue [`#33`](https://github.com/TheMRVX/proxlyn/issues/33))
- **Labels:** `type:security`, `area:windows`, `priority:p1`
- **Depends On:** None (can start anytime)
- **Parallelizable With:** Waves 1–3
- **Exclusive File Ownership:**
  - Create `crates/proxlyn-windows/src/credentials.rs` (or `crates/proxlyn-secrets/` if split cleanly prior to `TASK-M4-01`)
  - Modify `crates/proxlyn-windows/src/lib.rs`, `crates/proxlyn-windows/Cargo.toml`
- **Must Not Touch:** `crates/proxlyn-core/src/rule.rs`, `driver/`
- **Technical Specification:**
  - Implement `ADR-0003` Section 3:
    - Interactive user profile store via `CredWriteW`, `CredReadW`, `CredDeleteW` (`CRED_TYPE_GENERIC`, target `Proxlyn/proxy/<proxy-id>`, `CRED_PERSIST_LOCAL_MACHINE`).
    - Service-context store via DPAPI `CryptProtectData` / `CryptUnprotectData` (`CRYPTPROTECT_LOCAL_MACHINE`) with strict Windows DACLs (`SYSTEM`, `NT SERVICE\ProxlynService`, `Administrators`).
    - Return secrets strictly as `proxlyn_core::ProxySecret` (zero-on-drop, redacted `Debug`), zeroing raw Win32 buffers before `CredFree` / `LocalFree`.
- **Verification:** Unit & Windows integration tests verifying store/read/delete round-trip using a test-scoped target prefix and cleaning up test credentials on drop.

#### `TASK-M6-02` (**Issue [`#82`](https://github.com/TheMRVX/proxlyn/issues/82)**): Implement TOML Profile Configuration Loader & Atomic Policy Reload
- **Status:** `DONE` (Implemented in `crates/proxlyn-core/src/config.rs`, Issue [`#82`](https://github.com/TheMRVX/proxlyn/issues/82))
- **Issue Template:** `feat(core): implement declarative TOML profile loader and credential reference resolution`
- **Labels:** `type:feature`, `area:core`, `priority:p0`
- **Depends On:** `TASK-M6-01` (for `credential_ref` trait/integration)
- **Parallelizable With:** `TASK-M5-02`, `TASK-M5-03`
- **Exclusive File Ownership:**
  - Create `crates/proxlyn-core/src/config.rs`, `crates/proxlyn-core/tests/config_integration.rs`
  - Modify `crates/proxlyn-core/src/lib.rs`, `crates/proxlyn-core/Cargo.toml` (`serde`, `toml`)
- **Must Not Touch:** `driver/`, `crates/proxlyn-cli/`
- **Technical Specification:**
  - Define TOML schema for proxies (storing `credential_ref` only, rejecting plaintext password fields in files per `ADR-0003`), ordered rules, `RoutingPolicy`, `UnknownDestinationPolicy`, and `ProxyFailurePolicy`.
  - Compile parsed config through `RuleEngine::validate_configuration` and `set_rules` / `set_policy` for atomic zero-downtime policy reload.
- **Verification:** Unit + integration tests covering valid profiles, invalid CIDR/port/dangling-proxy rejections, and rejection of plaintext password keys in config files.

#### `TASK-M6-03` (**Issue [`#84`](https://github.com/TheMRVX/proxlyn/issues/84)**): Implement Headless Windows Service Runner (`proxlyn-service`) & Named Pipe IPC
- **Status:** `DONE` (Implemented in `crates/proxlyn-service/`, Issue [`#84`](https://github.com/TheMRVX/proxlyn/issues/84))
- **Issue Template:** `feat(service): implement Windows Service runner, BFE filter manager, and Named Pipe IPC`
- **Labels:** `type:feature`, `area:windows`, `priority:p0`
- **Depends On:** `TASK-M4-02`, `TASK-M6-01`, `TASK-M6-02`
- **Parallelizable With:** `TASK-M5-03`
- **Exclusive File Ownership:**
  - Modify `Cargo.toml` (add `crates/proxlyn-service`)
  - Create `crates/proxlyn-service/Cargo.toml`, `crates/proxlyn-service/src/main.rs`, `crates/proxlyn-service/src/service.rs`, `crates/proxlyn-service/src/ipc.rs`, `crates/proxlyn-service/src/bfe.rs`
- **Must Not Touch:** `crates/proxlyn-core/`, `driver/`
- **Technical Specification:**
  - Implement Windows Service Control Manager integration (`StartServiceCtrlDispatcherW`, `RegisterServiceCtrlHandlerExW`, `SetServiceStatus`) plus `--console` foreground mode for local debugging.
  - Open BFE session (`FwpmEngineOpen0`), install `FWP_ACTION_CALLOUT_TERMINATING` filters referencing `ProxlynDrv.sys` callout GUIDs (`FWPM_LAYER_ALE_CONNECT_REDIRECT_V4/V6`), open `\\.\ProxlynDrv` handle for watchdog heartbeats, and expose `\\.\pipe\proxlyn` Named Pipe IPC with strict DACLs (Administrators / LocalSystem) for live status, rule reload, and connection telemetry.
- **Verification:** Foreground `--console` smoke tests with mocked BFE/driver traits + Named Pipe IPC unit/integration tests.

---

### Wave 5 — Milestone 6 Finale: Management CLI & MVP v1.0.0 Release

#### `TASK-M6-04` (**Issue [`#88`](https://github.com/TheMRVX/proxlyn/issues/88)**): Add Service/Profile/Credential Management CLI & Prepare MVP `v1.0.0` Release
- **Status:** `DONE` (CLI management commands implemented in Issue [`#88`](https://github.com/TheMRVX/proxlyn/issues/88); WDK CI + flow-closure tracking + `RedirectFlags` `u64` ABI sync in [`#92`](https://github.com/TheMRVX/proxlyn/issues/92); `v1.0.0` metadata prepared in [`#94`](https://github.com/TheMRVX/proxlyn/issues/94) — annotated tag & publish await owner approval and isolated VM driver runbook execution)
- **Issue Template:** `feat(cli): add service, profile, and credential management commands for MVP v1.0.0`
- **Labels:** `type:feature`, `area:core`, `priority:p0`
- **Depends On:** `TASK-M3-03`, `TASK-M5-03`, `TASK-M6-03`
- **Parallelizable With:** None (final integration & release gate)
- **Exclusive File Ownership:**
  - Modify `crates/proxlyn-cli/src/main.rs`, `Cargo.toml`, `CHANGELOG.md`, `README.md`, `docs/engineering/RELEASE_PROCESS.md`
- **Must Not Touch:** `driver/ProxlynDrv/` kernel source
- **Technical Specification:**
  - Extend `proxlyn-cli` with subcommands:
    - `proxlyn profile validate <path>`
    - `proxlyn cred set|delete|status <proxy-id>` (prompting via no-echo terminal or `--password-stdin`, delegating to `proxlyn-windows` credential store)
    - `proxlyn service status|reload` (over Named Pipe IPC `\\.\pipe\proxlyn`)
  - Follow `docs/engineering/RELEASE_PROCESS.md`: verify all Milestone 3–6 issues closed, finalize `CHANGELOG.md` `[1.0.0]`, bump workspace version, verify `CI` and `Security` checks, and tag `v1.0.0` upon owner approval.
- **Verification:** Full workspace `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, release binary build (`cargo build --release --workspace --locked`), and end-to-end VM verification checklist.

---

## 4. Definition of Done (Every Task PR)

A task in this plan is **not complete** until all of the following gates pass:
1. Scoped GitHub Issue exists and PR description includes `Closes #<id>`.
2. Developed in an isolated `.worktrees/<id>-<slug>` worktree branched from `origin/main`.
3. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked` pass locally and in GitHub Actions.
4. `CHANGELOG.md`, affected ADRs, and this document's task status are updated.
5. `CI` and `Security` checks (Gitleaks, `cargo-audit`, `cargo-deny`) pass prior to squash merge.
