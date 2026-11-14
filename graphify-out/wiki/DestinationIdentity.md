# DestinationIdentity

> God node · 39 connections · `crates/proxlyn-core/src/identity.rs`

**Community:** [Destination & Hostname Identity](Destination_&_Hostname_Identity.md)

## Connections by Relation

### contains
- identity.rs `EXTRACTED`

### imports_from
- rule.rs `EXTRACTED`
- lib.rs `EXTRACTED`

### method
- .new() `EXTRACTED`
- .with_resolution() `EXTRACTED`
- .from_ip_with_untrusted_candidate() `EXTRACTED`
- .from_client_declared() `EXTRACTED`
- .from_admin_configured() `EXTRACTED`
- .from_intentional_ip() `EXTRACTED`
- .from_ip_and_port() `EXTRACTED`
- .from_dns_correlated() `EXTRACTED`
- .from_intercepted_ip_missing_hostname() `EXTRACTED`
- .from_ip_with_candidate() `EXTRACTED`
- .from_socket_addr() `EXTRACTED`
- .from_correlated_domain() `EXTRACTED`
- .ip() `EXTRACTED`
- .trusted_hostname() `EXTRACTED`
- .fmt() `EXTRACTED`
- .from_explicit_domain() `EXTRACTED`
- .port() `EXTRACTED`
- .hostname_observation() `EXTRACTED`
- .candidate_hostname() `EXTRACTED`
- .resolution() `EXTRACTED`
- *…and 7 more `method` connection(s) not listed (lowest-degree first to go)*

### modeled_by
- ADR-0002 WFP Interception & Loop Prevention `EXTRACTED`

### references
- [HostnameObservation](HostnameObservation.md) `EXTRACTED`
- IpAddr `EXTRACTED`
- ConnectionContext `EXTRACTED`
- EndpointResolution `EXTRACTED`
- .from_legacy() `EXTRACTED`
- .evaluate_target() `EXTRACTED`
- .new() `EXTRACTED`
- .matches() `EXTRACTED`

---

*Part of the graphify knowledge wiki. See [index](index.md) to navigate.*