---
title: "Driver Fail-Safe Watchdog Bypass — Specification"
status: implemented
owner: "TheMRVX"
last_updated: 2026-12-29
related_specs:
  - docs/architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md
  - docs/engineering/DRIVER_TESTING_RUNBOOK.md
---

# Driver Fail-Safe Watchdog Bypass — Specification

## 1. Context and Problem Statement

`ProxlynDrv.sys` intercepts outbound TCP connections at `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4` and `_V6` and redirects them to the user-mode `proxlyn-service.exe` listener. If the service exits unexpectedly, stops sending heartbeats, or becomes saturated with pending redirected flows, continuing to redirect traffic would black-hole host networking or exhaust kernel non-paged pool memory.

This specification defines `TASK-M5-03` ([Issue #87](https://github.com/TheMRVX/proxlyn/issues/87)): a self-contained, lock-free kernel watchdog module (`driver/ProxlynDrv/watchdog.h` and `driver/ProxlynDrv/watchdog.c`) that guarantees **fail-open bypass** (`FWP_ACTION_PERMIT` without modifying `remoteAddressAndPort`) whenever user-mode liveness or capacity invariants fail.

## 2. Watchdog State Machine

```mermaid
stateDiagram-v2
    [*] --> BYPASS_NO_SERVICE: ProxlynWatchdogInit()
    BYPASS_NO_SERVICE --> BYPASS_NO_SERVICE: ServiceHandleCount == 0
    BYPASS_NO_SERVICE --> ACTIVE: OnServiceOpen() + OnHeartbeat()
    ACTIVE --> BYPASS_NO_SERVICE: OnServiceClose() [count == 0]
    ACTIVE --> BYPASS_HEARTBEAT_TIMEOUT: elapsed exceeds HeartbeatTimeoutMs
    ACTIVE --> BYPASS_PENDING_OVERLOAD: PendingRedirects reaches MaxPendingRedirects
    BYPASS_HEARTBEAT_TIMEOUT --> ACTIVE: OnHeartbeat() [handle active and below max]
    BYPASS_PENDING_OVERLOAD --> ACTIVE: OnHeartbeat() [handle active and below max]
    BYPASS_HEARTBEAT_TIMEOUT --> BYPASS_NO_SERVICE: OnServiceClose() [count == 0]
    BYPASS_PENDING_OVERLOAD --> BYPASS_NO_SERVICE: OnServiceClose() [count == 0]
```

## 3. Data Model & Concurrency Contract

- **Structure:** `PROXLYN_WATCHDOG_STATE` (must reside in non-paged memory, e.g., `DEVICE_CONTEXT`), with `C_ASSERT` checks enforcing 8-byte alignment for `LastHeartbeatTickMs` and `FailSafeTrips`. Includes monotonic `StateEpoch` (incremented on `0 -> 1` bypass latches and when `ServiceHandleCount` drops to `0`) so stale heartbeats cannot leave bypass cleared after concurrent close or overload races.
- **Defaults:**
  - `PROXLYN_WATCHDOG_DEFAULT_HEARTBEAT_TIMEOUT_MS = 15000U`
  - `PROXLYN_WATCHDOG_DEFAULT_MAX_PENDING_REDIRECTS = 2048L`
- **IRQL Constraint:** All public functions carry `_IRQL_requires_max_(DISPATCH_LEVEL)` and optional pointer SAL annotations (`_Out_opt_` for `ProxlynWatchdogInit`, `_Inout_opt_` for all other public APIs). All public and internal functions are non-paged and safe at `IRQL <= DISPATCH_LEVEL`.
- **Synchronization:** Zero locks. Uses `InterlockedCompareExchange`, `InterlockedCompareExchange64`, `InterlockedExchange`, `InterlockedExchange64`, `InterlockedIncrement`, and `InterlockedIncrement64`.
- **Monotonic Clock:** Unmasked 64-bit millisecond counter derived from `KeQueryTickCount` and `KeQueryTimeIncrement`, splitting whole milliseconds and remainder to avoid intermediate 64-bit multiplication overflow and computing modular unsigned elapsed time safely across both bit-63 crossings, full 64-bit wraparound, and cross-CPU observation skew.

## 4. Acceptance Criteria (`AC-ID` Table)

| AC-ID | Priority | Type | Condition (Given / When) | Expected Result (Observable) | Verification Method |
| --- | --- | --- | --- | --- | --- |
| AC-WDG-001 | P0 | Happy | Call `ProxlynWatchdogInit` with `0` timeout and `0` max pending | Defaults `15000U` ms and `2048L` are applied; `FailSafeBypassActive == 1`; `ProxlynWatchdogShouldBypass` returns `TRUE` | Code review + WDK `/W4 /WX` `/analyze` + VM checklist |
| AC-WDG-002 | P0 | Happy | Call `ProxlynWatchdogOnServiceOpen` then `ProxlynWatchdogOnHeartbeat` | `ServiceHandleCount == 1`, `LastHeartbeatTickMs` updated, `FailSafeBypassActive == 0`, `ProxlynWatchdogShouldBypass` returns `FALSE` | Code review + VM checklist |
| AC-WDG-003 | P0 | Happy | Call `ProxlynWatchdogTryEnterRedirect` when active, then `ProxlynWatchdogOnRedirectComplete` | Slot reserved (`TRUE`, `PendingRedirects == 1`), then released back to `0` | Code review + VM checklist |
| AC-WDG-004 | P0 | Boundary/Error | Call `ProxlynWatchdogOnServiceClose` until `ServiceHandleCount` reaches `0` (and repeat once more) | Count never underflows below `0`; `FailSafeBypassActive` latches `1`; `FailSafeTrips` increments only on `0 -> 1` transition | Code review + VM crash test checklist |
| AC-WDG-005 | P0 | Boundary/Error | Elapsed monotonic time since `LastHeartbeatTickMs` exceeds `HeartbeatTimeoutMs` | `ProxlynWatchdogShouldBypass` latches `FailSafeBypassActive = 1`, increments `FailSafeTrips` once, returns `TRUE` | Code review + VM heartbeat timeout test |
| AC-WDG-006 | P0 | Boundary/Error | `PendingRedirects` reaches or exceeds `MaxPendingRedirects` (`>= MaxPendingRedirects`) | Both `ProxlynWatchdogShouldBypass` and `ProxlynWatchdogTryEnterRedirect` enforce the same `>= MaxPendingRedirects` boundary; `TryEnterRedirect` uses a lock-free CAS loop that refuses the request without overshooting `MaxPendingRedirects` or wrapping `LONG_MAX`, latches `FailSafeBypassActive = 1`, and returns `FALSE` | Code review + VM overload test |
| AC-WDG-007 | P0 | Negative | Pass `NULL` watchdog pointer to any public function | No crash/bugcheck; `ShouldBypass(NULL)` returns `TRUE`; `TryEnterRedirect(NULL)` returns `FALSE` | Static audit + `/analyze` |
| AC-WDG-008 | P1 | Negative | Call `ProxlynWatchdogOnRedirectComplete` when `PendingRedirects == 0` | Counter remains `0` (underflow-safe CAS loop) | Code review + VM Verifier run |

> [!NOTE]
> Automated kernel-mode tests require the Windows Driver Kit (WDK) toolchain and an isolated Windows VM. Current validation covers standalone header/contract review only; host-shim and VM verification remain deferred under `T-05` / `T-06`.

## 5. Integration Scope

Wired into `driver/ProxlynDrv/driver.{h,c}` (`DEVICE_CONTEXT.Watchdog`, `ProxlynWatchdogInit`, `ProxlynEvtDeviceFileCreate`/`ProxlynEvtFileClose`, and heartbeat refresh on valid control IOCTLs), `driver/ProxlynDrv/callout.c` (fail-open `ProxlynWatchdogShouldBypass` guard on `ALE_CONNECT_REDIRECT_V4/V6`), `driver/ProxlynDrv/ProxlynDrv.vcxproj`, `driver/README.md`, `CHANGELOG.md`, and `docs/engineering/MVP_TASK_PLAN.md`. Pairing `ProxlynWatchdogTryEnterRedirect` / `ProxlynWatchdogOnRedirectComplete` with a companion flow-closure layer (e.g., `FWPM_LAYER_ALE_ENDPOINT_CLOSURE_V4/V6`) remains deferred so `PendingRedirects` never leaks monotonically.
