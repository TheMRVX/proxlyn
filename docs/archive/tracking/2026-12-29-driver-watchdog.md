# Plan: Emergency Watchdog Fail-Safe & Driver Testing Runbook (`TASK-M5-03`) — Tracking Archive

- **Issue:** [`#87`](https://github.com/TheMRVX/proxlyn/issues/87)
- **Spec:** [driver-watchdog-spec.md](../../specs/driver-watchdog-spec.md)
- **Runbook:** [DRIVER_TESTING_RUNBOOK.md](../../engineering/DRIVER_TESTING_RUNBOOK.md)
- **Worktree / Branch:** `.worktrees/87-driver-watchdog` (`feat/87-driver-watchdog`)

## Completed Tasks (Parallel Pass — Exclusive Files)

- [x] **T-01:** Implement self-contained kernel watchdog header `driver/ProxlynDrv/watchdog.h` (`PROXLYN_WATCHDOG_DEFAULT_HEARTBEAT_TIMEOUT_MS`, `PROXLYN_WATCHDOG_DEFAULT_MAX_PENDING_REDIRECTS`, `PROXLYN_WATCHDOG_STATE`, SAL annotations, IRQL <= `DISPATCH_LEVEL` safety invariants).
- [x] **T-02:** Implement lock-free kernel watchdog source `driver/ProxlynDrv/watchdog.c` (overflow-safe monotonic millisecond helper, underflow-safe CAS loops, `0 -> 1` trip latching, NULL pointer guards).
- [x] **T-03:** Author isolated VM testing runbook `docs/engineering/DRIVER_TESTING_RUNBOOK.md` covering safety warnings, BitLocker backup, VS 2022 + WDK build, `/analyze` & SDV, `bcdedit /set testsigning on`, Driver Verifier flags, `sc.exe` lifecycle, fail-open crash test checklist, cleanup, and operator verification log template.
- [x] **T-04:** Author specification `docs/specs/driver-watchdog-spec.md` with Mermaid state diagram and `AC-WDG-001`–`AC-WDG-008` table.
- [ ] **T-05 (Follow-up integration pass):** Wire `watchdog.{h,c}` into `driver/ProxlynDrv/driver.{h,c}`, `callout.c`, `ProxlynDrv.vcxproj`, `CHANGELOG.md`, and `docs/engineering/MVP_TASK_PLAN.md` after `TASK-M5-02` merges.
- [ ] **T-06 (Operator VM pass):** Execute `DRIVER_TESTING_RUNBOOK.md` in an isolated Windows VM with WDK installed and record results in the Operator Verification Log.
