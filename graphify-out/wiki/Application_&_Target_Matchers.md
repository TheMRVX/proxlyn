# Application & Target Matchers

> 23 nodes · cohesion 0.11

## Key Concepts

- **ApplicationIdentity** (13 connections) — `crates/proxlyn-core/src/identity.rs`
- **TargetMatcher** (11 connections) — `crates/proxlyn-core/src/rule.rs`
- **ConnectionContext** (8 connections) — `crates/proxlyn-core/src/rule.rs`
- **MatchOutcome** (7 connections) — `crates/proxlyn-core/src/rule.rs`
- **.evaluate_target()** (7 connections) — `crates/proxlyn-core/src/rule.rs`
- **.evaluate_context()** (6 connections) — `crates/proxlyn-core/src/rule.rs`
- **normalize_windows_path()** (5 connections) — `crates/proxlyn-core/src/identity.rs`
- **.matches()** (4 connections) — `crates/proxlyn-core/src/rule.rs`
- **.from_path()** (3 connections) — `crates/proxlyn-core/src/identity.rs`
- **.matches()** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **.matches()** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **.matches_path()** (2 connections) — `crates/proxlyn-core/src/identity.rs`
- **test_application_identity_windows_normalization()** (2 connections) — `crates/proxlyn-core/src/identity.rs`
- **.binary_name()** (1 connections) — `crates/proxlyn-core/src/identity.rs`
- **.from_binary_name()** (1 connections) — `crates/proxlyn-core/src/identity.rs`
- **.from_process()** (1 connections) — `crates/proxlyn-core/src/identity.rs`
- **.matches_binary_name()** (1 connections) — `crates/proxlyn-core/src/identity.rs`
- **.normalized_path()** (1 connections) — `crates/proxlyn-core/src/identity.rs`
- **.process_id()** (1 connections) — `crates/proxlyn-core/src/identity.rs`
- **Indeterminate** (1 connections) — `crates/proxlyn-core/src/rule.rs`
- **Match** (1 connections) — `crates/proxlyn-core/src/rule.rs`
- **NoMatch** (1 connections) — `crates/proxlyn-core/src/rule.rs`
- **Any** (1 connections) — `crates/proxlyn-core/src/rule.rs`

## Relationships

- [Rule Engine & Routing Policy](Rule_Engine_&_Routing_Policy.md) (10 shared connections)
- [Cluster 3](Cluster_3.md) (8 shared connections)
- [Destination & Hostname Identity](Destination_&_Hostname_Identity.md) (6 shared connections)
- [Domain & Port Validation](Domain_&_Port_Validation.md) (4 shared connections)

## Source Files

- `crates/proxlyn-core/src/identity.rs`
- `crates/proxlyn-core/src/rule.rs`

## Audit Trail

- EXTRACTED: 55 (98%)
- INFERRED: 1 (2%)
- AMBIGUOUS: 0 (0%)

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*