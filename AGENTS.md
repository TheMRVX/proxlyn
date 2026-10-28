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

## 4. Safety and System Boundaries

- Never execute destructive git commands (`git reset --hard`, deleting branches not owned by the agent).
- Never install kernel drivers, modify system network adapters, or run elevated administrative commands without explicit owner authorization.
- Never commit secrets, tokens, or private credentials.
- Never write robotic transcripts, AI prompts, or internal reasoning into commit messages, PR descriptions, or repository markdown files.

## 5. Architectural References

- Architecture Overview: [`docs/architecture/overview.md`](docs/architecture/overview.md)
- Architectural Decision Records: [`docs/architecture/adr/`](docs/architecture/adr/)
- CI/CD Specifications: [`docs/engineering/CI_CD.md`](docs/engineering/CI_CD.md)
- Testing Policy: [`docs/engineering/TESTING.md`](docs/engineering/TESTING.md)
