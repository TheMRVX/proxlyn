# Tracking Log: `TASK-M5-02` — WFP `ALE_CONNECT_REDIRECT` Callouts (`#86`)

- **Date:** 2026-12-29
- **Issue:** `#86`
- **Branch:** `feat/86-driver-callouts`
- **Status:** Implemented (local commit; WDK build pending WDK-equipped environment)

## Summary of Changes

- Extracted WFP callout registration/teardown and IPv4/IPv6 `ALE_CONNECT_REDIRECT` classify, notify, and flowDelete handlers from `driver/ProxlynDrv/driver.c` into `driver/ProxlynDrv/callout.h` and `driver/ProxlynDrv/callout.c`.
- Added `ProxlynSetGlobalDeviceContext` so `driver.c` publishes and clears the global context pointer via `InterlockedExchangePointer`.
- Included `<ntddk.h>`, `<wdf.h>`, `<fwpsk.h>`, and `<fwpmk.h>` before `<initguid.h>` in `callout.c` and removed GUID storage from `driver.h` so only `PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V4/V6_GUID` are instantiated in a single translation unit.
- Fixed M5-01 scaffold defects in `callout.c`:
  - Defensive `classifyOut == NULL` and `FWPS_RIGHT_ACTION_WRITE` guards.
  - Scalar config snapshotting (`ProxyServicePid`, `LocalProxyPortV4/V6`, `RedirectHandle`) under `ConfigLock` with fail-open bypass when unregistered.
  - Corrected `FwpsQueryConnectionRedirectState0` to pass `inMetaValues->redirectRecords` (guarded by `FWPS_IS_METADATA_FIELD_PRESENT(inMetaValues, FWPS_METADATA_FIELD_REDIRECT_RECORD_HANDLE)`) instead of `flowContext`.
  - Null guards on `classifyContext` and `filter`, `ProxlynAllocateRedirectContext` placed prior to `FwpsAcquireClassifyHandle0` / `FwpsAcquireWritableLayerDataPointer0` so OOM cleanly fails open without omitting `FwpsApplyModifiedLayerData0`, and `ExFreePoolWithTag` cleanup on pre-apply errors only.
  - Zeroed `SOCKADDR_IN` / `SOCKADDR_IN6` before rewriting loopback targets (preventing stale `sin6_flowinfo` / `sin6_scope_id`) and used canonical `sin6_addr.u.Byte[15]`.
  - `ProxlynAllocateRedirectContext` using `ExAllocatePool2(POOL_FLAG_NON_PAGED, ...)` when available, with `ExAllocatePoolWithTag(NonPagedPoolNx, ...)` fallback.
  - Explicit `ADR-0002` ownership-transfer comment around `FwpsApplyModifiedLayerData0` (no post-apply free).
  - Underflow-safe `ProxlynDecrementActiveRedirectsSafe` helper for `flowDeleteFn`.
- Updated `driver/ProxlynDrv/ProxlynDrv.vcxproj`, `driver/README.md`, `CHANGELOG.md`, `docs/engineering/MVP_TASK_PLAN.md`, and added `docs/specs/driver-callouts-spec.md`.

## Verification

- `cargo test -p proxlyn-windows --locked` (verifies Rust/C 40-byte ABI layout tests remain green).
- Relative markdown link check on created/modified markdown files.
- WDK/MSBuild not installed locally (`WDK_DIR=False`); `/W4 /WX` kernel build and `/analyze` remain pending in a WDK environment.
