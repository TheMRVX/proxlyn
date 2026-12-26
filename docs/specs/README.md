---
title: "Proxlyn Feature Specifications"
status: approved
owner: "TheMRVX"
last_updated: 2026-12-26
related_specs: []
---

# Feature Specifications

This directory holds living product and technical specifications (`<feature>-product-spec.md` and `<feature>-technical-spec.md`) for medium-to-large features and milestones before implementation.

## Guidelines

- **Doc-First:** Before creating a new file here, inspect [Architecture Overview](../architecture/overview.md), [ADRs](../architecture/adr/), and the [MVP Task Plan](../engineering/MVP_TASK_PLAN.md) and prefer extending existing living documents over creating parallel ones.
- **Right-Sizing:** Small single-file bug fixes do not require a standalone spec file; use a scoped GitHub Issue with explicit Acceptance Criteria instead.
- **Separation of Concerns:** Keep enduring system behavior and interface contracts in `docs/specs/` and `docs/architecture/`. Keep ephemeral per-PR execution steps in `docs/plans/` and archive them to `docs/archive/tracking/` after merge.
- **Critical Modules:** Features touching `driver/`, `crates/proxlyn-windows/`, `crates/proxlyn-secrets/`, or core protocol/rule modules must include a `P0`/`P1` `AC-ID` table covering happy path, boundary/error, and negative conditions.
