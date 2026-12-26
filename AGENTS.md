# AGENTS.md — Persistent Agent Operating Guidelines

Single authoritative governance file for automated agents working on **Proxlyn**.

## 1. Project Overview & Stack

- **Project:** Native Windows per-application TCP proxy router built in Rust with targeted Win32 and Windows Filtering Platform (WFP) integration.
- **Stack:** Rust (`edition = "2021"`, MSRV `1.85` in `Cargo.toml`), Tokio async runtime, `windows-sys`, and KMDF C driver scaffold (`driver/ProxlynDrv/`). No Electron, Chromium, or heavyweight web runtimes.
- **Public-Specification Boundary:** All protocol, interception, and routing designs must derive strictly from official public specifications (RFC 1928/1929 SOCKS5, RFC 9110/9112 HTTP CONNECT, Microsoft WDK/WFP documentation).

## 2. Verification & Build Commands

Throttle local Cargo parallelism on resource-constrained machines (`CARGO_BUILD_JOBS=2`); full verification runs on GitHub Actions.

- **Format check:** `cargo fmt --all -- --check`
- **Lint:** `CARGO_BUILD_JOBS=2 cargo clippy --workspace --all-targets --locked -- -D warnings`
- **Test all:** `CARGO_BUILD_JOBS=2 cargo test --workspace --locked`
- **Test single:** `CARGO_BUILD_JOBS=2 cargo test -p <crate> --locked <test_name>`
- **Build:** `CARGO_BUILD_JOBS=2 cargo build --workspace --locked`

## 3. Architecture Map

- `crates/proxlyn-core/` — SOCKS5, HTTP CONNECT, `RuleEngine`, `ProxySecret` (`#![deny(unsafe_code)]`)
- `crates/proxlyn-cli/` — Diagnostic CLI (`proxlyn-cli.exe`)
- `crates/proxlyn-secrets/` — Windows Credential Manager and DPAPI secret stores (Win32 FFI)
- `crates/proxlyn-windows/` — WFP redirect context, IOCTL wrappers, process path resolution (Win32 FFI)
- `driver/ProxlynDrv/` — KMDF WFP callout driver scaffold and shared C ABI (`shared_abi.h`)
- `docs/architecture/` — System overview ([`docs/architecture/overview.md`](docs/architecture/overview.md)) and immutable ADRs ([`docs/architecture/adr/`](docs/architecture/adr/))
- `docs/specs/` — Living feature specifications (`PRODUCT-SPEC` / `TECHNICAL-SPEC`) when scoped beyond an issue
- `docs/engineering/` — Canonical roadmap ([`MVP_TASK_PLAN.md`](docs/engineering/MVP_TASK_PLAN.md)) and engineering policies
- `docs/plans/` — Active single-feature execution plans (archived to `docs/archive/tracking/` after merge)

## 4. Mandatory Workflow & Versioning

- **Canonical Git Strategy:** Follow [`docs/engineering/GIT_STRATEGY.md`](docs/engineering/GIT_STRATEGY.md) and [`docs/engineering/DEVELOPMENT_WORKFLOW.md`](docs/engineering/DEVELOPMENT_WORKFLOW.md).
- **Trunk-Based & Issue-Driven:** `main` is the sole integration branch. Every change originates from a scoped GitHub Issue with clear acceptance criteria and merges via Pull Request (squash merge) after `CI`, `Security`, and `Docs CI` pass.
- **Worktree Isolation:** Develop each feature branch (`<type>/<issue-id>-<slug>`) in an isolated git worktree under `.worktrees/`.
- **Conventional Commits 1.0.0:** Use `<type>(<scope>): <imperative summary>` with approved scopes (`core`, `proxy`, `socks5`, `http`, `rules`, `dns`, `windows`, `service`, `ui`, `driver`, `ci`, `docs`, `deps`).
- **SemVer 2.0.0 & Release Tagging:** Follow [`.agents/rules/semver-tagging.md`](.agents/rules/semver-tagging.md) and [`docs/engineering/RELEASE_PROCESS.md`](docs/engineering/RELEASE_PROCESS.md). Annotated tags only (`git tag -a vX.Y.Z -m "Release vX.Y.Z"`), matching `[workspace.package].version` in `Cargo.toml`, on a merged `main` commit.
- **SDD & Documentation Skills:** Use `.agents/skills/sdd-workflow/` for spec-driven design, planning, and gated execution, and route post-implementation documentation sync (`CHANGELOG.md`, `README.md`, ADRs, `MVP_TASK_PLAN.md`) through [`.agents/skills/proxlyn-doc-maintainer/SKILL.md`](.agents/skills/proxlyn-doc-maintainer/SKILL.md).
- **Local Knowledge Graph:** `graphify-out/` is local-only and gitignored (see [`.agents/rules/graphify.md`](.agents/rules/graphify.md)). Consult it when present and refresh locally with `graphify update .` after code edits.

## 5. Operational Boundaries

### Always do

- Read relevant ADRs in `docs/architecture/adr/`, `docs/architecture/overview.md`, and `docs/engineering/MVP_TASK_PLAN.md` before proposing architectural changes.
- Enforce `#![deny(unsafe_code)]` in `crates/proxlyn-core` and apply [`.agents/rules/critical-modules.md`](.agents/rules/critical-modules.md) on driver, Win32 FFI, secrets, and protocol/routing modules.
- Run formatting, clippy (`-D warnings`), and tests before reporting a task complete.
- Synchronize documentation and `CHANGELOG.md` (`## [Unreleased]`) in the same PR.
- Re-read `AGENTS.md` and the active task block immediately after any context compaction.

### Ask first

- Modifying `driver/ProxlynDrv/shared_abi.h`, WFP callout layers, public crate APIs, CLI flags, or config schemas.
- Adding new Cargo dependencies (`deny.toml` compliance) or changing `.github/workflows/*.yml`.
- Deviating from an accepted ADR in `docs/architecture/adr/`.
- Installing kernel drivers, modifying system network adapters, running elevated administrative commands, pushing release tags, or publishing GitHub Releases.

### Never do

- Commit directly to `main`, force-push shared history, or run destructive git commands (`git reset --hard`, deleting branches not owned by the active task).
- Commit secrets, tokens, `.env` files, build artifacts, or anything under `graphify-out/`.
- Delete or weaken a failing test or disable lints/warnings to make CI pass.
- Edit or delete accepted ADRs in place (supersede with a new `ADR-NNNN-*.md` instead) or delete/move pushed release tags (SemVer §3).
- Start coding before approval of the spec/plan gate on medium or large changes.
- Write robotic transcripts, prompts, internal tool names, or reasoning logs into commit messages, PR descriptions, or public repository markdown files.

## 6. Architectural & Engineering References

- Architecture Overview: [`docs/architecture/overview.md`](docs/architecture/overview.md)
- Architectural Decision Records: [`docs/architecture/adr/`](docs/architecture/adr/)
- Feature Specifications: [`docs/specs/README.md`](docs/specs/README.md)
- MVP Task Plan: [`docs/engineering/MVP_TASK_PLAN.md`](docs/engineering/MVP_TASK_PLAN.md)
- Engineering Policies: [`GIT_STRATEGY.md`](docs/engineering/GIT_STRATEGY.md), [`DEVELOPMENT_WORKFLOW.md`](docs/engineering/DEVELOPMENT_WORKFLOW.md), [`CI_CD.md`](docs/engineering/CI_CD.md), [`TESTING.md`](docs/engineering/TESTING.md), [`RELEASE_PROCESS.md`](docs/engineering/RELEASE_PROCESS.md)
