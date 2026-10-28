# Development Workflow

This document specifies the step-by-step lifecycle for every authorized implementation task in Proxlyn.

## The Atomic Task Lifecycle

```text
┌──────────────┐     ┌────────────────┐     ┌──────────────┐
│ GitHub Issue │ ──> │ Git Worktree   │ ──> │ Atomic       │
│ Backlog      │     │ & Feature Br.  │     │ Coding/Tests │
└──────────────┘     └────────────────┘     └──────┬───────┘
                                                   │
┌──────────────┐     ┌────────────────┐     ┌──────▼───────┐
│ Squash Merge │ <── │ Self-Review &  │ <── │ Pull Request │
│ into main    │     │ CI Validation  │     │ & Remote Push│
└──────────────┘     └────────────────┘     └──────────────┘
```

### Step 1: Issue Intake and Scope Definition
- Identify or create an atomic GitHub Issue with clear acceptance criteria.
- Define what is explicitly in scope and out of scope.
- Assign labels (`type:*`, `area:*`, `priority:*`).

### Step 2: Worktree Creation
- Pull latest changes on `origin/main`.
- Add an isolated worktree under `.worktrees/`:
  ```bash
  git worktree add -b feat/<id>-<slug> .worktrees/<id>-<slug> origin/main
  ```

### Step 3: Incremental Implementation
- Build only the scoped functionality.
- Write corresponding unit or integration tests alongside production code.
- Keep dependencies and resource allocations minimal.

### Step 4: Documentation Synchronization
- Update or create ADRs if architecture or technical decisions evolved.
- Update technical manuals or README files in the same worktree.
- Verify examples and paths remain accurate.

### Step 5: Local Quality Verification
- Run local formatting, linter, and tests:
  ```powershell
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets --locked -- -D warnings
  cargo test --workspace --locked
  ```

### Step 6: Commit
- Review staged diff with `git diff --staged`.
- Verify absence of secrets or build artifacts.
- Commit using Conventional Commits 1.0.0.

### Step 7: Push & Open Pull Request
- Push the branch to remote:
  ```bash
  git push -u origin feat/<id>-<slug>
  ```
- Open a Pull Request referencing `Closes #<id>` using the standard PR template.

### Step 8: CI Observation & Failure Triage
- Wait for GitHub Actions to complete:
  ```bash
  gh pr checks <pr-number> --watch
  ```
- If CI fails: inspect diagnostic logs, reproduce locally, commit fix, and push to the same branch. Never disable warnings or delete tests to bypass checks.

### Step 9: Rigorous Self-Review
- Review the complete PR diff.
- Check correctness, edge cases, error handling, safety boundaries, documentation, and commit messages.

### Step 10: Squash Merge and Cleanup
- When all checks are green and reviews satisfied, squash merge:
  ```bash
  gh pr merge <pr-number> --squash --delete-branch
  ```
- Return to main workspace, pull latest `main`, and remove the local worktree:
  ```bash
  git worktree remove .worktrees/<id>-<slug>
  ```
