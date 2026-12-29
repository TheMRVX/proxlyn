---
title: "DNS Observation & Synthetic IP Correlation — Specification"
status: implemented
owner: "TheMRVX"
last_updated: 2026-12-29
related_specs:
  - docs/specs/loopback-router-product-spec.md
  - docs/specs/loopback-router-technical-spec.md
---

# DNS Observation & Synthetic IP Correlation — Specification

## 1. Context and Problem Statement

Under transparent WFP redirection (`ALE_CONNECT_REDIRECT`), the Windows kernel callout sees only destination IP addresses and ports. Domain-based routing rules require correlating outbound IP flows back to the hostname requested by the application without relying on untrusted passive caches or reverse PTR lookups.

This specification defines `TASK-M4-03` from the [MVP Task Plan](../engineering/MVP_TASK_PLAN.md) (tracked in [Issue #80](https://github.com/TheMRVX/proxlyn/issues/80)), building directly on the `DestinationResolver` seam defined in the [Local Loopback Router — Technical Specification](loopback-router-technical-spec.md) and aligned with [ADR-0002](../architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md).

## 2. Goals and Non-Goals

- **Goals:**
  - Deterministically allocate synthetic carrier IPv4 addresses from the RFC 2544 benchmarking range (`198.18.0.0/15`, usable host range `198.18.0.1`–`198.19.255.254`) with bounded LRU and TTL eviction.
  - Implement `DestinationResolver` on `DnsCorrelator` producing `DestinationIdentity::from_dns_correlated` (`HostnameProvenance::DnsProxySynthetic`, `HostnameConfidence::Correlated`) for active synthetic IPs, `EndpointResolution::MissingHostname` for expired or unknown synthetic IPs, and pass-through for non-synthetic IPs.
  - Provide a compact `#![deny(unsafe_code)]` RFC 1035 DNS wire parser/responder (`A` -> synthetic IPv4, `AAAA` -> `NOERROR` empty answer) and async loopback UDP `DnsProxyServer` with graceful shutdown.
  - Guard `LoopbackRouter`'s `Direct` and `BypassDirect` paths so the router never dials a synthetic `198.18.0.0/15` address directly.
  - Pass `TargetAddr::Domain` to upstream SOCKS5 and HTTP CONNECT proxies on correlated domain rules to avoid local DNS leakage.
  - Add zero external dependencies to `Cargo.toml` / `Cargo.lock` and keep `crates/proxlyn-core/`, `crates/proxlyn-cli/`, and `driver/` untouched.
- **Non-Goals:**
  - Upstream DNS-over-HTTPS (DoH) or DNS-over-TLS (DoT) forwarding resolvers.
  - Reconfiguring Windows network adapter DNS settings.
  - Kernel driver modifications (`driver/ProxlynDrv/`, `TASK-M5-02`).

## 3. Architecture

```mermaid
flowchart LR
    App["Local App"] -->|"UDP DNS A/AAAA Query"| DnsSrv["DnsProxyServer (127.0.0.1 UDP)"]
    DnsSrv -->|"allocate_at(domain)"| Corr["DnsCorrelator (198.18.0.0/15 LRU+TTL)"]
    DnsSrv -->|"Synthetic 198.18.x.x"| App
    App -->|"TCP Connect 198.18.x.x:443"| Router["LoopbackRouter"]
    Router -->|"DestinationResolver::resolve"| Corr
    Corr -->|"DnsProxySynthetic / MissingHostname"| Router
    Router -->|"Evaluate rules"| Engine["RuleEngine"]
    Router -->|"TargetAddr::Domain"| Proxy["SOCKS5 / HTTP CONNECT Proxy"]
```

## 4. Public Rust Contracts

- `SYNTHETIC_PREFIX_BASE: u32 = 0xC612_0000` (`198.18.0.0`)
- `SYNTHETIC_PREFIX_MASK: u32 = 0xFFFE_0000` (`/15`)
- `MAX_SYNTHETIC_HOSTS: usize = 131_070` (`198.18.0.1`..=`198.19.255.254`)
- `is_synthetic_ip(ip: IpAddr) -> bool`
- `DnsCorrelatorConfig { max_entries: usize, ttl: Duration }` (defaults: `4096`, `300s`; validated against zero/oversized bounds)
- `DnsCorrelatorError` (`InvalidConfig`, `InvalidDomain`, `PoolExhausted`, `MalformedPacket`, `Io`, `LockPoisoned`)
- `SyntheticLookup` (`NotSynthetic`, `Active(String)`, `ExpiredOrUnknown`)
- `DnsCorrelator` (thread-safe `Arc<Mutex<_>>`, `Clone`, implements `DestinationResolver`; exposes `new`, `with_defaults`, `allocate`, `allocate_at`, `lookup_ip`, `lookup_ip_at`, `resolve_at`, `evict_expired_at`, `handle_dns_query`, `handle_dns_query_at`, `len`, `is_empty`)
- `DnsProxyServer` / `DnsProxyHandle` (`bind`, `local_addr`, `serve`, `spawn`, `shutdown`, `join`)
- `RouterError::UnresolvableSyntheticIp(SocketAddr)`

## 5. RFC 1035 Wire Handling

- Accepts UDP queries between 12 and 4096 bytes with `QR = 0`, `OPCODE = 0`, and `QDCOUNT = 1`.
- Rejects truncated packets, compression pointers in the question section, label lengths `> 63`, and total domain lengths `> 255` with `DnsCorrelatorError::MalformedPacket`.
- `QTYPE = A` (`1`), `QCLASS = IN` (`1`): allocates a synthetic IPv4 and responds with `QR = 1, AA = 1, RA = 1, RCODE = 0, ANCOUNT = 1`, compression pointer `0xC00C`, configured TTL, and 4-byte IPv4 `RDATA`.
- `QTYPE = AAAA` (`28`) or other non-`A` `IN` queries: responds with `NOERROR` and `ANCOUNT = 0` to allow clean IPv4 fallback.
- Non-`IN` `QCLASS` queries: responds with `RCODE = 4` (`NOTIMP`) and `ANCOUNT = 0`.

## 6. Security Invariants

- **No silent leak on expired synthetic IPs:** When a flow arrives targeting an expired or unknown `198.18.0.0/15` address, `DnsCorrelator::resolve_at` returns `EndpointResolution::MissingHostname`. Under `UnknownDestinationPolicy::FailClosed`, domain rules evaluate to `Block`.
- **Never dial synthetic range directly:** `LoopbackRouter` refuses to open an outbound TCP socket directly to `198.18.0.0/15`. When a `Direct` or `BypassDirect` flow carries a synthetic IP with a trusted hostname, the router resolves a real non-synthetic address; otherwise it fails closed with `RouterError::UnresolvableSyntheticIp`.
- **Input validation reuse:** Domain normalization and character validation delegate strictly to `proxlyn_core::HostnameObservation::new_dns_correlated`.
- **Memory safety:** All DNS parsing and server logic live under `#![deny(unsafe_code)]`.

## 7. Acceptance Criteria (`AC-ID` Table)

| AC-ID | Priority | Type | Condition (Given / When) | Expected Result (Observable) | Verification (Named Test) |
| --- | --- | --- | --- | --- | --- |
| AC-DNS-001 | P0 | Happy | Allocate same domain (mixed case / trailing dot) and distinct domains | Same synthetic `198.18.x.x` returned idempotently; distinct domains receive distinct usable IPs | `cargo test -p proxlyn-router test_synthetic_ip_allocation_range_and_idempotency` |
| AC-DNS-002 | P0 | Happy | Resolve active synthetic IP via `DnsCorrelator::resolve_at` | Produces `DestinationIdentity` with `HostnameProvenance::DnsProxySynthetic` and `HostnameConfidence::Correlated` | `cargo test -p proxlyn-router test_destination_identity_correlation_and_provenance` |
| AC-DNS-003 | P0 | Happy | Real UDP RFC 1035 `A` query sent to `DnsProxyServer`, then redirected flow sent to `LoopbackRouter` | Upstream SOCKS5 and HTTP CONNECT mock proxies receive `TargetAddr::Domain` and relay traffic | `cargo test -p proxlyn-router --test dns_integration test_dns_proxy_synthetic_ip_end_to_end_socks5_and_http_connect` |
| AC-DNS-004 | P0 | Happy | RFC 1035 `AAAA` query sent for domain | Responds with `NOERROR` (`RCODE=0`) and `ANCOUNT=0` | `cargo test -p proxlyn-router test_rfc1035_aaaa_query_returns_noerror_empty` |
| AC-DNS-005 | P0 | Boundary/Error | Injectable clock advances past TTL | `lookup_ip_at` returns `ExpiredOrUnknown`, evicts mapping, and `resolve_at` yields `MissingHostname` | `cargo test -p proxlyn-router test_synthetic_ip_ttl_expiry_deterministic` |
| AC-DNS-006 | P0 | Boundary/Error | Allocator reaches `max_entries` after lookup refreshes older entry | Least-recently-used entry is evicted; recently looked-up entry remains active | `cargo test -p proxlyn-router test_synthetic_ip_lru_eviction_respects_recent_lookup` |
| AC-DNS-007 | P0 | Boundary/Error | Invalid domain or malformed/truncated/compressed DNS question packet | Returns typed `InvalidDomain` or `MalformedPacket` error with no panic | `cargo test -p proxlyn-router test_invalid_domains_and_malformed_dns_packets_rejected` |
| AC-DNS-008 | P1 | Happy | Non-synthetic IP (e.g. `203.0.113.10`) passed to `resolve_at` | Passes through unchanged as `EndpointResolution::IntentionalIp` | `cargo test -p proxlyn-router test_non_synthetic_ip_passes_through_as_intentional` |
| AC-DNS-009 | P0 | Negative | Unknown/expired `198.18.0.99:443` hits domain rule with `UnknownDestinationPolicy::FailClosed` | Inbound socket closed immediately; zero outbound connects | `cargo test -p proxlyn-router --test dns_integration test_expired_synthetic_ip_domain_rule_fails_closed` |
| AC-DNS-010 | P0 | Negative | Unknown/expired `198.18.0.99:443` hits `RuleAction::Direct` | Fails closed with zero outbound TCP dials to `198.18.0.0/15` | `cargo test -p proxlyn-router --test dns_integration test_expired_synthetic_ip_direct_rule_never_dials_synthetic_range` |
| AC-DNS-011 | P1 | Boundary/Error | `DnsCorrelatorConfig` with `max_entries = 0`, `> MAX_SYNTHETIC_HOSTS`, or `ttl = 0` | Returns `DnsCorrelatorError::InvalidConfig` | `cargo test -p proxlyn-router test_invalid_correlator_config_rejected` |
| AC-DNS-012 | P1 | Happy | `DnsProxyServer::spawn()` receives `shutdown()` | Accept task exits cleanly within timeout | `cargo test -p proxlyn-router --test dns_integration test_dns_proxy_server_graceful_shutdown` |
