# Proxlyn Standard Specification Templates

## 1. Document YAML Frontmatter (New Specs & ADRs)

```yaml
---
title: "<Document Title>"
status: draft # draft | in-review | approved | implemented | superseded
owner: "TheMRVX"
last_updated: YYYY-MM-DD
related_specs: []
---
```

## 2. Feature Product Spec (`docs/specs/<feature>-product-spec.md`)

```markdown
---
title: "<Feature Name> — Product Specification"
status: draft
owner: "TheMRVX"
last_updated: YYYY-MM-DD
related_specs: []
---

# <Feature Name> — Product Specification

## Context and Problem Statement

<Concrete evidence of the problem being solved and link to GitHub Issue / MVP milestone.>

## Goals

- <Measurable, observable outcome 1 (no implementation syntax)>
- <Measurable, observable outcome 2>

## Non-Goals

- <Explicitly out-of-scope behavior 1>
- <Explicitly out-of-scope behavior 2>

## User and Operator Journeys

1. <Step-by-step observable behavior>

## Acceptance Criteria

- <Testable, mechanical condition (use AC-ID table below for critical modules)>
```

## 3. Feature Technical Spec (`docs/specs/<feature>-technical-spec.md`)

```markdown
---
title: "<Feature Name> — Technical Specification"
status: draft
owner: "TheMRVX"
last_updated: YYYY-MM-DD
related_specs:
  - docs/specs/<feature>-product-spec.md
---

# <Feature Name> — Technical Specification

## 1. Overview and Context

Link to the product spec and `docs/architecture/overview.md` without duplicating requirements.

## 2. Goals, Constraints, and Non-Goals

- **Technical Goals:** Hard constraints, RFC/WDK compliance, latency/memory budgets.
- **Technical Non-Goals:** Explicitly excluded architectural work.

## 3. Architecture and C4 Diagrams

Embed Mermaid.js `C4Container` or `C4Component` diagrams and a crate/module ownership table (`New` vs `Existing`).

## 4. Interfaces, Wire Protocols, and ABI Contracts

Public Rust APIs, CLI flags, IPC messages, wire framing, `#[repr(C)]` structs (`shared_abi.h`), and explicit error enums.

## 5. Resource and Performance Budgets

Back-of-envelope estimates for memory footprint, allocation bounds, throughput, and worst-case latency.

## 6. Security and Threat Boundaries

Credential zeroization (`ProxySecret`), trust boundaries, fail-open vs fail-closed semantics, and privilege boundaries.

## 7. Alternatives Considered

Evaluate at least 2 genuine options with honest pros, cons, and decision rationale. Reference formal ADRs under `docs/architecture/adr/`.

## 8. Rollout, Compatibility, and Rollback

SemVer impact, backward compatibility, and rollback steps. Mark inapplicable sections `N/A — <1-line reason>`.
```

## 4. Critical Module AC-ID Table

Mandatory for `driver/**`, `crates/proxlyn-windows/**`, `crates/proxlyn-secrets/**`, and core protocol/routing modules.

```markdown
| AC-ID | Priority | Type | Condition (Given / When) | Expected Result (Observable) | Verification (Named Test) |
| --- | --- | --- | --- | --- | --- |
| AC-001 | P0 | Happy | Valid input / protocol sequence | Exact return value / wire frame / state | `cargo test -p <crate> <test_name>` |
| AC-002 | P0 | Boundary/Error | Null pointer / malformed frame / timeout | Specific typed error (no panic/UB) | `cargo test -p <crate> <test_name>` |
| AC-003 | P1 | Negative | Forbidden fallback or silent bypass | Forbidden behavior does not occur | `cargo test -p <crate> <test_name>` |
```

## 5. MADR v4.0.0 (`docs/architecture/adr/ADR-NNNN-<kebab-title>.md`)

Use sequential numbering following existing ADRs in `docs/architecture/adr/` (e.g., `ADR-0004-...`).

```markdown
---
status: proposed # proposed | rejected | accepted | deprecated | superseded by ADR-NNNN
date: YYYY-MM-DD
---

# ADR-NNNN: <Short title: problem solved and solution chosen>

## Context and Problem Statement

<2–3 sentences describing the problem, constraints, and cited public RFC/WDK specifications.>

## Decision Drivers

- <Driver 1>
- <Driver 2>

## Considered Options

- <Option 1>
- <Option 2>

## Decision Outcome

Chosen option: "<Option 1>", because <explicit justification>.

### Consequences

- Good, because <positive outcome>
- Bad, because <trade-off or accepted debt>

### Confirmation

<How compliance is verified: unit/integration tests, clippy/ABI assertions, or code review.>

## Pros and Cons of the Options

### <Option 1>

- Good, because ...
- Bad, because ...

### <Option 2>

- Good, because ...
- Bad, because ...
```

## 6. Feature Execution Plan (`docs/plans/<feature>-plan.md`)

```markdown
# Plan: <Feature Name>

- **Issue:** `#<issue-id>`
- **Specs / ADRs:** `docs/specs/<feature>-technical-spec.md`, `docs/architecture/adr/ADR-NNNN-...`
- **Worktree / Branch:** `.worktrees/<issue-id>-<slug>` (`<type>/<issue-id>-<slug>`)

## Wave 1 (Must Have)

- [ ] **T-01: <Actionable single-session title>**
  - **Priority:** Must
  - **Files:** `crates/<crate>/src/<file>.rs`
  - **Scope:** Concrete behavior to implement (reference `AC-001..`).
  - **Verify:** `CARGO_BUILD_JOBS=2 cargo test -p <crate> --locked && CARGO_BUILD_JOBS=2 cargo clippy -p <crate> --all-targets --locked -- -D warnings`

## Documentation Tasks

- [ ] **D-01:** Run `proxlyn-doc-maintainer` to update `CHANGELOG.md`, `docs/engineering/MVP_TASK_PLAN.md`, and affected docs.
```
