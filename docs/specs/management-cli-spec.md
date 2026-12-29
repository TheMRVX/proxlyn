---
title: "Management CLI Commands (Profile, Credential & Service) — Specification"
status: implemented
owner: "TheMRVX"
last_updated: 2026-12-29
related_specs:
  - docs/specs/toml-profile-config-spec.md
  - docs/specs/windows-service-spec.md
---

# Management CLI Commands (Profile, Credential & Service) — Specification

## 1. Context and Problem Statement

`proxlyn-cli` previously provided only `version` and `test-proxy` diagnostic commands. With declarative TOML profile loading (`TASK-M6-02`), Windows Credential Manager storage (`TASK-M6-01`), and the headless Windows Service with Named Pipe IPC (`TASK-M6-03`) in place, operators need lightweight, secret-safe CLI commands to validate profiles, manage credentials, and inspect or reload the running service.

This specification covers the CLI management portion of `TASK-M6-04` (tracked in [Issue #88](https://github.com/TheMRVX/proxlyn/issues/88)). The `v1.0.0` version bump and release tag remain pending owner approval and VM driver verification.

## 2. Goals and Non-Goals

- **Goals:**
  - `proxlyn-cli profile validate <path>` for dry-run structural, semantic, and `ADR-0003` plaintext-secret validation via `proxlyn_core::ProfileConfig::validate_file`.
  - `proxlyn-cli cred set <proxy-id> --username <username> [--password-stdin]`, `cred delete <proxy-id>`, and `cred status <proxy-id>` backed by `proxlyn_secrets::CredentialManagerStore` with zero plaintext `--password` flag and redacted output.
  - `proxlyn-cli service ping|status|reload [--profile <path>]|telemetry [--pipe-name <pipe>]` communicating with `proxlyn-service` over Named Pipe IPC (`\\.\pipe\proxlyn` by default).
  - Zero new external crates added to `Cargo.lock`.
- **Non-Goals:**
  - Bumping `[workspace.package].version` to `1.0.0` or pushing release tags.
  - Modifying `proxlyn-core`, `proxlyn-router`, `proxlyn-secrets`, `proxlyn-service`, `proxlyn-windows`, or `driver/ProxlynDrv/`.

## 3. Command Contract

| Command | Backend | Exit Codes |
| --- | --- | --- |
| `profile validate <path>` | `proxlyn_core::ProfileConfig::validate_file` | `0` valid, `1` error |
| `cred set <proxy-id> --username <user> [--password-stdin]` | `resolve_proxy_password` + `CredentialManagerStore::set_proxy_password` | `0` stored, `1` error |
| `cred delete <proxy-id>` | `CredentialManagerStore::delete_proxy_password` | `0` deleted/not found, `1` error |
| `cred status <proxy-id>` | `CredentialManagerStore::get_proxy_password` | `0` found/not found, `1` error |
| `service ping [--pipe-name <pipe>]` | `IpcRequest::Ping` | `0` pong, `1` error |
| `service status [--pipe-name <pipe>]` | `IpcRequest::Status` | `0` ok, `1` error |
| `service reload [--profile <path>] [--pipe-name <pipe>]` | `IpcRequest::Reload` | `0` reloaded, `1` error |
| `service telemetry [--pipe-name <pipe>]` | `IpcRequest::Telemetry` | `0` ok, `1` error |

## 4. Security Boundaries (`ADR-0003`)

- No `--password` CLI flag is accepted on `cred set` or `test-proxy`.
- Password input reuses `resolve_proxy_password` (`--password-stdin`, `PROXLYN_PROXY_PASSWORD`, interactive no-echo prompt via `rpassword`).
- `cred set` and `cred status` output never displays secret material.
- All unit and integration tests added by this specification generate runtime tokens instead of using hardcoded password literals (pre-existing `test-proxy` unit tests retain dummy literals).
- Per [ADR-0003 §3.2](../architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md), Windows Credential Manager vaults are bound to the logon security context: credentials written via `proxlyn-cli cred set` in an interactive user session are **not** visible to `LocalSystem` or `NT SERVICE\ProxlynService`.

## 5. Acceptance Criteria (`AC-ID` Table)

| AC-ID | Priority | Type | Condition (Given / When) | Expected Result (Observable) | Verification (Named Test) |
| --- | --- | --- | --- | --- | --- |
| AC-CLI-001 | P0 | Happy | Parse `profile validate <path>` | Produces `ProfileCommands::Validate` with expected path | `test_cli_parse_profile_validate` |
| AC-CLI-002 | P0 | Happy | Run `proxlyn-cli profile validate` on a valid schema v1 TOML file | Prints `[SUCCESS] Profile is valid.` and policy summary; exits `0` | `test_cli_profile_validate_valid_file` |
| AC-CLI-003 | P0 | Security | Run `proxlyn-cli profile validate` on a TOML file containing a plaintext secret key | Prints `[ERROR] Profile validation failed:` mentioning `ADR-0003`; exits non-zero | `test_cli_profile_validate_rejects_plaintext_secret_key` |
| AC-CLI-004 | P0 | Happy | Parse `cred set`, `cred delete`, and `cred status` subcommands | All three parse cleanly with expected arguments | `test_cli_parse_cred_commands_and_reject_password_flag` |
| AC-CLI-005 | P0 | Security | Invoke `cred set` with `--password <token>` | Rejected by `clap` with non-zero exit code | `test_cli_cred_set_rejects_plaintext_password_flag` |
| AC-CLI-006 | P0 | Happy | Execute `run_cred_status` / `run_cred_set` / `run_cred_delete` with isolated prefix | Round-trips cleanly, never prints secret, cleans up on drop | `test_cred_helpers_round_trip_isolated_prefix` |
| AC-CLI-007 | P0 | Happy | Parse `service ping`, `status`, `reload [--profile]`, `telemetry`, and `--pipe-name` | Defaults to `DEFAULT_PIPE_NAME` and supports override | `test_cli_parse_service_commands` |
| AC-CLI-008 | P0 | Happy | Format `Pong`, `Status`, `Reloaded`, `Telemetry`, and `Error` IPC responses | Produces concise human-readable text or returns `Err` for `IpcResponse::Error` | `test_format_ipc_responses` |
| AC-CLI-009 | P0 | Happy | Run `proxlyn-cli service ping/status/reload/telemetry` against in-process Named Pipe `IpcServer` | All subcommands succeed; `IpcResponse::Error` exits non-zero | `test_cli_service_ipc_round_trip` |
| AC-CLI-010 | P0 | Constraint | Inspect `git diff Cargo.lock` after adding local workspace deps | Zero new external crates added | `git diff Cargo.lock` |
