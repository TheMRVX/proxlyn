# Plan: DNS Observation & Synthetic IP Correlation (`TASK-M4-03`) — Completed Archive

- **Issue:** [`#80`](https://github.com/TheMRVX/proxlyn/issues/80)
- **Spec:** [dns-synthetic-ip-spec.md](../../specs/dns-synthetic-ip-spec.md)
- **Worktree / Branch:** `.worktrees/80-dns-synthetic-ip` (`feat/80-dns-synthetic-ip`)

## Completed Tasks

- [x] **T-01:** Add `docs/specs/dns-synthetic-ip-spec.md` with RFC 2544/1035 contracts, Mermaid flow diagram, and `AC-DNS-001`–`AC-DNS-012` table.
- [x] **T-02:** Implement `crates/proxlyn-router/src/dns_correlator.rs` (`is_synthetic_ip`, `DnsCorrelatorConfig`, `DnsCorrelatorError`, `SyntheticLookup`, `DnsCorrelator` with LRU+TTL eviction and injectable timestamps, compact RFC 1035 parser/responder, `DnsProxyServer` / `DnsProxyHandle`) plus Tier 1 unit tests (`AC-DNS-001`, `002`, `004`–`008`, `011`).
- [x] **T-03:** Export DNS types from `crates/proxlyn-router/src/lib.rs` and add `RouterError::UnresolvableSyntheticIp` + `resolve_direct_target` synthetic-IP guard in `crates/proxlyn-router/src/router.rs`.
- [x] **T-04:** Add Tier 2 loopback integration tests in `crates/proxlyn-router/tests/dns_integration.rs` (`AC-DNS-003`, `009`, `010`, `012`).
- [x] **D-01:** Synchronize `docs/architecture/overview.md`, `README.md`, `CHANGELOG.md`, and `docs/engineering/MVP_TASK_PLAN.md` (marking Milestone 4 complete).
