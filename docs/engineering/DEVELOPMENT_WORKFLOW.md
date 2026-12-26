# Development Workflow

This document specifies the step-by-step lifecycle for every authorized implementation task in Proxlyn, combining **Spec-Driven Development (SDD)** pre-implementation gates with an atomic issue-to-merge Git workflow.

## Right-Sizing Before Implementation

Not every change requires a full specification stack. Choose the track matching the change scope:

- **Small fix (single file / clear defect):** Open a scoped GitHub Issue with Acceptance Criteria and proceed directly to the Atomic Task Lifecycle below.
- **Medium feature (multi-module change):** Run a Doc-First check (`REUSE` / `EXTEND` / `NEW`), extend existing specs or issue Acceptance Criteria, break down tasks, then implement and sync docs.
- **Major milestone or subsystem (e.g., WFP driver, loopback router, Windows service, DNS resolver):** Complete gated pre-implementation artifacts in `docs/specs/` (Product Spec, Clarification audit, Technical Spec with Mermaid C4 diagrams and `AC-ID` coverage, MADR v4.0.0 ADRs in `docs/architecture/adr/`, and an INVEST execution plan in `docs/plans/`) before writing code.

## The Atomic Task Lifecycle

```text
┌──────────────┐     ┌────────────────┐     ┌──────────────┐
│ Spec / Issue │ ──> │ Git Worktree   │ ──> │ Atomic       │
│ & Plan Gate  │     │ & Feature Br.  │     │ Coding/Tests │
└──────────────┘     └────────────────┘     └──────┬───────┘
                                                   │
┌──────────────┐     ┌────────────────┐     ┌──────▼───────┐
│ Squash Merge │ <── │ Self-Review &  │ <── │ Pull Request │
│ & Plan Arch. │     │ CI Validation  │     │ & Remote Push│
└──────────────┘     └────────────────┘     └──────────────┘
```

### Step 1: Issue Intake and Scope Definition
- Identify or create an atomic GitHub Issue with clear Acceptance Criteria and explicit Non-Goals.
- For changes touching `driver/`, `crates/proxlyn-windows/`, `crates/proxlyn-secrets/`, or core protocol/routing modules, define a `P0`/`P1` `AC-ID` table covering happy path, boundary/error, and negative conditions.
- Assign labels (`type:*`, `area:*`, `priority:*`).

### Step 2: Worktree Creation
- Pull latest changes on `origin/main`.
- Add an isolated worktree under `.worktrees/`:
  ```bash
  git worktree add -b feat/<id>-<slug> .worktrees/<id>-<slug> origin/main
  ```

### Step 3: Incremental Implementation
- Build only the scoped functionality (one task per clean session when following an active `docs/plans/` checklist).
- Write corresponding Tier 1 unit or Tier 2 mock integration tests alongside production code.
- If requirements change mid-implementation, update the specification first before modifying implementation code.
- Keep dependencies and resource allocations minimal.

### Step 4: Upward Spec-Sync & Documentation Synchronization
- Update or supersede ADRs in `docs/architecture/adr/` (never edit accepted ADRs in place) if architecture or technical decisions evolved.
- Reconcile living docs (`CHANGELOG.md`, `docs/engineering/MVP_TASK_PLAN.md`, `docs/architecture/overview.md`, `docs/specs/`, `README.md`, `driver/README.md`) in the same worktree.
- Move completed ephemeral feature plans from `docs/plans/` to `docs/archive/tracking/YYYY-MM-DD-<slug>.md`.

### Step 5: Local Quality Verification
- Run local formatting, linter, and tests (throttling parallelism with `$env:CARGO_BUILD_JOBS = "2"` on resource-constrained machines):
  ```powershell
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets --locked -- -D warnings
  cargo test --workspace --locked
  ```

### Step 6: Commit
- Review staged diff with `git diff --staged`.
- Verify absence of secrets, build artifacts, or `graphify-out/` files.
- Commit using Conventional Commits 1.0.0.

### Step 7: Push & Open Pull Request
- Push the branch to remote:
  ```bash
  git push -u origin feat/<id>-<slug>
  ```
- Open a Pull Request referencing `Closes #<id>` using `.github/PULL_REQUEST_TEMPLATE.md`.

### Step 8: CI Observation & Failure Triage
- Wait for GitHub Actions (`CI`, `Security`, and `Docs CI`) to complete:
  ```bash
  gh pr checks <pr-number> --watch
  ```
- If CI fails: inspect diagnostic logs, reproduce locally, commit fix, and push to the same branch. Never disable warnings or delete tests to bypass checks.

### Step 9: Self-Review
- Review the complete PR diff against the spec's Acceptance Criteria, Non-Goals, and accepted ADRs.
- Check correctness, edge cases, error handling, `unsafe`/FFI safety boundaries, documentation sync, and commit messages.

### Step 10: Squash Merge and Cleanup
- When all checks are green and reviews satisfied, squash merge:
  ```bash
  gh pr merge <pr-number> --squash --delete-branch
  ```
- Return to main workspace, pull latest `main`, and remove the local worktree:
  ```bash
  git worktree remove .worktrees/<id>-<slug>
  ```
