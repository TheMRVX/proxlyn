# Proxlyn Multi-Agent & Documentation Subagent Playbook

This playbook defines how autonomous subagents, `swarm` workers, `teamwork` agents, and `google-antigravity-sdk` pipelines collaborate safely on **Proxlyn** from Milestone 3 through MVP v1.0.

---

## 1. Agent Roles and Strict Boundaries

| Role Name | Type / Mode | Workspace Mode | Exclusive Ownership | Must Not Touch |
| :--- | :--- | :--- | :--- | :--- |
| **`coordinator`** | Orchestrator | `inherit` | Issue triage, wave scheduling, PR review/merge, worktree cleanup | Direct feature coding while workers run |
| **`rust-implementer`** | Code Author | `share` / `.worktrees/<id>` | Scoped Rust crates (`crates/proxlyn-*`) assigned by task ID | Unassigned crates, driver C code, `CHANGELOG.md` |
| **`driver-engineer`** | Kernel Author | `share` / `.worktrees/<id>` | `driver/ProxlynDrv/` (KMDF C/INF) and local test-signing checklists | `crates/proxlyn-core`, CI workflow unsafe changes |
| **`qa-verifier`** | Test & Audit | `inherit` (read-only checks) | Running `cargo fmt`, `cargo clippy`, `cargo test`, diff & security audit | Editing production source files directly |
| **`doc-maintainer`** | Documentation Subagent | `inherit` or task `.worktrees/<id>` | `CHANGELOG.md`, `README.md`, `SECURITY.md`, `docs/**`, `graphify-out/` | `.rs`, `.c`, `.h`, `.inf`, `Cargo.toml`, `Cargo.lock`, `.github/workflows/` |

---

## 2. Dedicated Documentation Subagent (`doc-maintainer`)

Proxlyn enforces continuous documentation (`AGENTS.md` Section 3). Rather than overloading code-authoring subagents with changelog formatting, ADR synchronization, and Graphify updates, every task hands off to the dedicated **`doc-maintainer`** subagent before PR creation.

### 2.1. Workspace Skill
The agent contract is persisted at [`.agents/skills/proxlyn-doc-maintainer/SKILL.md`](../../.agents/skills/proxlyn-doc-maintainer/SKILL.md) and automatically discovered by Antigravity.

### 2.2. Invoking via Native Subagent (`define_subagent` / `invoke_subagent`)
```text
define_subagent:
  Name: "doc-maintainer"
  Description: "Synchronizes Proxlyn CHANGELOG, ADRs, research matrices, README, MVP task status, and Graphify knowledge graph for a completed task."
  EnableWriteTools: true
  EnableMCPTools: false
  SystemPrompt: "Follow .agents/skills/proxlyn-doc-maintainer/SKILL.md and AGENTS.md strictly. Never edit source code (.rs/.c/.h) or Cargo manifests. Verify every file path, symbol, and test result before writing. Update graphify-out/ via Graphify CLI after documentation edits."
```

### 2.3. Invoking via Native `swarm` Worker
When executing parallel waves via `/swarm`, spawn one dedicated `docs` worker on the board:
```text
swarm{
  action: "add",
  name: "docs",
  workspace: "inherit",
  brief: "You are Proxlyn's dedicated Documentation Maintainer. Load .agents/skills/proxlyn-doc-maintainer/SKILL.md and follow it. Whenever an author posts [ready-for-docs] with a worktree path and issue ID, inspect its diff, update CHANGELOG.md, ADRs, PROXIFIER_FEATURE_MATRIX.md, MVP_TASK_PLAN.md, and run Graphify update inside that worktree, then @mention @qa-verifier or @coordinator."
}
```

### 2.4. Automating with `google-antigravity-sdk` (Python)
For unattended overnight pipelines using `/google-antigravity-sdk`, configure a dedicated documentation agent with restricted write paths matching `.agents/skills/proxlyn-doc-maintainer/SKILL.md` (`docs/**`, `CHANGELOG.md`, `README.md`, `SECURITY.md`, `graphify-out/**`) and wire it as the post-implementation stage before `gh pr create`.

---

## 3. Standard Skill Toolchain per Lifecycle Stage

| Lifecycle Stage | Required Skills & Tools | Responsibility |
| :--- | :--- | :--- |
| **1. Discovery & Mapping** | `graphify`, `context7-mcp` | Query `graphify-out/` for impact radius; fetch current Tokio/Win32/WDK docs via Context7 instead of guessing APIs. |
| **2. Issue & Worktree Setup** | `github`, `using-git-worktrees` | Create/claim scoped GitHub Issue (`#id`), create isolated worktree `.worktrees/<id>-<slug>` from `origin/main`. |
| **3. Parallel Orchestration** | `swarm`, `teamwork`, `google-antigravity-sdk` | Execute non-colliding tasks from the same Wave in `MVP_TASK_PLAN.md` concurrently with strict file ownership. |
| **4. Commit & Changelog** | `conventional-commit-gen`, `changelog-generator`, `git-workflow-and-versioning` | Atomic commits adhering to Conventional Commits 1.0.0 (`<=72` chars summary) and Keep a Changelog `[Unreleased]` entries. |
| **5. Documentation & Graph** | `proxlyn-doc-maintainer`, `graphify` | Synchronize docs/ADRs/task status and update `graphify-out/`. |
| **6. CI, Review & Merge** | `ci-cd-and-automation`, `coderabbit-config`, `github` | Pass local `fmt`/`clippy`/`test`, open PR (`Closes #<id>`), configure/validate `.coderabbit.yaml` when CodeRabbit CLI is initialized (not yet configured in this repo), wait for GitHub Actions green, squash merge, and clean up worktree. |

---

## 4. Mandatory Handoff Pipeline per Atomic Task

```text
[Task Assigned from MVP_TASK_PLAN.md]
        │
        ▼
[1. rust-implementer / driver-engineer]
  - Creates .worktrees/<id>-<slug> from origin/main
  - Queries graphify-out/ & context7-mcp
  - Implements code + unit/integration tests
  - Runs cargo fmt / clippy / test locally
        │
        ▼
[2. doc-maintainer Subagent]
  - Inspects worktree diff & test output
  - Updates CHANGELOG.md, ADRs, README, PROXIFIER_FEATURE_MATRIX.md, MVP_TASK_PLAN.md
  - Updates graphify-out/ knowledge graph
        │
        ▼
[3. qa-verifier Subagent]
  - Audits diff against AGENTS.md & TESTING.md (zero unsafe leaks, zero secret leaks)
  - Re-runs full local verification suite
        │
        ▼
[4. coordinator]
  - Commits / pushes branch, opens PR (Closes #<id>)
  - Watches GitHub Actions CI + CodeRabbit checks (when configured)
  - Squash-merges PR, pulls main, removes worktree
```
