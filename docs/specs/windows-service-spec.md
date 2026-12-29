---
title: "Windows Service Runner, BFE Manager & Named Pipe IPC — Specification"
status: implemented
owner: "TheMRVX"
last_updated: 2026-12-29
related_specs:
  - docs/specs/loopback-router-technical-spec.md
  - docs/specs/dns-synthetic-ip-spec.md
  - docs/specs/toml-profile-config-spec.md
---

# Windows Service Runner, BFE Manager & Named Pipe IPC — Specification

## 1. Context and Problem Statement

Proxlyn now has its protocol clients (`proxlyn-core`), declarative TOML profile loader with atomic reload (`TASK-M6-02`), loopback router & DNS synthetic IP correlator (`proxlyn-router`), Winsock WFP wrappers (`proxlyn-windows`), and persistent secret stores (`proxlyn-secrets`). What remains in user space is the headless orchestrator daemon (`proxlyn-service.exe`) that ties these components together under the Windows Service Control Manager (SCM), manages dynamic Base Filtering Engine (BFE) filters, communicates with `\\.\ProxlynDrv` for PID/port registration and watchdog heartbeats, and exposes a DACL-protected local control channel (`\\.\pipe\proxlyn`).

This specification defines `TASK-M6-03` from the [MVP Task Plan](../engineering/MVP_TASK_PLAN.md) (tracked in [Issue #84](https://github.com/TheMRVX/proxlyn/issues/84)) and aligns with [ADR-0002](../architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md) and [ADR-0003](../architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md).

## 2. Goals and Non-Goals

- **Goals:**
  - Host `LoopbackRouter`, optional `DnsProxyServer`, `DnsCorrelator`, `BfeController`, `DriverChannel`, and `IpcServer` inside a single orchestrated `ServiceHost`.
  - Support both Windows SCM (`StartServiceCtrlDispatcherW`, `RegisterServiceCtrlHandlerExW`, `SetServiceStatus`) and `--console` foreground execution (with `--mock-wfp` for non-elevated/driverless local runs).
  - Manage WFP redirection filters via a dynamic BFE session (`FWPM_SESSION_FLAG_DYNAMIC`) referencing `ProxlynDrv.sys` callout GUIDs (`FWPM_LAYER_ALE_CONNECT_REDIRECT_V4/V6`, `FWP_ACTION_CALLOUT_TERMINATING`).
  - Match `driver/ProxlynDrv/shared_abi.h` control IOCTLs (`IOCTL_PROXLYN_REGISTER_PROXY_PID`, `IOCTL_PROXLYN_SET_PROXY_PORT`, `IOCTL_PROXLYN_GET_STATISTICS`) and `PROXLYN_DRIVER_STATS` layout exactly.
  - Expose a DACL-hardened Named Pipe IPC server (`\\.\pipe\proxlyn`, default SDDL `D:P(A;;GA;;;SY)(A;;GA;;;BA)`) using bounded 64 KiB length-prefixed TOML frames for `Ping`, `Status`, `Reload`, and `Telemetry`.
  - Roll back cleanly if BFE filter installation fails during startup and remove BFE filters during ordered shutdown.
- **Non-Goals:**
  - Installing or signing `ProxlynDrv.sys` (handled separately in Milestone 5 VM testing).
  - CLI management subcommands (`profile`, `cred`, `service`) — deferred to `TASK-M6-04`.
  - Adding new external crates to `Cargo.lock` or modifying `crates/proxlyn-core/`, `driver/`, or `crates/proxlyn-cli/`.

## 3. Architecture

```mermaid
flowchart TD
    SCM["Windows SCM / --console Ctrl+C"] --> Host["ServiceHost (proxlyn-service)"]
    Host --> Cfg["TOML Profile Loader (proxlyn-core)"]
    Host --> Creds["ServiceCredentialResolver (proxlyn-secrets)"]
    Host --> Dns["DnsProxyServer + DnsCorrelator"]
    Host --> Router["LoopbackRouter (proxlyn-router)"]
    Host --> Bfe["BfeController (FWPM_SESSION_FLAG_DYNAMIC)"]
    Host --> Drv["DriverChannel (\\\\.\\ProxlynDrv IOCTLs)"]
    Host --> Ipc["IpcServer (\\\\.\\pipe\\proxlyn DACL)"]
    Bfe --> WinBfe["Windows BFE (ALE_CONNECT_REDIRECT_V4/V6)"]
    Drv --> Kmdf["ProxlynDrv.sys"]
```

## 4. Key Contracts

- **Service Name:** `ProxlynService`
- **Driver Device Path:** `\\.\ProxlynDrv`
  - `IOCTL_PROXLYN_REGISTER_PROXY_PID` = `0x0012_2004`
  - `IOCTL_PROXLYN_SET_PROXY_PORT` = `0x0012_2008`
  - `IOCTL_PROXLYN_GET_STATISTICS` = `0x0012_200C`
- **Callout GUIDs (matching `driver/ProxlynDrv/driver.h`):**
  - V4: `{B984A96B-FDBD-4FC2-92BB-34F71A1795C1}`
  - V6: `{8B5FAE55-6677-4C40-B631-0CF879FA50E8}`
- **Named Pipe IPC:**
  - Pipe path: `\\.\pipe\proxlyn`
  - Default SDDL: `D:P(A;;GA;;;SY)(A;;GA;;;BA)` (LocalSystem + Built-in Administrators only)
  - Framing: 4-byte little-endian length prefix + UTF-8 TOML payload, bounded to `MAX_IPC_FRAME_BYTES = 65536` bytes.
  - Operations: `ping`, `status`, `reload` (`profile_path` optional), `telemetry`.
- **Fail-Open BFE Session:** `Win32BfeController` opens `FwpmEngineOpen0` with `FWPM_SESSION_FLAG_DYNAMIC`, ensuring Windows BFE automatically removes Proxlyn's filters if the service terminates unexpectedly.

## 5. Security & Safety Boundaries

- **IPC Privilege Boundary:** `SecurityDescriptorGuard` parses SDDL via `ConvertStringSecurityDescriptorToSecurityDescriptorW` (`SDDL_REVISION_1`) and frees the descriptor via `LocalFree` in `Drop`.
- **No Credential Exposure:** `Status` and `Telemetry` payloads never include `ProxySecret` or password fields. `Reload` runs through `proxlyn_core::reload_rule_engine_from_file`, preserving `ADR-0003` plaintext-password rejection.
- **FFI Hygiene:** Every `unsafe` block includes an explicit `// SAFETY:` invariant comment, null/invalid-handle validation, and RAII cleanup guards (`Drop`) for BFE engine handles, driver device handles, and security descriptors.

## 6. Acceptance Criteria (`AC-ID` Table)

| AC-ID | Priority | Type | Condition (Given / When) | Expected Result (Observable) | Verification (Named Test) |
| --- | --- | --- | --- | --- | --- |
| AC-SVC-001 | P0 | Happy | Inspect IOCTL codes and `ProxlynDriverStats` layout | Matches `driver/ProxlynDrv/shared_abi.h` byte-for-byte | `cargo test -p proxlyn-service test_ioctl_codes_and_driver_stats_abi_match_shared_header` |
| AC-SVC-002 | P0 | Happy | Inspect V4/V6 WFP callout GUID constants | Matches `driver/ProxlynDrv/driver.h` GUID definitions | `cargo test -p proxlyn-service test_wfp_callout_guids_match_driver_header` |
| AC-SVC-003 | P0 | Happy | Parse `DEFAULT_PIPE_SDDL` via Win32 `ConvertStringSecurityDescriptorToSecurityDescriptorW` | Succeeds and produces non-null descriptor freed safely on drop | `cargo test -p proxlyn-service test_default_pipe_sddl_parses_via_win32_security_api` |
| AC-SVC-004 | P0 | Happy | Send `IpcRequest::Ping` and `IpcRequest::Status` over Named Pipe | Returns `Pong` and accurate `ServiceStatusPayload` | `cargo test -p proxlyn-service --test service_integration test_service_ipc_ping_status_and_no_secret_leak` |
| AC-SVC-005 | P0 | Happy | Send `IpcRequest::Reload` pointing to valid updated TOML profile | Returns `Reloaded` and `Status` reflects updated rule/proxy counts | `cargo test -p proxlyn-service --test service_integration test_service_ipc_atomic_reload_success_and_error_preservation` |
| AC-SVC-006 | P0 | Negative | Send `IpcRequest::Reload` pointing to invalid profile (plaintext `password`) | Returns `Error` and preserves active profile counts unchanged | `cargo test -p proxlyn-service --test service_integration test_service_ipc_atomic_reload_success_and_error_preservation` |
| AC-SVC-007 | P0 | Happy | Run service with short heartbeat interval and query `IpcRequest::Telemetry` | `heartbeat_count >= 1`, driver registered PID/port, stats returned | `cargo test -p proxlyn-service --test service_integration test_service_ipc_telemetry_and_watchdog_heartbeat` |
| AC-SVC-008 | P0 | Boundary/Error | Send oversized (`> 64 KiB`) or malformed IPC frame | Frame rejected; server stays alive and responds to subsequent `Ping` | `cargo test -p proxlyn-service --test service_integration test_service_ipc_malformed_and_oversized_frame_resilience` |
| AC-SVC-009 | P0 | Happy | Call `shutdown()` and `join()` on running service | Ordered teardown completes cleanly and removes BFE filters | `cargo test -p proxlyn-service --test service_integration test_service_ipc_telemetry_and_watchdog_heartbeat` |
| AC-SVC-010 | P0 | Boundary/Error | `BfeController::install_redirect_filters` fails during startup | `ServiceHost::start` returns `ServiceError::Bfe` and rolls back cleanly | `cargo test -p proxlyn-service --test service_integration test_service_bfe_install_failure_rolls_back_cleanly` |
| AC-SVC-011 | P1 | Happy | Parse CLI args `--console --mock-wfp --profile ...` | Parses into expected `Cli` options without errors | `cargo test -p proxlyn-service test_cli_parse_console_and_mock_wfp` |
| AC-SVC-012 | P0 | Negative | Load authenticated profile with runtime secret token and inspect IPC `Status` | Serialized IPC response contains zero occurrences of secret token | `cargo test -p proxlyn-service --test service_integration test_service_ipc_ping_status_and_no_secret_leak` |
