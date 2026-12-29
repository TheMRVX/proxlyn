# Plan: Windows Service Runner, BFE Manager & Named Pipe IPC (`TASK-M6-03`) — Completed Archive

- **Issue:** [`#84`](https://github.com/TheMRVX/proxlyn/issues/84)
- **Spec:** [windows-service-spec.md](../../specs/windows-service-spec.md)
- **Worktree / Branch:** `.worktrees/84-windows-service` (`feat/84-windows-service`)

## Completed Tasks

- [x] **T-01:** Add `crates/proxlyn-service` to workspace members using workspace-locked crates (`tokio`, `clap`, `serde`, `toml`, `thiserror`, `tracing`, `tracing-subscriber`, `windows-sys = "0.61"`).
- [x] **T-02:** Write `docs/specs/windows-service-spec.md` with Mermaid architecture diagram, ABI/IPC contracts, security boundaries, and `AC-SVC-001`–`AC-SVC-012` table.
- [x] **T-03:** Implement `crates/proxlyn-service/src/bfe.rs` (`ProxlynDriverStats`, IOCTL constants matching `driver/ProxlynDrv/shared_abi.h`, callout GUIDs matching `driver/ProxlynDrv/driver.h`, `BfeController` / `DriverChannel` traits, `MockBfeController` / `MockDriverChannel`, `Win32BfeController` with `FWPM_SESSION_FLAG_DYNAMIC`, `Win32DriverChannel`) + Tier 1 unit tests (`AC-SVC-001`, `AC-SVC-002`).
- [x] **T-04:** Implement `crates/proxlyn-service/src/ipc.rs` (`DEFAULT_PIPE_NAME`, `DEFAULT_PIPE_SDDL`, `MAX_IPC_FRAME_BYTES`, `IpcRequest` / `IpcResponse`, framing helpers, `SecurityDescriptorGuard` with RAII `LocalFree`, `IpcServer` / `IpcServerHandle`, `send_ipc_request`) + Tier 1 unit tests (`AC-SVC-003`, `AC-SVC-008`).
- [x] **T-05:** Implement `crates/proxlyn-service/src/service.rs`, `src/lib.rs`, and `src/main.rs` (`ServiceHost`, `RunningService` ordered teardown & rollback, `ServiceCredentialResolver`, watchdog heartbeat task, `--console` / `--mock-wfp` mode, Windows SCM dispatcher) + CLI unit test (`AC-SVC-011`).
- [x] **T-06:** Add Tier 2 integration tests in `crates/proxlyn-service/tests/service_integration.rs` (`AC-SVC-004`–`AC-SVC-010`, `AC-SVC-012`).
- [x] **D-01:** Synchronize `docs/architecture/overview.md`, `README.md`, `CHANGELOG.md`, and `docs/engineering/MVP_TASK_PLAN.md`.
