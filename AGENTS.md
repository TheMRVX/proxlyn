# AGENTS.md — Persistent Agent Operating Guidelines

This document defines the mandatory operating policies and engineering standards for automated agents working on the **Proxlyn** repository.

## 1. Project Purpose and Scope

Proxlyn is a native Windows per-application proxy routing project built primarily in Rust with targeted Win32 and Windows Filtering Platform (WFP) integration.

## 2. Core Constraints

- **Language & Runtime:** Rust for core networking, protocol parsing, and rule evaluation (`proxlyn-core` enforces `#![deny(unsafe_code)]`). Minimal Win32/C++ for Windows OS and WFP integration. No Electron, Chromium, or heavyweight web runtimes.
- **Resource Discipline:** Target low CPU and memory overhead and small binary size. Throttle local compilation (`CARGO_BUILD_JOBS=2`) on resource-constrained development machines; heavy verification runs on GitHub Actions.
- **Public-Specification Boundary:** All network protocol implementations, interception designs, and routing logic must derive from official public specifications (e.g., RFC 1928/1929 for SOCKS5, RFC 9110/9112 for HTTP CONNECT, Microsoft WDK/WFP documentation).

## 3. Mandatory Development Workflow

All work must follow the repository engineering policies:
- **Canonical Strategy:** Read and follow [`docs/engineering/GIT_STRATEGY.md`](docs/engineering/GIT_STRATEGY.md).
- **Trunk-Based:** `main` is the sole integration branch. Direct commits and force pushes to `main` are prohibited.
- **Issue-Driven:** Every change originates from a scoped GitHub Issue with clear acceptance criteria.
- **Worktree Isolation:** Use an isolated git worktree under `.worktrees/` for each feature branch.
- **Conventional Commits:** Follow Conventional Commits 1.0.0 (`feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `build`, `ci`, `chore`). See [`docs/engineering/GIT_STRATEGY.md`](docs/engineering/GIT_STRATEGY.md).
- **PR Lifecycle:** Every change merges via Pull Request with required `CI` and `Security` checks passing, followed by squash merge.
- **Continuous Documentation:** Keep documentation synchronized in the same PR.

## 4. Semantic Versioning & Git Tagging Policy (`SemVer 2.0.0`)

All release versions and Git tags MUST follow [Semantic Versioning 2.0.0](https://semver.org/), [`.agents/rules/semver-tagging.md`](.agents/rules/semver-tagging.md), and [`docs/engineering/RELEASE_PROCESS.md`](docs/engineering/RELEASE_PROCESS.md):

- **Annotated Tag Format:** Use annotated tags prefixed with `v` (`git tag -a vX.Y.Z -m "Release vX.Y.Z"`). Lightweight tags are prohibited. `X.Y.Z` MUST match `[workspace.package].version` in `Cargo.toml`.
- **Increment Rules:**
  - **Pre-`1.0.0` (`0.y.z`):** Bump `MINOR` (`0.Y.0`) for completed milestones, new crates, or breaking API/ABI changes; bump `PATCH` (`0.y.Z`) for bug fixes, security patches, and non-breaking increments; use `-alpha.N` / `-beta.N` / `-rc.N` for pre-releases.
  - **Stable (`>=1.0.0`):** Bump `MAJOR` for breaking changes (`feat!:` / `BREAKING CHANGE:`), `MINOR` for backward-compatible features (`feat`), and `PATCH` for backward-compatible fixes/security patches (`fix`, `perf`).
- **Pre-Tag Gate:** Tag ONLY a merged `main` commit after an atomic `chore(release): prepare vX.Y.Z` PR (bumping `Cargo.toml`/`Cargo.lock` and finalizing `CHANGELOG.md` with release date and compare links) has passed all `CI` and `Security` checks.
- **Tag Immutability & Approval:** Never delete, move, or re-tag a pushed version (SemVer §3); ship fixes as a new version instead. Never push a release tag or publish a GitHub Release without explicit owner authorization.

## 5. Local Knowledge Graph & Documentation Sync

- **Local-Only Knowledge Graph:** `graphify-out/` is excluded via `.gitignore` and MUST NOT be committed to Git. When `graphify-out/graph.json` is present locally, consult it (`graphify query`, `graphify path`, `graphify explain`) to scope symbol impact before reading whole modules, and refresh it locally with `graphify update .` after code changes.
- **Documentation Maintenance:** Route post-implementation documentation updates (`CHANGELOG.md`, ADRs, `README.md`, `MVP_TASK_PLAN.md`) through [`.agents/skills/proxlyn-doc-maintainer/SKILL.md`](.agents/skills/proxlyn-doc-maintainer/SKILL.md).
- **MVP Task Plan:** Follow the wave ordering, file ownership, and verification gates in [`docs/engineering/MVP_TASK_PLAN.md`](docs/engineering/MVP_TASK_PLAN.md).

## 6. Safety and System Boundaries

- Never execute destructive git commands (`git reset --hard`, deleting branches not owned by the agent).
- Never install kernel drivers, modify system network adapters, or run elevated administrative commands without explicit owner authorization.
- Never commit secrets, tokens, or private credentials.
- Never write robotic transcripts, AI prompts, internal tool names, or reasoning logs into commit messages, PR descriptions, or public repository markdown files.

## 7. Architectural References

- Architecture Overview: [`docs/architecture/overview.md`](docs/architecture/overview.md)
- Architectural Decision Records: [`docs/architecture/adr/`](docs/architecture/adr/)
- CI/CD Specifications: [`docs/engineering/CI_CD.md`](docs/engineering/CI_CD.md)
- Release Process & SemVer Policy: [`docs/engineering/RELEASE_PROCESS.md`](docs/engineering/RELEASE_PROCESS.md), [`.agents/rules/semver-tagging.md`](.agents/rules/semver-tagging.md)
- Testing Policy: [`docs/engineering/TESTING.md`](docs/engineering/TESTING.md)
- MVP Task Plan: [`docs/engineering/MVP_TASK_PLAN.md`](docs/engineering/MVP_TASK_PLAN.md)
