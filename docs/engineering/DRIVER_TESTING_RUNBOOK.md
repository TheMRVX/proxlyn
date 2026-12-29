---
title: "Driver Testing & VM Test-Signing Runbook"
status: approved
owner: "TheMRVX"
last_updated: 2026-12-29
related_specs:
  - docs/specs/driver-watchdog-spec.md
  - docs/architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md
---

# Driver Testing & VM Test-Signing Runbook

Operational runbook for building, statically analyzing, test-signing, installing, stress-testing, and cleanly removing `ProxlynDrv.sys` in an isolated Windows VM.

> [!CAUTION]
> **NEVER run unsigned or test-signed kernel driver tests on a production host or daily workstation.**
> Always execute every loading, Driver Verifier, and crash-recovery step inside a disposable, snapshotted VM.
> If modifying firmware Secure Boot or test-signing settings on a dedicated physical test bench, **back up the BitLocker recovery key first** (`manage-bde -protectors -get C:`) so a boot-policy change cannot lock you out of the volume.

## 1. Prerequisites

- **Hypervisor & Guest VM:** Isolated Hyper-V, VMware Workstation, or QEMU/KVM VM running **Windows 10 (21H2+) x64** or **Windows 11 x64**.
- **Clean Baseline Snapshot:** Take a hypervisor snapshot **before** enabling test signing or installing `ProxlynDrv.sys`.
- **Host / Build Toolchain:**
  - Visual Studio 2022 with **Desktop development with C++** (x64 toolset).
  - Windows SDK matching the target OS build.
  - Windows Driver Kit (WDK) matching the installed Windows SDK version.
  - Windows Debugging Tools (WinDbg) configured for kernel debugging (recommended for capturing stack traces if Driver Verifier triggers a bugcheck).
- **VM Network:** Bridged or NAT adapter with a known reachable local HTTP/HTTPS endpoint for verifying fail-open connectivity.

## 2. Build & Static Analysis

Run from a **Developer PowerShell for VS 2022 (x64)** with WDK integration installed:

```powershell
# Debug x64 build
msbuild driver\ProxlynDrv\ProxlynDrv.vcxproj /p:Configuration=Debug /p:Platform=x64

# Release x64 build
msbuild driver\ProxlynDrv\ProxlynDrv.vcxproj /p:Configuration=Release /p:Platform=x64
```

### Static Analysis (`/analyze` / PREfast)

```powershell
msbuild driver\ProxlynDrv\ProxlynDrv.vcxproj `
    /p:Configuration=Debug `
    /p:Platform=x64 `
    /p:RunCodeAnalysis=true `
    /p:CodeAnalysisTreatWarningsAsErrors=true
```

### Static Driver Verifier (SDV) Notes

SDV validates KMDF/WFP contract rules (IRQL transitions, pool ownership, synchronization) prior to VM execution:

```powershell
# From the repository root
msbuild driver\ProxlynDrv\ProxlynDrv.vcxproj /t:sdv /p:Inputs="/check:*" /p:Configuration=Release /p:Platform=x64
```

Review the generated SDV defect viewer before installing the driver binary in the VM.

## 3. VM Test-Signing Setup

Inside the **isolated guest VM** from an elevated PowerShell prompt:

1. Confirm Secure Boot is disabled in the VM firmware settings (Hyper-V: **Settings → Security → Enable Secure Boot** unchecked).
2. Enable test signing:

```powershell
bcdedit /set testsigning on
Restart-Computer
```

3. After reboot, confirm the desktop displays the **Test Mode** watermark and `bcdedit /enum "{current}"` reports `testsigning Yes`.

## 4. Driver Verifier Configuration

Configure Driver Verifier **before** starting `ProxlynDrv.sys` so all pool allocations, IRQL checks, and I/O paths are audited from the first instruction.

The standard preset includes:
- **Special Pool** (catches buffer overruns/underruns and use-after-free)
- **Pool Tracking** (verifies zero leaked `'NlxP'` allocations on unload)
- **Force IRQL Checking** (catches illegal pageable memory access at `IRQL >= DISPATCH_LEVEL`)
- **I/O Verification** (validates IRP/IOCTL handling)
- **Deadlock Detection** (flags lock-hierarchy inversions)

Run in an elevated PowerShell prompt inside the VM, then reboot:

```powershell
verifier /standard /driver ProxlynDrv.sys
Restart-Computer
```

Verify active settings after reboot (and inspect runtime violations via WinDbg and Windows Event Viewer):

```powershell
verifier /query
```

## 5. Service Lifecycle Commands

Copy `ProxlynDrv.sys` (and `ProxlynDrv.inf` if installing via INF) into `C:\ProxlynTest\` inside the VM, then manage the kernel service with `sc.exe`:

```powershell
# Create demand-start kernel service (depends on BFE per ProxlynDrv.inf and ADR-0002)
sc.exe create ProxlynDrv type= kernel start= demand depend= BFE binPath= "C:\ProxlynTest\ProxlynDrv.sys"

# Start the driver
sc.exe start ProxlynDrv

# Inspect current state
sc.exe query ProxlynDrv

# Stop the driver cleanly
sc.exe stop ProxlynDrv

# Remove service registration
sc.exe delete ProxlynDrv
```

> [!IMPORTANT]
> On `sc.exe stop ProxlynDrv`, confirm Driver Verifier does **not** report leaked `'NlxP'` pool tags or invalid IRQL bugchecks.

## 6. Fail-Open Crash Test Checklist

Execute each scenario while running a continuous connectivity probe (e.g., `curl.exe -I https://example.org` or a local VM HTTP server) and confirm host networking stays reachable with zero BSODs.

> [!NOTE]
> `PROXLYN_DRIVER_STATS` does not yet expose `FailSafeBypassActive` or `FailSafeTrips`. Inspect those fields inside `DEVICE_CONTEXT` via **WinDbg** when executing the checklist below.

- [ ] **Startup Without Service:** Start `ProxlynDrv` with no `proxlyn-service.exe` running. Watchdog remains in `BYPASS_NO_SERVICE` (`FailSafeBypassActive = 1`); outbound TCP connects succeed directly.
- [ ] **Abrupt Service Termination:** Start `proxlyn-service.exe`, confirm active redirection, then kill it via Task Manager or `Stop-Process -Name proxlyn-service -Force`. Verify via WinDbg that handle closure decrements `ServiceHandleCount` to `0`, latches `FailSafeBypassActive = 1`, increments `FailSafeTrips`, and host networking remains reachable.
- [ ] **Heartbeat Timeout Expiry:** Pause or block the heartbeat IOCTL loop (e.g., debugger breakpoint on `proxlyn-service.exe`) for longer than `PROXLYN_WATCHDOG_DEFAULT_HEARTBEAT_TIMEOUT_MS` (15 s). Confirm `ProxlynWatchdogShouldBypass` latches bypass on the next connection attempt without deadlock or BSOD.
- [ ] **Pending Redirects Cap (Overload):** Generate concurrent outbound TCP connections reaching `PROXLYN_WATCHDOG_DEFAULT_MAX_PENDING_REDIRECTS` (2048) while the service is stalled. Confirm `ProxlynWatchdogTryEnterRedirect` returns `FALSE`, latches bypass without overshooting `MaxPendingRedirects`, and prevents pool exhaustion.
- [ ] **Recovery After Restart:** Restart `proxlyn-service.exe` after a fail-safe trip. Confirm via WinDbg that a fresh handle open plus heartbeat clears `FailSafeBypassActive` to `0` once `PendingRedirects < MaxPendingRedirects`.
- [ ] **Clean Unload Under Verifier:** Run `sc.exe stop ProxlynDrv` after all stress tests. Confirm `verifier /query` shows clean settings and zero bugchecks or violations appear in WinDbg or Windows Event Viewer.

## 7. Teardown & Cleanup

Always revert the VM after testing:

```powershell
# Stop and delete kernel service
sc.exe stop ProxlynDrv
sc.exe delete ProxlynDrv

# Reset Driver Verifier and reboot
verifier /reset
bcdedit /set testsigning off
Restart-Computer
```

Finally, restore the clean hypervisor snapshot created in Section 1.

## 8. Operator Verification Log

Record completed VM verification runs below before promoting a driver build.

| Date (UTC) | Operator | VM OS Build | WDK Version | Driver Git SHA | Build (`/W4 /WX`) | PREfast / SDV | Verifier Clean | Fail-Open Crash Tests | Unload Leak-Free | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| _TBD_ | _TBD_ | _TBD_ | _TBD_ | _TBD_ | Pending | Pending | Pending | Pending | Pending | _Pending VM execution_ |
