# Graph Report - 37-http-connect-client  (2026-11-15)

## Corpus Check
- 44 files · ~30,641 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 3)

## Summary
- 617 nodes · 1099 edges · 43 communities (41 shown, 2 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS · INFERRED: 4 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- DestinationIdentity
- RuleValidationError
- main.rs
- rule.rs
- steps
- DomainPattern
- socks5.rs
- ApplicationIdentity
- ProxySecret
- bug_report.yml
- feature_request.yml
- http_connect_integration.rs
- TargetAddr
- ProxyError
- Socks5Client
- The Atomic Task Lifecycle
- updates
- contact_links
- 2.2. Verified Complete PE Import Tables (`STATIC_BINARY_OBSERVATION`)
- MVP Atomic Task Plan (M3-M6)
- proxlyn-cli
- ProxyConfig
- RuleEngine
- Rule
- http_connect.rs
- lib.rs
- RuleAction
- Research Limitations, Tooling Constraints, and Epistemic Boundaries
- 2. Testing Tiers
- REA Setup, Integration, and Diagnostic Validation
- 3. Connection Redirection and Loop Prevention (`STATIC_BINARY_OBSERVATION` + `MICROSOFT_DOCUMENTATION`)
- PULL_REQUEST_TEMPLATE.md
- Proxlyn Documentation Maintainer Subagent
- [Unreleased]
- ProxyProtocol
- CI/CD Architecture and Automation
- 5. Traceable Invocations on Target Binaries
- Security Policy
- docs/README.md
- Release Process
- 2. Profile Configuration Schema (`.ppx`) (`STATIC_BINARY_OBSERVATION`)
- Proxifier vs. Proxlyn Feature and Behavioral Matrix
- ApplicationMatcher

## God Nodes (most connected - your core abstractions)
1. `DestinationIdentity` - 39 edges
2. `RuleValidationError` - 30 edges
3. `TargetAddr` - 26 edges
4. `ProxyConfig` - 24 edges
5. `ProxyError` - 23 edges
6. `IdentityError` - 23 edges
7. `ProxySecret` - 20 edges
8. `HostnameObservation` - 19 edges
9. `RuleEngine` - 18 edges
10. `HostnameProvenance` - 16 edges

## Surprising Connections (you probably didn't know these)
- `DestinationIdentity` --modeled_by--> `ADR-0002 WFP Interception & Loop Prevention`  [EXTRACTED]
  crates/proxlyn-core/src/identity.rs → docs/architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md
- `ProxySecret` --enforces--> `ADR-0003 Credential Protection & WinCred`  [EXTRACTED]
  crates/proxlyn-core/src/protocol.rs → docs/architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md
- `RuleEngine` --specified_in--> `Proxlyn Gap Analysis & Roadmap`  [EXTRACTED]
  crates/proxlyn-core/src/rule.rs → docs/research/PROXLYN_GAP_ANALYSIS.md
- `Socks5Client` --implements--> `Architecture Overview`  [EXTRACTED]
  crates/proxlyn-core/src/socks5.rs → docs/architecture/overview.md
- `AGENTS.md Operating Guidelines` --governs--> `MVP Atomic Task Plan (M3-M6)`  [EXTRACTED]
  AGENTS.md → docs/engineering/MVP_TASK_PLAN.md

## Import Cycles
- None detected.

## Communities (43 total, 2 thin omitted)

### Community 0 - "DestinationIdentity"
Cohesion: 0.06
Nodes (25): DestinationIdentity, EndpointResolution, IntentionalIp, MissingHostname, HostnameConfidence, ClientDeclared, Correlated, Untrusted (+17 more)

### Community 1 - "RuleValidationError"
Cohesion: 0.19
Nodes (11): PortMatcher, Any, Range, Single, RuleValidationError, DanglingProxyReference, EmptyRuleName, InvalidApplication (+3 more)

### Community 2 - "main.rs"
Cohesion: 0.09
Nodes (17): Cli, Commands, TestProxy, Version, main(), read_password_from_stdin(), resolve_proxy_password(), resolve_proxy_password_with() (+9 more)

### Community 3 - "rule.rs"
Cohesion: 0.12
Nodes (24): ConnectionContext<'a>, dummy_proxy(), IpNetworkMatcher, Exact, Ipv4Net, Ipv6Net, FallbackProxy, InvalidCidr (+16 more)

### Community 4 - "steps"
Cohesion: 0.08
Nodes (27): jobs, metadata, rust-checks, name, runs-on, steps, name, on (+19 more)

### Community 5 - "DomainPattern"
Cohesion: 0.26
Nodes (8): DomainPattern, Any, Exact, Wildcard, InvalidDomainPattern, WildcardApexPolicy, IncludeApex, SubdomainsOnly

### Community 6 - "socks5.rs"
Cohesion: 0.08
Nodes (23): ATYP_DOMAIN, ATYP_IPV4, ATYP_IPV6, AUTH_METHOD_NO_ACCEPTABLE, AUTH_METHOD_NO_AUTH, AUTH_METHOD_USER_PASS, CMD_CONNECT, REP_ADDRESS_NOT_SUPPORTED (+15 more)

### Community 7 - "ApplicationIdentity"
Cohesion: 0.18
Nodes (3): ApplicationIdentity, normalize_windows_path(), test_application_identity_windows_normalization()

### Community 8 - "ProxySecret"
Cohesion: 0.13
Nodes (7): ProxyAuth, None, UsernamePassword, ProxyClient, ProxySecret, test_proxy_config_with_auth(), test_proxy_secret_debug_redacted()

### Community 9 - "bug_report.yml"
Cohesion: 0.14
Nodes (13): description, label, value, body, attributes, id, type, validations (+5 more)

### Community 10 - "feature_request.yml"
Cohesion: 0.14
Nodes (13): description, label, value, body, attributes, id, type, validations (+5 more)

### Community 11 - "http_connect_integration.rs"
Cohesion: 0.15
Nodes (15): read_http_request(), test_http_connect_basic_auth_failure_407(), test_http_connect_basic_auth_success(), test_http_connect_connection_refused_codes(), test_http_connect_ipv6_target_handshake(), test_http_connect_oversized_header_rejection(), test_http_connect_pipelined_byte_preservation(), test_http_connect_success_200_ok() (+7 more)

### Community 12 - "TargetAddr"
Cohesion: 0.15
Nodes (3): TargetAddr, Domain, Ip

### Community 13 - "ProxyError"
Cohesion: 0.17
Nodes (9): ProxyError, AuthenticationFailed, ConnectionRefused, InvalidAddress, Io, ProtocolError, Timeout, test_error_display() (+1 more)

### Community 14 - "Socks5Client"
Cohesion: 0.33
Nodes (5): Socks5Client, ADR-0001 Native Rust & Win32, ADR-0002 WFP Interception & Loop Prevention, ADR-0003 Credential Protection & WinCred, Architecture Overview

### Community 15 - "The Atomic Task Lifecycle"
Cohesion: 0.04
Nodes (42): Code of Conduct & Operating Standards, Contributing to Proxlyn, Development Process, Development Workflow, Step 10: Squash Merge and Cleanup, Step 1: Issue Intake and Scope Definition, Step 2: Worktree Creation, Step 3: Incremental Implementation (+34 more)

### Community 16 - "updates"
Cohesion: 0.25
Nodes (7): interval, updates, directory, open-pull-requests-limit, package-ecosystem, schedule, version

### Community 17 - "contact_links"
Cohesion: 0.33
Nodes (5): blank_issues_enabled, contact_links, about, name, url

### Community 18 - "2.2. Verified Complete PE Import Tables (`STATIC_BINARY_OBSERVATION`)"
Cohesion: 0.12
Nodes (16): 1. `fwpkclnt.sys` (Windows Filtering Platform Kernel Client — Exactly 26 APIs), 1. Scope and Target Artifacts, 2.1. INF Installation Registration (`STATIC_BINARY_OBSERVATION`), 2.2. Verified Complete PE Import Tables (`STATIC_BINARY_OBSERVATION`), 2.3. WFP Layers and Filtering Callouts (`STATIC_BINARY_OBSERVATION` + `MICROSOFT_DOCUMENTATION`), 2. Kernel Driver Architecture (`ProxifierDrv.sys`), 2. `ntoskrnl.exe` (Windows Kernel Executive — Exactly 15 APIs), 3.1. Kernel Driver Communication (`STATIC_BINARY_OBSERVATION` + `INFERENCE`) (+8 more)

### Community 19 - "MVP Atomic Task Plan (M3-M6)"
Cohesion: 0.67
Nodes (4): AGENTS.md Operating Guidelines, Proxlyn Gap Analysis & Roadmap, MVP Atomic Task Plan (M3-M6), Subagent & Doc-Maintainer Playbook

### Community 21 - "ProxyConfig"
Cohesion: 0.18
Nodes (7): HttpConnectClient, test_build_connect_request_anonymous(), test_build_connect_request_ipv6_bracketed_authority(), test_build_connect_request_with_basic_auth(), test_client_config_accessor(), ProxyConfig, test_proxy_config_anonymous()

### Community 22 - "RuleEngine"
Cohesion: 0.29
Nodes (3): ProxyRegistry, RoutingPolicy, RuleEngine

### Community 23 - "Rule"
Cohesion: 0.23
Nodes (8): ConnectionContext, MatchOutcome, Indeterminate, Match, NoMatch, Rule, TargetMatcher, Any

### Community 24 - "http_connect.rs"
Cohesion: 0.27
Nodes (10): BASE64_ALPHABET, base64_encode(), MAX_HEADER_SIZE, parse_status_code(), test_base64_encode_credentials(), test_base64_encode_rfc4648_test_vectors(), test_parse_status_code_auth_required_407(), test_parse_status_code_connection_refused_variants() (+2 more)

### Community 25 - "lib.rs"
Cohesion: 0.20
Nodes (10): test_core_version(), version(), ProxyFailurePolicy, BypassDirect, FailClosed, UnknownDestinationPolicy, BypassDirect, FailClosed (+2 more)

### Community 26 - "RuleAction"
Cohesion: 0.24
Nodes (9): ProxyFailureError, FailClosed, FallbackCycle, FallbackUnavailable, UnregisteredProxy, RuleAction, Block, Direct (+1 more)

### Community 27 - "Research Limitations, Tooling Constraints, and Epistemic Boundaries"
Cohesion: 0.22
Nodes (9): 1. Overview, 2. Tooling and Provider Constraints, 3. Hardware and Resource Discipline, 4. Safety and System Boundaries, 5. Standardized Epistemic Classifications, 6.1. GitHub Actions Status vs. Commit Status API, 6.2. Engineering Self-Review Standards, 6. GitHub Quality Gate Verification and Review Standards (+1 more)

### Community 28 - "2. Testing Tiers"
Cohesion: 0.25
Nodes (7): 1. Objectives, 2. Testing Tiers, 3. Coverage and Quality Criteria, Testing Policy, Tier 1: Unit Tests, Tier 2: Protocol Integration Tests, Tier 3: System & Platform Tests (Future Milestones)

### Community 29 - "REA Setup, Integration, and Diagnostic Validation"
Cohesion: 0.25
Nodes (7): 1. Executive Summary, 2. Server Identity and MCP Registration, 3. Analysis Provider Diagnostic Matrix, 4.1. Tool Catalog Findings, 4.2. Tooling Strategy for Import & Certificate Verification, 4. REA Tool Catalog Verification & Specific Tooling Scope, REA Setup, Integration, and Diagnostic Validation

### Community 30 - "3. Connection Redirection and Loop Prevention (`STATIC_BINARY_OBSERVATION` + `MICROSOFT_DOCUMENTATION`)"
Cohesion: 0.29
Nodes (6): 1. Overview, 3.1. Kernel-Level Loop Prevention, 3.2. User-Mode Process Identification (`STATIC_BINARY_OBSERVATION` + `INFERENCE`), 3.3. Emergency Stop Watchdog (`STATIC_BINARY_OBSERVATION`), 3. Connection Redirection and Loop Prevention (`STATIC_BINARY_OBSERVATION` + `MICROSOFT_DOCUMENTATION`), Proxifier Behavioral Analysis and Profile Specification

### Community 31 - "PULL_REQUEST_TEMPLATE.md"
Cohesion: 0.29
Nodes (6): Changes, Documentation, Rationale, Risks, Summary, Validation

### Community 32 - "Proxlyn Documentation Maintainer Subagent"
Cohesion: 0.33
Nodes (5): Allowed Write Scope (Docs & Graph Only), Execution Checklist (Run After Every Feature/Fix Task), Prohibited Actions, Proxlyn Documentation Maintainer Subagent, Strict File Ownership Boundaries

### Community 33 - "[Unreleased]"
Cohesion: 0.33
Nodes (5): Added, Changed, Changelog, Security, [Unreleased]

### Community 34 - "ProxyProtocol"
Cohesion: 0.33
Nodes (3): ProxyProtocol, HttpConnect, Socks5

### Community 35 - "CI/CD Architecture and Automation"
Cohesion: 0.33
Nodes (6): 1. Overview, 2. Trigger Strategy, 3. Quality Gate Pipeline, 4. Runner & Security Policies, 5. Branch Protection Requirements, CI/CD Architecture and Automation

### Community 36 - "5. Traceable Invocations on Target Binaries"
Cohesion: 0.33
Nodes (6): 5.1. Probe Session Status, 5.2. Target Opening, 5.3. PE Resource Inspection, 5.4. Binary Layout and Headers via GNU objdump, 5.5. Target Closure, 5. Traceable Invocations on Target Binaries

### Community 37 - "Security Policy"
Cohesion: 0.33
Nodes (5): Credential Protection & Secret Lifecycle, Reporting a Vulnerability, Security Policy, Security Principles, Supported Versions

### Community 39 - "Release Process"
Cohesion: 0.40
Nodes (4): 1. Versioning Specification, 2. Release Lifecycle, 3. Signing and Security, Release Process

### Community 40 - "2. Profile Configuration Schema (`.ppx`) (`STATIC_BINARY_OBSERVATION`)"
Cohesion: 0.40
Nodes (5): 2.1. `<Options>` Section (`STATIC_BINARY_OBSERVATION`), 2.2. `<ProxyList>` Section (`STATIC_BINARY_OBSERVATION`), 2.3. `<ChainList>` Section (`STATIC_BINARY_OBSERVATION`), 2.4. `<RuleList>` Section and Routing Evaluation (`STATIC_BINARY_OBSERVATION` + `VENDOR_DOCUMENTATION`), 2. Profile Configuration Schema (`.ppx`) (`STATIC_BINARY_OBSERVATION`)

### Community 41 - "Proxifier vs. Proxlyn Feature and Behavioral Matrix"
Cohesion: 0.40
Nodes (4): 1. Overview, 2. Standardized Classification Schema, 3. Comparison Matrix, Proxifier vs. Proxlyn Feature and Behavioral Matrix

### Community 42 - "ApplicationMatcher"
Cohesion: 0.50
Nodes (4): ApplicationMatcher, Any, BinaryName, FullPath

## Knowledge Gaps
- **52 isolated node(s):** `proxlyn-cli`, `Version`, `TestProxy`, `proxlyn-core`, `Io` (+47 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 272 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ProxyConfig` connect `ProxyConfig` to `main.rs`, `rule.rs`, `socks5.rs`, `ProxySecret`, `http_connect_integration.rs`, `TargetAddr`, `Socks5Client`, `RuleEngine`, `http_connect.rs`, `lib.rs`?**
  _High betweenness centrality (0.058) - this node is a cross-community bridge._
- **What connects `proxlyn-cli`, `Version`, `TestProxy` to the rest of the system?**
  _52 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `DestinationIdentity` be split into smaller, more focused modules?**
  _Cohesion score 0.06169772256728778 - nodes in this community are weakly interconnected._
- **Why does `DestinationIdentity` connect `DestinationIdentity` to `lib.rs`, `rule.rs`, `Socks5Client`, `Rule`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
- **Should `main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0855614973262032 - nodes in this community are weakly interconnected._
- **Why does `TargetAddr` connect `TargetAddr` to `main.rs`, `socks5.rs`, `ProxySecret`, `http_connect_integration.rs`, `ProxyError`, `Socks5Client`, `ProxyConfig`, `http_connect.rs`, `lib.rs`?**
  _High betweenness centrality (0.046) - this node is a cross-community bridge._
- **Should `rule.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.12222222222222222 - nodes in this community are weakly interconnected._