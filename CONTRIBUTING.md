# Contributing to Proxlyn

Thank you for contributing to Proxlyn. This project enforces strict engineering standards to ensure stability, maintainability, and security.

## Code of Conduct & Operating Standards

1. **GitHub-First Workflow:** Every code change must originate from a GitHub Issue with clear acceptance criteria.
2. **Isolated Branches:** Do not commit directly to `main`. Fork or branch from `origin/main` (maintainers and automated agents use isolated git worktrees under `.worktrees/`).
3. **Conventional Commits:** Write structured commit messages following Conventional Commits 1.0.0 (`feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `build`, `ci`, `chore`).
4. **Scope Discipline:** Keep changes atomic and focused. Do not mix refactors, feature changes, and dependency updates in a single PR.
5. **Continuous Documentation:** Any architectural or behavioural change must update corresponding documentation and ADRs in the same PR.

## Development Process

1. **Pick or create an issue:** Ensure the issue scope and acceptance criteria are unambiguous.
2. **Create branch in worktree:**
   ```bash
   git fetch origin
   git worktree add -b feat/<issue-id>-<description> .worktrees/<issue-id>-<description> origin/main
   ```
3. **Implement and test locally:**
   ```powershell
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked
   ```
   On resource-constrained machines, throttle Cargo parallelism with `$env:CARGO_BUILD_JOBS = "2"`.
4. **Stage intentionally and commit:**
   ```bash
   git add <specific-files>
   git commit -m "feat(<scope>): <summary>"
   ```
5. **Open Pull Request:** Follow the PR template. CI must pass on Windows runners before merging.
6. **Squash and merge:** Once approved and CI is green, squash-merge into `main` and delete the feature branch. Clean up the local worktree:
   ```bash
   git worktree remove .worktrees/<issue-id>-<description>
   ```

For detailed policies, refer to [`docs/engineering/DEVELOPMENT_WORKFLOW.md`](docs/engineering/DEVELOPMENT_WORKFLOW.md) and [`docs/engineering/GIT_STRATEGY.md`](docs/engineering/GIT_STRATEGY.md).
