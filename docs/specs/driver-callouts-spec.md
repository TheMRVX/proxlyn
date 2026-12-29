---
title: "WFP ALE Connect Redirect Callouts & Loop Prevention"
status: implemented
owner: "TheMRVX"
last_updated: 2026-12-29
related_specs:
  - "../architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md"
  - "../../driver/README.md"
---

# WFP `ALE_CONNECT_REDIRECT` Callouts Specification (`TASK-M5-02` / `#86`)

## 1. Scope

This specification defines the kernel-mode Windows Filtering Platform (WFP) callout module (`driver/ProxlynDrv/callout.h`, `driver/ProxlynDrv/callout.c`) extracted from `driver/ProxlynDrv/driver.c` for transparent outbound **TCP** redirection at `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4` and `FWPM_LAYER_ALE_CONNECT_REDIRECT_V6`.

UDP, QUIC/HTTP3, and watchdog fail-safe heartbeats (`TASK-M5-03`) are out of scope for this document.

## 2. Public-Specification & ADR Alignment

- Microsoft WDK WFP documentation for `fwpsk.h` / `fwpmk.h` (`FwpsRedirectHandleCreate0`, `FwpsCalloutRegister1`, `FwpsQueryConnectionRedirectState0`, `FwpsAcquireClassifyHandle0`, `FwpsAcquireWritableLayerDataPointer0`, `FwpsApplyModifiedLayerData0`).
- Microsoft WDK memory pool guidance (`ExAllocatePool2` with `POOL_FLAG_NON_PAGED`, fallback `ExAllocatePoolWithTag(NonPagedPoolNx, ...)`).
- [ADR-0002](../architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md): dual-component WFP interception, 40-byte `PROXLYN_REDIRECT_CONTEXT` ABI, unconditional ownership transfer on `FwpsApplyModifiedLayerData0`, and multi-tier loop prevention.

## 3. Classification Flow

```mermaid
flowchart TD
    A["classifyFn (V4 / V6)"] --> B{"classifyOut != NULL and<br/>FWPS_RIGHT_ACTION_WRITE set?"}
    B -- No --> Z["Return unchanged"]
    B -- Yes --> C["Default FWP_ACTION_PERMIT"]
    C --> D{"devContext != NULL and<br/>layerData != NULL?"}
    D -- No --> Z2["Return PERMIT"]
    D -- Yes --> E["Snapshot ProxyServicePid, LocalProxyPort,<br/>RedirectHandle under ConfigLock"]
    E --> F{"proxyPid == 0 or localPort == 0<br/>or redirectHandle == NULL?"}
    F -- Yes --> G["Increment TotalBypasses<br/>Return PERMIT (fail-open)"]
    F -- No --> H{"inMetaValues->redirectRecords present<br/>and REDIRECTED_BY_SELF?"}
    H -- Yes --> G
    H -- No --> I{"originatingPid <= 4 or<br/>originatingPid == proxyPid?"}
    I -- Yes --> G
    I -- No --> J{"Target is loopback<br/>(127.0.0.0/8, ::1, or<br/>::ffff:127.0.0.0/104)?"}
    J -- Yes --> G
    J -- No --> K{"classifyContext != NULL and<br/>filter != NULL?"}
    K -- No --> Z2
    K -- Yes --> L["Allocate 40-byte PROXLYN_REDIRECT_CONTEXT<br/>from NonPagedPoolNx"]
    L --> M["Acquire classify handle + writable<br/>FWPS_CONNECT_REQUEST0 (free context on error)"]
    M --> N["Populate ABI context, zero & rewrite target<br/>to 127.0.0.1:port or [::1]:port"]
    N --> O["FwpsApplyModifiedLayerData0<br/>(ownership transfers to WFP)"]
    O --> P["Release classify handle, set PERMIT,<br/>clear write right if flagged, increment stats"]
```

## 4. Acceptance Criteria (`AC-DRV-001`–`AC-DRV-008`)

| AC-ID | Priority | Category | Requirement | Verification |
| :--- | :--- | :--- | :--- | :--- |
| `AC-DRV-001` | P0 | Happy Path | `ProxlynRegisterCallouts` creates one redirect handle via `FwpsRedirectHandleCreate0` and registers both IPv4 and IPv6 `ALE_CONNECT_REDIRECT` callouts via `FwpsCalloutRegister1` (`flowDeleteFn = NULL` since `FwpsFlowAssociateContext0` is unsupported at these layers). `ProxlynUnregisterCallouts` checks each `FwpsCalloutUnregisterById0` `NTSTATUS`, zeros IDs only on success, destroys `RedirectHandle` only when both IDs are `0`, and `ProxlynEvtDriverUnload` clears `g_DeviceContext` only after unregister succeeds. | Static code review & WDK `/W4 /WX` build (pending WDK environment) |
| `AC-DRV-002` | P0 | Happy Path | IPv4 and IPv6 `classifyFn` rewrite outbound TCP `remoteAddressAndPort` to `127.0.0.1:LocalProxyPortV4` or `[::1]:LocalProxyPortV6`, set `localRedirectTargetPID` and `localRedirectHandle`, and attach an exact 40-byte `PROXLYN_REDIRECT_CONTEXT` matching `shared_abi.h` (`DestinationPort` in host byte order, IPv4 bytes `[0..3]` zero-padded to 16, IPv6 bytes `[0..15]`). | `cargo test -p proxlyn-windows --locked` (Rust/C ABI layout parity) + static review |
| `AC-DRV-003` | P0 | Boundary/Error | `classifyFn` guards `classifyOut == NULL`, exits without modifying when `FWPS_RIGHT_ACTION_WRITE` is cleared, and guards `classifyContext == NULL` / `filter == NULL` before calling `FwpsAcquireClassifyHandle0` or `FwpsAcquireWritableLayerDataPointer0`. | Static code review & WDK `/W4 /WX` build (pending WDK environment) |
| `AC-DRV-004` | P0 | Boundary/Error | `ProxyServicePid`, `LocalProxyPortV4`/`V6`, and `RedirectHandle` are snapshotted under `WdfSpinLockAcquire(ConfigLock)` / `WdfSpinLockRelease(ConfigLock)` and never held across WFP acquire, pool allocation, or apply calls. When `proxyPid == 0`, `localPort == 0`, or `redirectHandle == NULL`, `classifyFn` fails open (`FWP_ACTION_PERMIT`) and increments `TotalBypasses`. | Static code review & IRQL invariant audit |
| `AC-DRV-005` | P0 | Negative | Loop prevention queries `FwpsQueryConnectionRedirectState0` using `inMetaValues->redirectRecords` guarded by `FWPS_IS_METADATA_FIELD_PRESENT(inMetaValues, FWPS_METADATA_FIELD_REDIRECT_RECORD_HANDLE)` (never `flowContext`) and permits immediately on `FWPS_CONNECTION_REDIRECTED_BY_SELF` or `FWPS_CONNECTION_PREVIOUSLY_REDIRECTED_BY_SELF`; fails open if `inMetaValues == NULL` or `FWPS_METADATA_FIELD_PROCESS_ID` is absent; exempts `originatingPid <= 4`, `originatingPid == proxyPid`, IPv4 `127.0.0.0/8`, IPv6 `::1`, and dual-stack v4-mapped loopback (`IN6_IS_ADDR_V4MAPPED` with `u.Byte[12] == 0x7F`). | Static code review & ADR-0002 audit |
| `AC-DRV-006` | P0 | Boundary/Error | `PROXLYN_REDIRECT_CONTEXT` is allocated from `NonPagedPoolNx` (`ExAllocatePool2(POOL_FLAG_NON_PAGED, ...)` strictly when `NTDDI_VERSION >= NTDDI_WIN10_VB`, fallback `ExAllocatePoolWithTag(NonPagedPoolNx, ...)` on older targets so missing exports are never referenced) before acquiring the writable layer pointer so OOM fails open without leaving `FwpsAcquireWritableLayerDataPointer0` unbalanced. Pre-apply errors free via `ExFreePoolWithTag`; ownership transfers unconditionally to WFP on `FwpsApplyModifiedLayerData0` (no double-free after apply). | Static code review & ADR-0002 ownership invariant check |
| `AC-DRV-007` | P1 | Negative | `calloutV4.flowDeleteFn` and `calloutV6.flowDeleteFn` are set to `NULL` and `ActiveRedirects` is not incremented at `ALE_CONNECT_REDIRECT_V4/V6` because `FwpsFlowAssociateContext0` is unsupported at those layers. Active-flow tracking is deferred to `ALE_ENDPOINT_CLOSURE`/watchdog integration in `TASK-M5-03`; `ProxlynAleConnectRedirectFlowDeleteV4/V6` retain underflow-safe `ProxlynDecrementActiveRedirectsSafe` (`InterlockedCompareExchange` loop never dropping below `0`). | Static code review |
| `AC-DRV-008` | P1 | Happy Path | `driver/ProxlynDrv/ProxlynDrv.vcxproj` includes `callout.h` (`<ClInclude>`) and `callout.c` (`<ClCompile>`); GUID storage is emitted once in `callout.c` via `<initguid.h>` to prevent `LNK2005` duplicate-symbol errors. | Project XML inspection & static header review |

## 5. Verification Notes

- **WDK / MSBuild:** Not installed on the local development host; full kernel compilation (`/W4 /WX`), `/analyze`, and Static Driver Verifier must be run in a WDK-equipped Windows environment or VM prior to driver installation testing.
- **User-mode ABI parity:** Verified via `cargo test -p proxlyn-windows --locked`.
