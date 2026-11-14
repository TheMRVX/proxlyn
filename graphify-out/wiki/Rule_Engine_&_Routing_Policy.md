# Rule Engine & Routing Policy

> 51 nodes · cohesion 0.07

## Key Concepts

- **lib.rs** (34 connections) — `crates/proxlyn-core/src/lib.rs`
- **RuleValidationError** (30 connections) — `crates/proxlyn-core/src/rule.rs`
- **RuleEngine** (18 connections) — `crates/proxlyn-core/src/rule.rs`
- **RoutingPolicy** (14 connections) — `crates/proxlyn-core/src/rule.rs`
- **ProxyRegistry** (13 connections) — `crates/proxlyn-core/src/rule.rs`
- **Rule** (13 connections) — `crates/proxlyn-core/src/rule.rs`
- **.validate()** (11 connections) — `crates/proxlyn-core/src/rule.rs`
- **ApplicationMatcher** (8 connections) — `crates/proxlyn-core/src/rule.rs`
- **PortMatcher** (8 connections) — `crates/proxlyn-core/src/rule.rs`
- **ProxyFailureError** (7 connections) — `crates/proxlyn-core/src/rule.rs`
- **.decide_proxy_failure()** (7 connections) — `crates/proxlyn-core/src/rule.rs`
- **UnknownDestinationPolicy** (7 connections) — `crates/proxlyn-core/src/rule.rs`
- **ProxyFailurePolicy** (6 connections) — `crates/proxlyn-core/src/rule.rs`
- **.contains()** (6 connections) — `crates/proxlyn-core/src/rule.rs`
- **.validate()** (6 connections) — `crates/proxlyn-core/src/rule.rs`
- **Single** (5 connections) — `crates/proxlyn-core/src/rule.rs`
- **.with_registry_and_policy()** (5 connections) — `crates/proxlyn-core/src/rule.rs`
- **.deregister_proxy()** (4 connections) — `crates/proxlyn-core/src/rule.rs`
- **.set_policy()** (4 connections) — `crates/proxlyn-core/src/rule.rs`
- **.set_rules()** (4 connections) — `crates/proxlyn-core/src/rule.rs`
- **.validate()** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **Range** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **.remove()** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **.validate_configuration()** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **.validate()** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- *... and 26 more nodes in this community*

## Relationships

- [Cluster 3](Cluster_3.md) (33 shared connections)
- [Domain & Port Validation](Domain_&_Port_Validation.md) (14 shared connections)
- [Application & Target Matchers](Application_&_Target_Matchers.md) (10 shared connections)
- [ProxyConfig & ProxySecret](ProxyConfig_&_ProxySecret.md) (8 shared connections)
- [Destination & Hostname Identity](Destination_&_Hostname_Identity.md) (6 shared connections)
- [Address & Error Tests](Address_&_Error_Tests.md) (2 shared connections)
- [TargetAddr Parsing](TargetAddr_Parsing.md) (1 shared connections)
- [ProxyClient Trait](ProxyClient_Trait.md) (1 shared connections)
- [Architecture & Governance Docs](Architecture_&_Governance_Docs.md) (1 shared connections)

## Source Files

- `crates/proxlyn-core/src/lib.rs`
- `crates/proxlyn-core/src/rule.rs`

## Audit Trail

- EXTRACTED: 168 (99%)
- INFERRED: 1 (1%)
- AMBIGUOUS: 0 (0%)

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*