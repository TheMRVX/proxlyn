# AGENTS.md — Persistent Agent Operating Guidelines

This document defines the mandatory operating policies and engineering standards for all automated agents and contributors working on the **Proxlyn** repository.

## 1. Project Purpose and Scope

Proxlyn is a native, lightweight Windows application-level proxy router built primarily with Rust and minimal Windows-native system components. It operates as a clean-room implementation inspired by Proxifier's routing concepts without reproducing proprietary code, assets, or mechanisms.

## 2. Core Constraints

- **Language & Runtime:** Rust for core networking, protocol parsing, and rule evaluation. Minimal Win32/C++ for Windows OS integration. No Electron, Chromium, or bloated web runtimes.
- **Resource Discipline:** Target low CPU, low memory footprint, and small binary size. Local compilation should be throttled (`CARGO_BUILD_JOBS=2`) on resource-constrained development machines; heavy verification relies on GitHub Actions.
- **Clean-Room Boundary:** All network protocol implementations, interception designs, and routing logic must derive from official public specifications (e.g., RFC 1928 for SOCKS5, RFC 7231 for HTTP CONNECT, Microsoft WFP documentation) or clean-room behavioral observations.

## 3. Mandatory Development Workflow

All work must strictly follow the repository engineering policies:
- **Canonical Strategy:** Read and follow [`docs/engineering/GIT_STRATEGY.md`](docs/engineering/GIT_STRATEGY.md).
- **Trunk-Based:** The `main` branch is the sole integration branch. Direct commits and force pushes to `main` are strictly prohibited.
- **Issue-Driven:** Every change must originate from a scoped GitHub Issue with clear acceptance criteria.
- **Worktree Isolation:** Use an isolated git worktree located under `.worktrees/` for each feature branch.
- **Conventional Commits:** Follow Conventional Commits 1.0.0 (`feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `build`, `ci`, `chore`). See [`docs/engineering/GIT_STRATEGY.md`](docs/engineering/GIT_STRATEGY.md) for allowed formats and prohibited styles.
- **PR Lifecycle:** Every change merges via Pull Request with required CI checks passing, followed by squash merge.
- **Continuous Documentation:** Documentation is part of every PR. Never defer documentation to a later date.

## 4. Semantic Versioning & Git Tagging Policy (`SemVer 2.0.0`)

All release versions and Git tags MUST strictly follow [Semantic Versioning 2.0.0](https://semver.org/), [`.agents/rules/semver-tagging.md`](.agents/rules/semver-tagging.md), and [`docs/engineering/RELEASE_PROCESS.md`](docs/engineering/RELEASE_PROCESS.md):

- **Annotated Tag Format:** Use annotated tags prefixed with `v` (`git tag -a vX.Y.Z -m "Release vX.Y.Z"`). Lightweight tags are prohibited. `X.Y.Z` MUST match `[workspace.package].version` in `Cargo.toml`.
- **Increment Rules:**
  - **Pre-`1.0.0` (`0.y.z`):** Bump `MINOR` (`0.Y.0`) for completed milestones, new crates, or breaking API/ABI changes; bump `PATCH` (`0.y.Z`) for bug fixes, security patches, and non-breaking increments; use `-alpha.N` / `-beta.N` / `-rc.N` for pre-releases.
  - **Stable (`>=1.0.0`):** Bump `MAJOR` for breaking changes (`feat!:` / `BREAKING CHANGE:`), `MINOR` for backward-compatible features (`feat`), and `PATCH` for backward-compatible fixes/security patches (`fix`, `perf`).
- **Pre-Tag Gate:** Tag ONLY a merged `main` commit after an atomic `chore(release): prepare vX.Y.Z` PR (bumping `Cargo.toml`/`Cargo.lock`, finalizing `CHANGELOG.md` with release date and compare links, and syncing `graphify-out/`) has passed all `CI` and `Security` checks.
- **Tag Immutability & Approval:** Never delete, move, or re-tag a pushed version (SemVer §3); ship fixes as a new version instead. Never push a release tag or publish a GitHub Release without explicit owner authorization.

## 5. Knowledge Graph (`graphify`) and Multi-Agent Execution

- **Mandatory Graphify Update on Every Task:** Every time a task modifies code, configuration, or documentation, you MUST update the repository knowledge graph (`graphify-out/`) before committing and opening the Pull Request:
  1. Run `graphify update .` (or `graphify extract . --code-only --cargo` + `graphify export wiki` when new modules/crates are introduced, followed by regenerating `graphify-out/GRAPH_REPORT.md`).
  2. Never commit `graphify-out/cache/`, `graphify-out/.graphify_*`, `graphify-out/manifest.json`, or `graphify-out/graph.html` (excluded via `.gitignore`); commit only the portable graph outputs (`graphify-out/graph.json`, `graphify-out/GRAPH_REPORT.md`, and `graphify-out/wiki/`).
- **Graph-First Codebase Navigation:** Before grepping or reading whole modules, query `graphify-out/graph.json` (`graphify query`, `graphify path`, `graphify explain`, or `graphify-out/wiki/index.md`) to scope affected symbols and architectural boundaries.
- **Dedicated Documentation Subagent:** Route all post-implementation documentation updates (`CHANGELOG.md`, ADRs, `README.md`, `MVP_TASK_PLAN.md`, and Graphify doc-sync) to the dedicated `doc-maintainer` subagent defined in [`.agents/skills/proxlyn-doc-maintainer/SKILL.md`](.agents/skills/proxlyn-doc-maintainer/SKILL.md) and [`docs/engineering/SUBAGENT_PLAYBOOK.md`](docs/engineering/SUBAGENT_PLAYBOOK.md).
- **MVP Atomic Task Blueprint:** Follow the wave ordering, strict file ownership, and verification gates in [`docs/engineering/MVP_TASK_PLAN.md`](docs/engineering/MVP_TASK_PLAN.md). Standard workflow skills include `github`, `teamwork`, `swarm`, `git-workflow-and-versioning`, `using-git-worktrees`, `changelog-generator`, `conventional-commit-gen`, `coderabbit-config`, `ci-cd-and-automation`, `context7-mcp`, and `google-antigravity-sdk`.

## 6. Safety and System Boundaries

- Never execute destructive git commands (`git reset --hard`, deleting branches not owned by the agent).
- Never install kernel drivers, modify system network adapters, or run elevated administrative commands without explicit owner authorization.
- Never commit secrets, tokens, or private credentials.
- Never write robotic transcripts, AI prompts, or internal reasoning into commit messages, PR descriptions, or repository markdown files.

## 7. Architectural References

- Architecture Overview: [`docs/architecture/overview.md`](docs/architecture/overview.md)
- Architectural Decision Records: [`docs/architecture/adr/`](docs/architecture/adr/)
- CI/CD Specifications: [`docs/engineering/CI_CD.md`](docs/engineering/CI_CD.md)
- Release Process & SemVer Policy: [`docs/engineering/RELEASE_PROCESS.md`](docs/engineering/RELEASE_PROCESS.md), [`.agents/rules/semver-tagging.md`](.agents/rules/semver-tagging.md)
- Testing Policy: [`docs/engineering/TESTING.md`](docs/engineering/TESTING.md)
- MVP Task Plan & Subagent Playbook: [`docs/engineering/MVP_TASK_PLAN.md`](docs/engineering/MVP_TASK_PLAN.md), [`docs/engineering/SUBAGENT_PLAYBOOK.md`](docs/engineering/SUBAGENT_PLAYBOOK.md)
- Knowledge Graph Report: [`graphify-out/GRAPH_REPORT.md`](graphify-out/GRAPH_REPORT.md)
