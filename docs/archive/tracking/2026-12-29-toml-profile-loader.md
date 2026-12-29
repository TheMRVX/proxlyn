# Plan: TOML Profile Configuration & Atomic Reload (`TASK-M6-02`) — Completed Archive

- **Issue:** [`#82`](https://github.com/TheMRVX/proxlyn/issues/82)
- **Spec:** [toml-profile-config-spec.md](../../specs/toml-profile-config-spec.md)
- **Worktree / Branch:** `.worktrees/82-toml-profile-loader` (`feat/82-toml-profile-loader`)

## Completed Tasks

- [x] **T-01:** Add `serde` (`derive`) and `toml` (`0.8`) to `crates/proxlyn-core/Cargo.toml` and add `RuleEngine::apply_configuration` / `RuleEngine::rules` in `crates/proxlyn-core/src/rule.rs`.
- [x] **T-02:** Write `docs/specs/toml-profile-config-spec.md` with TOML v1 schema, pipeline diagram, security boundaries, and `AC-CFG-001`–`AC-CFG-012` table.
- [x] **T-03:** Implement `crates/proxlyn-core/src/config.rs` (`ProfileConfig`, `PolicyConfig`, `ProxyProfileEntry`, `RuleProfileEntry`, `PortSpec`, `CredentialResolver`, `NoopCredentialResolver`, `CompiledProfile`, `ConfigError`, recursive plaintext-secret rejection per `ADR-0003`, dry-run validation, file/string loaders, and atomic reload helpers) + Tier 1 unit tests (`AC-CFG-001`, `004`, `005`, `008`, `011`) and re-export in `crates/proxlyn-core/src/lib.rs`.
- [x] **T-04:** Add Tier 2 integration tests in `crates/proxlyn-core/tests/config_integration.rs` (`AC-CFG-002`, `003`, `006`, `007`, `009`, `010`, `012`).
- [x] **D-01:** Synchronize `docs/architecture/overview.md`, `README.md`, `CHANGELOG.md`, and `docs/engineering/MVP_TASK_PLAN.md`.
