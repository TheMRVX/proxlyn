# Tracking: Management CLI Commands (`TASK-M6-04`, Issue #88)

- **Date:** 2026-12-29
- **Branch:** `feat/88-management-cli`
- **Issue:** #88
- **Scope:** CLI management commands only (`profile validate`, `cred set|delete|status`, `service ping|status|reload|telemetry`). No `v1.0.0` version bump or release tag.

## Deliverables

- Added local workspace dependencies `proxlyn-secrets` and `proxlyn-service` to `crates/proxlyn-cli/Cargo.toml` (zero new external crates).
- Implemented `profile`, `cred`, and `service` subcommands and testable helpers in `crates/proxlyn-cli/src/main.rs`.
- Added Tier 1 unit tests in `crates/proxlyn-cli/src/main.rs` and Tier 2 integration tests in `crates/proxlyn-cli/tests/management_cli_integration.rs`.
- Added `docs/specs/management-cli-spec.md` (`AC-CLI-001`–`AC-CLI-010`).
- Synchronized `README.md`, `CHANGELOG.md`, `docs/architecture/overview.md`, and `docs/engineering/MVP_TASK_PLAN.md`.

## Deferred Release Gate

- Workspace version bump to `1.0.0` and `v1.0.0` annotated Git tag remain pending owner approval and VM driver verification (`TASK-M5-02`/`TASK-M5-03`).
