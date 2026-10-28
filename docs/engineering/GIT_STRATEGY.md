# Git & GitHub Engineering Strategy

## 1. Overview and Core Principles

Proxlyn treats the GitHub repository as the authoritative engineering record of project state. Every merged change is a permanent, reviewable asset. We adhere to short-lived trunk-based development with strict atomicity and high-fidelity commit histories.

## 2. Repository Governance

- **Integration Branch:** `main` is the sole stable integration branch.
- **Direct Commits Prohibited:** Never commit directly to `main`.
- **No Force Pushes:** Force pushes (`--force`, `-f`) to `main` are strictly forbidden.
- **Branch Protection:** Pull requests are required before merging. Required CI checks must pass. Linear history is enforced.
- **Merge Strategy:** Squash merging is the default for feature, bug fix, and documentation PRs to maintain a clean, linear git log.

## 3. Branching Model and Naming Conventions

All branches are short-lived (1–3 days) and branch from `origin/main`.

### Naming Format
`<type>/<issue-id>-<short-description>`

### Approved Branch Types
- `feat/`: New functional capability.
- `fix/`: Defect or bug correction.
- `refactor/`: Code reorganization without behavioral change.
- `docs/`: Documentation additions or updates.
- `ci/`: Continuous integration and pipeline configurations.
- `chore/`: Dependency, tooling, or repository maintenance.

### Examples
- `feat/12-socks5-handshake`
- `fix/23-proxy-timeout`
- `ci/31-windows-rust-checks`

## 4. Git Worktree Lifecycle

To ensure workspace isolation and avoid context switching in the primary checkout, all feature development takes place in isolated git worktrees.

### Placement
Worktrees must reside in the project-local `.worktrees/` directory, which is excluded from version control via `.gitignore`.

### Worktree Workflow
```bash
# 1. Fetch latest changes
git fetch origin

# 2. Create isolated worktree with target branch
git worktree add -b feat/12-socks5-handshake .worktrees/12-socks5-handshake origin/main

# 3. Enter worktree directory and perform development
cd .worktrees/12-socks5-handshake

# 4. Once PR is merged into main, clean up worktree
cd ../..
git worktree remove .worktrees/12-socks5-handshake
git branch -d feat/12-socks5-handshake
```

### Safety Rules
- Exactly one active worktree per task or agent.
- Never attach multiple worktrees to the same branch.
- Clean up completed worktrees with `git worktree remove` rather than manual filesystem deletion.

## 5. Conventional Commits Specification

Commits must follow the Conventional Commits 1.0.0 specification:
```text
<type>(<scope>): <imperative summary>

[optional body explaining why and important technical trade-offs]

[optional footer referencing issue, e.g. Refs: #12 or Closes #12]
```

### Approved Types
- `feat`: New feature or capability.
- `fix`: Bug fix.
- `refactor`: Refactoring without behavior alteration.
- `perf`: Performance improvement.
- `test`: Adding or correcting tests.
- `docs`: Documentation only.
- `build`: Build system or external dependency modifications.
- `ci`: CI configuration and automation scripts.
- `chore`: Tooling, formatting, or project housekeeping.
- `revert`: Reverting an earlier commit.

### Approved Scopes
`core`, `proxy`, `socks5`, `http`, `rules`, `dns`, `windows`, `service`, `ui`, `driver`, `ci`, `docs`, `deps`.

### Quality Rules
- The summary must be concise, specific, imperative, and must not exceed 72 characters (aim for ≤50).
- Prohibited commit messages: generic phrases ("Update files", "Fix bug", "WIP"), agent narration, AI conversational filler, model prompts, or completion logs.
- Pre-commit checklist:
  1. Inspect `git status` and staged diff (`git diff --staged`).
  2. Verify no secrets, credentials, or transient files are staged.
  3. Run formatting, linting, and relevant tests locally.

## 6. Pull Request Policy

Every change enters `main` via a Pull Request.

### Structure
- **Summary:** 2–4 concise sentences stating the technical problem and the implemented solution.
- **Changes:** List of meaningful functional, test, or documentation additions.
- **Rationale:** Technical justification for the design choices and trade-offs.
- **Validation:** Actual test commands executed and results observed.
- **Risks:** Assessment of performance, security, or compatibility risks.
- **Documentation:** Changes made to ADRs, specs, or user documentation.
- **Issue:** `Closes #<id>` link to the corresponding issue.

## 7. Mandatory CI/CD Gates

Before any PR can be merged, automated GitHub Actions checks must succeed:
1. Conventional commit and PR title validation.
2. Rust formatting check (`cargo fmt --all -- --check`).
3. Rust clippy linting (`cargo clippy --workspace --all-targets --locked -- -D warnings`).
4. Rust test suite (`cargo test --workspace --locked`).
5. Windows x64 build validation.

## 8. Rollback and Hotfix Procedures

- If a regression escapes to `main`, submit an atomic `revert` PR referencing the offending PR.
- Never rewrite shared history on `main` to repair an issue.
