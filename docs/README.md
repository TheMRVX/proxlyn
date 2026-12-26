# Proxlyn Documentation

This directory contains the technical and engineering documentation for Proxlyn.

## Contents

- **[Architecture](architecture/)**
  - [System Overview](architecture/overview.md): Component breakdown, data flow, and runtime boundaries.
  - [Architecture Decision Records (ADRs)](architecture/adr/): Immutable records of significant architectural and technical decisions (MADR v4.0.0 for new ADRs).
- **[Feature Specifications](specs/README.md)**
  - Living product and technical specifications (`<feature>-product-spec.md`, `<feature>-technical-spec.md`) for medium and large milestones.
- **[Engineering Policies](engineering/)**
  - [MVP Task Plan](engineering/MVP_TASK_PLAN.md): Dependency-ordered task breakdown through `v1.0.0`.
  - [Git Strategy](engineering/GIT_STRATEGY.md): Branching, commits, worktrees, and repository governance.
  - [Development Workflow](engineering/DEVELOPMENT_WORKFLOW.md): Spec-driven pre-implementation gates and issue-to-merge lifecycle.
  - [CI/CD Pipeline](engineering/CI_CD.md): GitHub Actions quality, security, documentation, and release automation.
  - [Testing Policy](engineering/TESTING.md): Testing tiers, deterministic mocks, and verification matrices.
  - [Release Process](engineering/RELEASE_PROCESS.md): Semantic Versioning 2.0.0, tagging, and automated artifact provenance.
- **Execution Plans & Archive**
  - `docs/plans/`: Active single-feature execution plans decomposed into reviewable work units.
  - `docs/archive/tracking/`: Archived execution plans from merged features.
