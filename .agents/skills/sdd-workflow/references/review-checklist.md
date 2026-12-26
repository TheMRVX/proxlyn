# Proxlyn Pre-Merge Review & Spec-Sync Checklist

1. **Scope Fidelity:** Every changed file maps to the scoped GitHub Issue and active plan; zero violations of `Non-Goals`.
2. **AC & Safety Coverage:** Every `P0` Acceptance Criterion (including Boundary/Error and Negative cases on critical modules) has a passing named test; `crates/proxlyn-core` retains `#![deny(unsafe_code)]`; all `unsafe`/FFI blocks carry explicit safety invariant comments.
3. **ADR & Spec Alignment:** No silent contradictions with accepted ADRs in `docs/architecture/adr/` or public RFC/WDK references.
4. **Quality & Security Gates:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, Gitleaks, `cargo-audit`/`cargo-deny`, and Docs CI (`markdownlint-cli2`, `lychee`) pass cleanly.
5. **Upward Spec-Sync:** `proxlyn-doc-maintainer` reconciled `CHANGELOG.md` (`## [Unreleased]`), `docs/engineering/MVP_TASK_PLAN.md`, `docs/architecture/overview.md`, `docs/specs/`, and `README.md`/`driver/README.md` in the same PR.
6. **Hygiene & Archival:** No `graphify-out/` files staged, no AI transcripts or internal tool names in public docs/commits/PR body, and any completed feature plan in `docs/plans/` is archived to `docs/archive/tracking/YYYY-MM-DD-<slug>.md`.
