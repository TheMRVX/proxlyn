---
description: Execute a single task from the active plan in an isolated worktree (Phase 5)
---

Activate the `sdd-workflow` skill and execute Phase 5 for the single task specified.

1. Verify we are on an isolated feature branch / `.worktrees/<id>-<slug>` worktree (never `main`).
2. Load only `AGENTS.md`, the relevant spec/ADR section, applicable `.agents/rules/`, and the target task.
3. Implement the task and write/run its verification commands (`CARGO_BUILD_JOBS=2`, `fmt`, `clippy -D warnings`, `test --locked`) until green.
4. Check off `- [x]` in the active plan. Do NOT start the next task automatically.
