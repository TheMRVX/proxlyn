---
name: sdd-workflow
description: >
  Spec-Driven Development (SDD) workflow tailored to Proxlyn for specifying,
  clarifying, designing, planning, implementing, and validating software changes
  using Docs-as-Code, MADR v4.0.0 ADRs, and Mermaid C4 diagrams. Use when
  designing a milestone or feature, writing specs/ADRs/plans, or executing
  multi-step coding tasks.
---

# Proxlyn Spec-Driven Development Workflow

Treat living specifications and architecture records in `docs/` as the Single Source of Truth and code as a downstream artifact. Keep enduring system behavior (`docs/specs/`, `docs/architecture/`) strictly separate from ephemeral execution plans (`docs/plans/`).

## Step 0: Right-Sizing (Choose Track First)

- **Small fix (1 file / clear bug):** Skip Phases 1–4. Create/reference a scoped GitHub Issue, then go straight to Phase 5 (Implement) -> Phase 6 (Validate & Ship).
- **Medium feature (multi-module change):** Run Doc-First Check -> Compact Specify (`EXTEND` existing spec or GitHub Issue ACs) -> Tasks -> Implement -> Validate & Upward Spec-Sync.
- **Major milestone or subsystem (e.g., WFP redirection, loopback router, Windows service, DNS resolver, UI):** Run all phases (0 to 6) with explicit owner approval between phases.

## Gated 7-Phase Lifecycle

### Phase 0: Constitution (Baseline Check)

- Confirm root `AGENTS.md` reflects current crates, exact Cargo verification commands, and 3-tier boundaries.
- Confirm `.agents/rules/graphify.md`, `semver-tagging.md`, and `critical-modules.md` are active.

### Phase 1: Doc-First Check & Specify (Read-only dialog -> Spec)

- **Mandatory:** Read `references/doc-first.md` and run the 5-question checklist before creating any new document. Bias toward `EXTEND` in place (`docs/architecture/overview.md`, `docs/engineering/MVP_TASK_PLAN.md`, existing `docs/specs/`) over creating parallel files.
- For major milestones/features, draft or extend `docs/specs/<feature>-product-spec.md` using `references/templates.md`: observable behavior, user/operator flows, testable Acceptance Criteria, and explicit **Non-Goals** (without implementation syntax).
- **Gate:** Wait for owner approval of scope and Non-Goals.

### Phase 2: Clarify (Audit against codebase)

- Query local `graphify-out/graph.json` (when present) and inspect affected crates, `driver/ProxlynDrv/`, and `docs/architecture/adr/ADR-*.md`.
- Infer everything deterministically possible and state explicit assumptions.
- Ask ONLY material questions covering ambiguities, edge cases, non-happy paths, Windows security/threat boundaries, and dependency conflicts.
- **Gate:** Zero blocking open questions remain.

### Phase 3: Technical Design & ADRs

- Draft or extend `docs/specs/<feature>-technical-spec.md` (and update `docs/architecture/overview.md` when system topology changes) using `references/templates.md`.
- Ground all protocol and OS designs in official public specifications (RFC 1928/1929, RFC 9110/9112, Microsoft WDK/WFP docs).
- Use **Mermaid.js C4 diagrams** embedded in Markdown for architecture views (no binary-only diagrams).
- Evaluate at least 2 genuine alternatives for every real architectural choice (or explicitly state why none exists).
- Record each significant decision as an immutable **MADR v4.0.0** file in `docs/architecture/adr/ADR-NNNN-<kebab-title>.md` (next sequential number after existing ADRs).
- **Trigger rule for `AC-ID` table:** Mandatory whenever the change touches `driver/**`, `crates/proxlyn-windows/**`, `crates/proxlyn-secrets/**`, core protocol/rule modules, `unsafe` code, or security boundaries.
- **Gate:** Owner approves technical design, contracts, and ADRs.

### Phase 4: Task Decomposition (`PLAN.md` & GitHub Issues)

- Map approved design work to `docs/engineering/MVP_TASK_PLAN.md` and create a focused execution plan in `docs/plans/<feature>-plan.md` (plus scoped GitHub Issues) using INVEST work units and MoSCoW tags (`Must`/`Should`/`Could`/`Won't`).
- Each task must fit in a single clean context window and specify: `- [ ]` checkbox, exact file paths, `AC-ID` references, and exact Cargo/driver verification commands.
- Include explicit documentation tasks (affected files + audience) rather than a vague "update docs" item.
- **Gate:** Owner approves the plan.

### Phase 5: Isolated Task-by-Task Implementation

- Work in an isolated git worktree under `.worktrees/<issue-id>-<slug>` on branch `<type>/<issue-id>-<slug>` from `origin/main` (per `docs/engineering/GIT_STRATEGY.md`).
- Execute **one task per clean session** with only `AGENTS.md`, the relevant spec/ADR section, and the target task loaded.
- Write or update Tier 1/Tier 2 tests from the Acceptance Criteria (covering happy, boundary/error, and negative cases), run `CARGO_BUILD_JOBS=2` verification commands until green, and mark `- [x]` in the active plan.
- **Spec-Sync Rule:** If requirements change mid-implementation, pause coding, update the spec/ADR first, then re-sync the plan and code.
- **Post-Compaction Rule:** If context compaction occurs, immediately re-read `AGENTS.md` and the active task block before editing more files.

### Phase 6: Validate, Upward Spec-Sync & Ship

- Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, and Docs CI checks.
- Run `references/review-checklist.md` in a fresh review pass comparing the git diff strictly against Acceptance Criteria, Non-Goals, and ADRs.
- **Upward Spec-Sync (Mandatory before merge):** Route documentation updates (`CHANGELOG.md`, `README.md`, `docs/architecture/overview.md`, `docs/specs/`, `docs/engineering/MVP_TASK_PLAN.md`) through the `proxlyn-doc-maintainer` skill in the same PR.
- Archive completed feature plans from `docs/plans/` to `docs/archive/tracking/YYYY-MM-DD-<slug>.md`, open a PR using `.github/PULL_REQUEST_TEMPLATE.md` (`Closes #<id>`), and squash-merge only after `CI`, `Security`, and `Docs CI` are green.
