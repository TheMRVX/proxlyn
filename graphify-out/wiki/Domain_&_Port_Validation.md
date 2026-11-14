# Domain & Port Validation

> 27 nodes · cohesion 0.11

## Key Concepts

- **DomainPattern** (12 connections) — `crates/proxlyn-core/src/rule.rs`
- **IpNetworkMatcher** (12 connections) — `crates/proxlyn-core/src/rule.rs`
- **test_direct_matcher_validation_bypasses_caught()** (10 connections) — `crates/proxlyn-core/src/rule.rs`
- **.parse()** (8 connections) — `crates/proxlyn-core/src/rule.rs`
- **.parse_with_apex_policy()** (8 connections) — `crates/proxlyn-core/src/rule.rs`
- **.validate_domain_chars()** (6 connections) — `crates/proxlyn-core/src/rule.rs`
- **.parse_cidr()** (6 connections) — `crates/proxlyn-core/src/rule.rs`
- **WildcardApexPolicy** (6 connections) — `crates/proxlyn-core/src/rule.rs`
- **Ipv6Addr** (5 connections)
- **.validate()** (4 connections) — `crates/proxlyn-core/src/rule.rs`
- **InvalidDomainPattern** (4 connections) — `crates/proxlyn-core/src/rule.rs`
- **Exact** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **Ipv4Net** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **Ipv6Net** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **.validate()** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **IpAddr** (3 connections)
- **InvalidCidr** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **Domain** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **test_wildcard_apex_domain_semantics()** (3 connections) — `crates/proxlyn-core/src/rule.rs`
- **.contains()** (2 connections) — `crates/proxlyn-core/src/rule.rs`
- **Ip** (2 connections) — `crates/proxlyn-core/src/rule.rs`
- **Any** (1 connections) — `crates/proxlyn-core/src/rule.rs`
- **.matches()** (1 connections) — `crates/proxlyn-core/src/rule.rs`
- **Wildcard** (1 connections) — `crates/proxlyn-core/src/rule.rs`
- **Exact** (1 connections) — `crates/proxlyn-core/src/rule.rs`
- *... and 2 more nodes in this community*

## Relationships

- [Rule Engine & Routing Policy](Rule_Engine_&_Routing_Policy.md) (14 shared connections)
- [Cluster 3](Cluster_3.md) (13 shared connections)
- [Application & Target Matchers](Application_&_Target_Matchers.md) (4 shared connections)
- [Address & Error Tests](Address_&_Error_Tests.md) (2 shared connections)
- [Destination & Hostname Identity](Destination_&_Hostname_Identity.md) (1 shared connections)
- [SOCKS5 Wire Constants](SOCKS5_Wire_Constants.md) (1 shared connections)

## Source Files

- `crates/proxlyn-core/src/rule.rs`

## Audit Trail

- EXTRACTED: 75 (100%)
- INFERRED: 0 (0%)
- AMBIGUOUS: 0 (0%)

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*