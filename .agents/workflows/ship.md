---
description: Validate diff, run proxlyn-doc-maintainer upward spec-sync, and archive plan (Phase 6)
---

Activate the `sdd-workflow` skill and execute Phase 6 using `references/review-checklist.md`.

1. Audit the full branch diff (`git diff origin/main...HEAD`) against specs, Non-Goals, `P0` Acceptance Criteria, and accepted ADRs in `docs/architecture/adr/`.
2. Invoke the `proxlyn-doc-maintainer` skill to perform Upward Spec-Sync (`CHANGELOG.md`, `docs/engineering/MVP_TASK_PLAN.md`, `docs/architecture/overview.md`, `docs/specs/`, and `README.md`/`driver/README.md`) in the same PR.
3. Archive any completed feature plan from `docs/plans/` to `docs/archive/tracking/` and verify Cargo, Security, and Docs CI checks pass.
