# Graph Report - 35-mvp-plan-and-graphify  (2026-11-15)

## Corpus Check
- Corpus is ~28,319 words - fits in a single context window. You may not need a graph.

## Summary
- 427 nodes · 857 edges · 21 communities (17 shown, 4 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS · INFERRED: 2 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Destination & Hostname Identity
- Rule Engine & Routing Policy
- CLI Commands & Secret Input
- Cluster 3
- GitHub Actions CI Workflow
- Domain & Port Validation
- SOCKS5 Wire Constants
- Application & Target Matchers
- ProxyConfig & ProxySecret
- GitHub Bug Template
- GitHub Feature Template
- SOCKS5 Mock Integration Tests
- TargetAddr Parsing
- Address & Error Tests
- ProxyConfig & ProxySecret
- Dependabot Config
- GitHub Issue Config
- ProxyClient Trait
- Architecture & Governance Docs
- Cargo Workspace Crates

## God Nodes (most connected - your core abstractions)
1. `DestinationIdentity` - 39 edges
2. `RuleValidationError` - 30 edges
3. `IdentityError` - 23 edges
4. `TargetAddr` - 22 edges
5. `HostnameObservation` - 19 edges
6. `ProxySecret` - 19 edges
7. `ProxyConfig` - 19 edges
8. `ProxyError` - 18 edges
9. `RuleEngine` - 18 edges
10. `HostnameProvenance` - 16 edges

## Surprising Connections (you probably didn't know these)
- `DestinationIdentity` --modeled_by--> `ADR-0002 WFP Interception & Loop Prevention`  [EXTRACTED]
  crates/proxlyn-core/src/identity.rs → docs/architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md
- `RuleEngine` --specified_in--> `Proxlyn Gap Analysis & Roadmap`  [EXTRACTED]
  crates/proxlyn-core/src/rule.rs → docs/research/PROXLYN_GAP_ANALYSIS.md
- `ProxySecret` --enforces--> `ADR-0003 Credential Protection & WinCred`  [EXTRACTED]
  crates/proxlyn-core/src/protocol.rs → docs/architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md
- `Socks5Client` --implements--> `Architecture Overview`  [EXTRACTED]
  crates/proxlyn-core/src/socks5.rs → docs/architecture/overview.md
- `AGENTS.md Operating Guidelines` --governs--> `MVP Atomic Task Plan (M3-M6)`  [EXTRACTED]
  AGENTS.md → docs/engineering/MVP_TASK_PLAN.md

## Import Cycles
- None detected.

## Communities (21 total, 4 thin omitted)

### Community 0 - "Destination & Hostname Identity"
Cohesion: 0.06
Nodes (25): DestinationIdentity, EndpointResolution, IntentionalIp, MissingHostname, HostnameConfidence, ClientDeclared, Correlated, Untrusted (+17 more)

### Community 1 - "Rule Engine & Routing Policy"
Cohesion: 0.07
Nodes (34): test_core_version(), version(), ApplicationMatcher, Any, BinaryName, FullPath, PortMatcher, Any (+26 more)

### Community 2 - "CLI Commands & Secret Input"
Cohesion: 0.09
Nodes (17): Cli, Commands, TestProxy, Version, main(), read_password_from_stdin(), resolve_proxy_password(), resolve_proxy_password_with() (+9 more)

### Community 3 - "Cluster 3"
Cohesion: 0.18
Nodes (19): ConnectionContext<'a>, dummy_proxy(), FallbackProxy, RuleAction, Block, Direct, Proxy, test_application_identity_path_and_name_matching() (+11 more)

### Community 4 - "GitHub Actions CI Workflow"
Cohesion: 0.08
Nodes (27): jobs, metadata, rust-checks, name, runs-on, steps, name, on (+19 more)

### Community 5 - "Domain & Port Validation"
Cohesion: 0.11
Nodes (17): DomainPattern, Any, Exact, Wildcard, IpNetworkMatcher, Exact, Ipv4Net, Ipv6Net (+9 more)

### Community 6 - "SOCKS5 Wire Constants"
Cohesion: 0.08
Nodes (23): ATYP_DOMAIN, ATYP_IPV4, ATYP_IPV6, AUTH_METHOD_NO_ACCEPTABLE, AUTH_METHOD_NO_AUTH, AUTH_METHOD_USER_PASS, CMD_CONNECT, REP_ADDRESS_NOT_SUPPORTED (+15 more)

### Community 7 - "Application & Target Matchers"
Cohesion: 0.11
Nodes (10): ApplicationIdentity, normalize_windows_path(), test_application_identity_windows_normalization(), ConnectionContext, MatchOutcome, Indeterminate, Match, NoMatch (+2 more)

### Community 8 - "ProxyConfig & ProxySecret"
Cohesion: 0.12
Nodes (10): ProxyAuth, None, UsernamePassword, ProxySecret, test_proxy_config_with_auth(), test_proxy_secret_debug_redacted(), ADR-0001 Native Rust & Win32, ADR-0002 WFP Interception & Loop Prevention (+2 more)

### Community 9 - "GitHub Bug Template"
Cohesion: 0.14
Nodes (13): description, label, value, body, attributes, id, type, validations (+5 more)

### Community 10 - "GitHub Feature Template"
Cohesion: 0.14
Nodes (13): description, label, value, body, attributes, id, type, validations (+5 more)

### Community 11 - "SOCKS5 Mock Integration Tests"
Cohesion: 0.24
Nodes (7): spawn_mock_socks5(), test_anonymous_connect_domain_success(), test_anonymous_connect_ipv4_success(), test_auth_rejection(), test_auth_success(), test_connection_refused_reply(), test_host_unreachable_reply()

### Community 12 - "TargetAddr Parsing"
Cohesion: 0.23
Nodes (4): TargetAddr, Domain, Ip, test_proxy_config_anonymous()

### Community 13 - "Address & Error Tests"
Cohesion: 0.20
Nodes (8): ProxyError, AuthenticationFailed, ConnectionRefused, InvalidAddress, Io, ProtocolError, Timeout, test_error_display()

### Community 16 - "Dependabot Config"
Cohesion: 0.25
Nodes (7): interval, updates, directory, open-pull-requests-limit, package-ecosystem, schedule, version

### Community 17 - "GitHub Issue Config"
Cohesion: 0.33
Nodes (5): blank_issues_enabled, contact_links, about, name, url

### Community 19 - "Architecture & Governance Docs"
Cohesion: 0.67
Nodes (4): AGENTS.md Operating Guidelines, Proxlyn Gap Analysis & Roadmap, MVP Atomic Task Plan (M3-M6), Subagent & Doc-Maintainer Playbook

## Knowledge Gaps
- **50 isolated node(s):** `proxlyn-cli`, `Version`, `TestProxy`, `proxlyn-core`, `Io` (+45 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 164 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `DestinationIdentity` connect `Destination & Hostname Identity` to `ProxyConfig & ProxySecret`, `Rule Engine & Routing Policy`, `Cluster 3`, `Application & Target Matchers`?**
  _High betweenness centrality (0.101) - this node is a cross-community bridge._
- **What connects `proxlyn-cli`, `Version`, `TestProxy` to the rest of the system?**
  _50 weakly-connected nodes found - possible missing edges._
- **Should `Destination & Hostname Identity` be split into smaller, more focused modules?**
  _Cohesion score 0.06169772256728778 - nodes in this community are weakly interconnected._
- **Why does `ProxyConfig` connect `ProxyConfig & ProxySecret` to `Rule Engine & Routing Policy`, `CLI Commands & Secret Input`, `Cluster 3`, `SOCKS5 Wire Constants`, `ProxyConfig & ProxySecret`, `SOCKS5 Mock Integration Tests`, `TargetAddr Parsing`?**
  _High betweenness centrality (0.082) - this node is a cross-community bridge._
- **Should `Rule Engine & Routing Policy` be split into smaller, more focused modules?**
  _Cohesion score 0.07294117647058823 - nodes in this community are weakly interconnected._
- **Why does `TargetAddr` connect `TargetAddr Parsing` to `Rule Engine & Routing Policy`, `CLI Commands & Secret Input`, `SOCKS5 Wire Constants`, `ProxyConfig & ProxySecret`, `SOCKS5 Mock Integration Tests`, `ProxyConfig & ProxySecret`, `Address & Error Tests`, `ProxyClient Trait`?**
  _High betweenness centrality (0.072) - this node is a cross-community bridge._
- **Should `CLI Commands & Secret Input` be split into smaller, more focused modules?**
  _Cohesion score 0.0855614973262032 - nodes in this community are weakly interconnected._