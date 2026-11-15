# Graph Report - 39-driver-kmdf-scaffold  (2026-11-15)

## Corpus Check
- 46 files · ~33,056 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 5 file(s) not represented in the graph (top: (none) 3, .inf 1, .vcxproj 1)

## Summary
- 665 nodes · 1117 edges · 45 communities (43 shown, 2 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS · INFERRED: 2 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `92232e58`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- DestinationIdentity
- RuleValidationError
- main.rs
- .new
- steps
- rule.rs
- socks5.rs
- ApplicationIdentity
- ProxySecret
- bug_report.yml
- feature_request.yml
- socks5_integration.rs
- TargetAddr
- ProxyError
- ProxyConfig
- _DEVICE_CONTEXT
- updates
- contact_links
- _PROXLYN_REDIRECT_CONTEXT
- MVP Atomic Task Plan (M3-M6)
- proxlyn-cli
- lib.rs
- Git & GitHub Engineering Strategy
- driver.c
- 2.2. Verified Complete PE Import Tables (`STATIC_BINARY_OBSERVATION`)
- Proxlyn Kernel Callout Driver (`ProxlynDrv.sys`)
- 5. Traceable Invocations on Target Binaries
- DomainPattern
- 2. Profile Configuration Schema (`.ppx`) (`STATIC_BINARY_OBSERVATION`)
- UnknownDestinationPolicy
- The Atomic Task Lifecycle
- Research Limitations, Tooling Constraints, and Epistemic Boundaries
- GIT_STRATEGY.md
- 2. Testing Tiers
- Proxlyn
- PULL_REQUEST_TEMPLATE.md
- Proxlyn Documentation Maintainer Subagent
- [Unreleased]
- PortMatcher
- ProxyFailureError
- CI/CD Architecture and Automation
- Security Policy
- docs/README.md
- Release Process
- Proxifier vs. Proxlyn Feature and Behavioral Matrix

## God Nodes (most connected - your core abstractions)
1. `DestinationIdentity` - 39 edges
2. `RuleValidationError` - 30 edges
3. `IdentityError` - 23 edges
4. `TargetAddr` - 22 edges
5. `HostnameObservation` - 19 edges
6. `ProxySecret` - 19 edges
7. `ProxyConfig` - 19 edges
8. `_DEVICE_CONTEXT` - 19 edges
9. `ProxyError` - 18 edges
10. `RuleEngine` - 18 edges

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

## Communities (45 total, 2 thin omitted)

### Community 0 - "DestinationIdentity"
Cohesion: 0.06
Nodes (25): DestinationIdentity, EndpointResolution, IntentionalIp, MissingHostname, HostnameConfidence, ClientDeclared, Correlated, Untrusted (+17 more)

### Community 1 - "RuleValidationError"
Cohesion: 0.18
Nodes (10): ProxyRegistry, RoutingPolicy, RuleEngine, RuleValidationError, DanglingProxyReference, EmptyRuleName, InvalidApplication, ReversedPortRange (+2 more)

### Community 2 - "main.rs"
Cohesion: 0.09
Nodes (17): Cli, Commands, TestProxy, Version, main(), read_password_from_stdin(), resolve_proxy_password(), resolve_proxy_password_with() (+9 more)

### Community 3 - ".new"
Cohesion: 0.27
Nodes (13): ConnectionContext<'a>, dummy_proxy(), test_application_identity_path_and_name_matching(), test_configuration_update_atomicity_and_deregistration(), test_destination_identity_simultaneous_ip_and_domain_matching(), test_deterministic_proxy_failure_decisions(), test_fail_closed_unknown_destination_policy(), test_incomplete_destination_contract_and_ordering_semantics() (+5 more)

### Community 4 - "steps"
Cohesion: 0.08
Nodes (27): jobs, metadata, rust-checks, name, runs-on, steps, name, on (+19 more)

### Community 5 - "rule.rs"
Cohesion: 0.13
Nodes (13): ApplicationMatcher, Any, BinaryName, FullPath, Exact, IpNetworkMatcher, Exact, Ipv4Net (+5 more)

### Community 6 - "socks5.rs"
Cohesion: 0.08
Nodes (23): ATYP_DOMAIN, ATYP_IPV4, ATYP_IPV6, AUTH_METHOD_NO_ACCEPTABLE, AUTH_METHOD_NO_AUTH, AUTH_METHOD_USER_PASS, CMD_CONNECT, REP_ADDRESS_NOT_SUPPORTED (+15 more)

### Community 7 - "ApplicationIdentity"
Cohesion: 0.18
Nodes (3): ApplicationIdentity, normalize_windows_path(), test_application_identity_windows_normalization()

### Community 8 - "ProxySecret"
Cohesion: 0.15
Nodes (7): ProxySecret, test_proxy_config_with_auth(), test_proxy_secret_debug_redacted(), ADR-0001 Native Rust & Win32, ADR-0002 WFP Interception & Loop Prevention, ADR-0003 Credential Protection & WinCred, Architecture Overview

### Community 9 - "bug_report.yml"
Cohesion: 0.14
Nodes (13): description, label, value, body, attributes, id, type, validations (+5 more)

### Community 10 - "feature_request.yml"
Cohesion: 0.14
Nodes (13): description, label, value, body, attributes, id, type, validations (+5 more)

### Community 11 - "socks5_integration.rs"
Cohesion: 0.24
Nodes (7): spawn_mock_socks5(), test_anonymous_connect_domain_success(), test_anonymous_connect_ipv4_success(), test_auth_rejection(), test_auth_success(), test_connection_refused_reply(), test_host_unreachable_reply()

### Community 12 - "TargetAddr"
Cohesion: 0.14
Nodes (3): TargetAddr, Domain, Ip

### Community 13 - "ProxyError"
Cohesion: 0.18
Nodes (9): ProxyError, AuthenticationFailed, ConnectionRefused, InvalidAddress, Io, ProtocolError, Timeout, test_error_display() (+1 more)

### Community 14 - "ProxyConfig"
Cohesion: 0.15
Nodes (6): ProxyAuth, None, UsernamePassword, ProxyClient, ProxyConfig, test_proxy_config_anonymous()

### Community 15 - "_DEVICE_CONTEXT"
Cohesion: 0.07
Nodes (14): DEVICE_CONTEXT, _DEVICE_CONTEXT, ActiveRedirects, CalloutIdV4, CalloutIdV6, ConfigLock, LocalProxyPortV4, LocalProxyPortV6 (+6 more)

### Community 16 - "updates"
Cohesion: 0.25
Nodes (7): interval, updates, directory, open-pull-requests-limit, package-ecosystem, schedule, version

### Community 17 - "contact_links"
Cohesion: 0.33
Nodes (5): blank_issues_enabled, contact_links, about, name, url

### Community 18 - "_PROXLYN_REDIRECT_CONTEXT"
Cohesion: 0.09
Nodes (18): PPROXLYN_DRIVER_STATS, PPROXLYN_REDIRECT_CONTEXT, PROXLYN_DRIVER_STATS, _PROXLYN_DRIVER_STATS, ActiveRedirectedFlows, LocalProxyPortV4, LocalProxyPortV6, RegisteredProxyPid (+10 more)

### Community 19 - "MVP Atomic Task Plan (M3-M6)"
Cohesion: 0.67
Nodes (4): AGENTS.md Operating Guidelines, Proxlyn Gap Analysis & Roadmap, MVP Atomic Task Plan (M3-M6), Subagent & Doc-Maintainer Playbook

### Community 21 - "lib.rs"
Cohesion: 0.15
Nodes (14): test_core_version(), version(), ConnectionContext, MatchOutcome, Indeterminate, Match, NoMatch, Rule (+6 more)

### Community 22 - "Git & GitHub Engineering Strategy"
Cohesion: 0.11
Nodes (19): 1. Overview and Core Principles, 2. Repository Governance, 3. Branching Model and Naming Conventions, 4. Git Worktree Lifecycle, 5. Conventional Commits Specification, 6. Pull Request Policy, 7. Mandatory CI/CD Gates, 8. Rollback and Hotfix Procedures (+11 more)

### Community 23 - "driver.c"
Cohesion: 0.25
Nodes (12): DriverEntry(), ProxlynAleConnectRedirectClassifyV4(), ProxlynAleConnectRedirectClassifyV6(), ProxlynAleConnectRedirectFlowDeleteV4(), ProxlynAleConnectRedirectFlowDeleteV6(), ProxlynAleConnectRedirectNotifyV4(), ProxlynAleConnectRedirectNotifyV6(), ProxlynEvtDeviceAdd() (+4 more)

### Community 24 - "2.2. Verified Complete PE Import Tables (`STATIC_BINARY_OBSERVATION`)"
Cohesion: 0.12
Nodes (16): 1. `fwpkclnt.sys` (Windows Filtering Platform Kernel Client — Exactly 26 APIs), 1. Scope and Target Artifacts, 2.1. INF Installation Registration (`STATIC_BINARY_OBSERVATION`), 2.2. Verified Complete PE Import Tables (`STATIC_BINARY_OBSERVATION`), 2.3. WFP Layers and Filtering Callouts (`STATIC_BINARY_OBSERVATION` + `MICROSOFT_DOCUMENTATION`), 2. Kernel Driver Architecture (`ProxifierDrv.sys`), 2. `ntoskrnl.exe` (Windows Kernel Executive — Exactly 15 APIs), 3.1. Kernel Driver Communication (`STATIC_BINARY_OBSERVATION` + `INFERENCE`) (+8 more)

### Community 25 - "Proxlyn Kernel Callout Driver (`ProxlynDrv.sys`)"
Cohesion: 0.12
Nodes (15): 1.1. Dual-Component System Model, 1. Overview and Architecture, 2. Clean-Room Design Justification, 3.1. 40-Byte Layout Table, 3.2. WFP Winsock IOCTL Codes, 3. ABI Specification & Memory Layout, 4. Memory Ownership Rules (WFP Lifetime), 5. Build Requirements (+7 more)

### Community 26 - "5. Traceable Invocations on Target Binaries"
Cohesion: 0.14
Nodes (13): 1. Executive Summary, 2. Server Identity and MCP Registration, 3. Analysis Provider Diagnostic Matrix, 4.1. Tool Catalog Findings, 4.2. Tooling Strategy for Import & Certificate Verification, 4. REA Tool Catalog Verification & Specific Tooling Scope, 5.1. Probe Session Status, 5.2. Target Opening (+5 more)

### Community 27 - "DomainPattern"
Cohesion: 0.24
Nodes (8): DomainPattern, Any, Wildcard, InvalidDomainPattern, test_wildcard_apex_domain_semantics(), WildcardApexPolicy, IncludeApex, SubdomainsOnly

### Community 28 - "2. Profile Configuration Schema (`.ppx`) (`STATIC_BINARY_OBSERVATION`)"
Cohesion: 0.17
Nodes (11): 1. Overview, 2.1. `<Options>` Section (`STATIC_BINARY_OBSERVATION`), 2.2. `<ProxyList>` Section (`STATIC_BINARY_OBSERVATION`), 2.3. `<ChainList>` Section (`STATIC_BINARY_OBSERVATION`), 2.4. `<RuleList>` Section and Routing Evaluation (`STATIC_BINARY_OBSERVATION` + `VENDOR_DOCUMENTATION`), 2. Profile Configuration Schema (`.ppx`) (`STATIC_BINARY_OBSERVATION`), 3.1. Kernel-Level Loop Prevention, 3.2. User-Mode Process Identification (`STATIC_BINARY_OBSERVATION` + `INFERENCE`) (+3 more)

### Community 29 - "UnknownDestinationPolicy"
Cohesion: 0.18
Nodes (10): ProxyFailurePolicy, BypassDirect, FailClosed, FallbackProxy, test_dangling_proxy_reference_locations(), UnknownDestinationPolicy, BypassDirect, FailClosed (+2 more)

### Community 30 - "The Atomic Task Lifecycle"
Cohesion: 0.18
Nodes (11): Step 10: Squash Merge and Cleanup, Step 1: Issue Intake and Scope Definition, Step 2: Worktree Creation, Step 3: Incremental Implementation, Step 4: Documentation Synchronization, Step 5: Local Quality Verification, Step 6: Commit, Step 7: Push & Open Pull Request (+3 more)

### Community 31 - "Research Limitations, Tooling Constraints, and Epistemic Boundaries"
Cohesion: 0.22
Nodes (9): 1. Overview, 2. Tooling and Provider Constraints, 3. Hardware and Resource Discipline, 4. Safety and System Boundaries, 5. Standardized Epistemic Classifications, 6.1. GitHub Actions Status vs. Commit Status API, 6.2. Engineering Self-Review Standards, 6. GitHub Quality Gate Verification and Review Standards (+1 more)

### Community 32 - "GIT_STRATEGY.md"
Cohesion: 0.25
Nodes (4): Code of Conduct & Operating Standards, Contributing to Proxlyn, Development Process, Development Workflow

### Community 33 - "2. Testing Tiers"
Cohesion: 0.25
Nodes (7): 1. Objectives, 2. Testing Tiers, 3. Coverage and Quality Criteria, Testing Policy, Tier 1: Unit Tests, Tier 2: Protocol Integration Tests, Tier 3: System & Platform Tests (Future Milestones)

### Community 34 - "Proxlyn"
Cohesion: 0.25
Nodes (8): Building Locally, CLI Proxy Verification, Governance and Workflow, Key Goals, Low-Resource Compilation, Prerequisites, Proxlyn, Repository Structure

### Community 35 - "PULL_REQUEST_TEMPLATE.md"
Cohesion: 0.29
Nodes (6): Changes, Documentation, Rationale, Risks, Summary, Validation

### Community 36 - "Proxlyn Documentation Maintainer Subagent"
Cohesion: 0.33
Nodes (5): Allowed Write Scope (Docs & Graph Only), Execution Checklist (Run After Every Feature/Fix Task), Prohibited Actions, Proxlyn Documentation Maintainer Subagent, Strict File Ownership Boundaries

### Community 37 - "[Unreleased]"
Cohesion: 0.33
Nodes (5): Added, Changed, Changelog, Security, [Unreleased]

### Community 38 - "PortMatcher"
Cohesion: 0.40
Nodes (4): PortMatcher, Any, Range, Single

### Community 39 - "ProxyFailureError"
Cohesion: 0.53
Nodes (5): ProxyFailureError, FailClosed, FallbackCycle, FallbackUnavailable, UnregisteredProxy

### Community 40 - "CI/CD Architecture and Automation"
Cohesion: 0.33
Nodes (6): 1. Overview, 2. Trigger Strategy, 3. Quality Gate Pipeline, 4. Runner & Security Policies, 5. Branch Protection Requirements, CI/CD Architecture and Automation

### Community 41 - "Security Policy"
Cohesion: 0.33
Nodes (5): Credential Protection & Secret Lifecycle, Reporting a Vulnerability, Security Policy, Security Principles, Supported Versions

### Community 43 - "Release Process"
Cohesion: 0.40
Nodes (4): 1. Versioning Specification, 2. Release Lifecycle, 3. Signing and Security, Release Process

### Community 44 - "Proxifier vs. Proxlyn Feature and Behavioral Matrix"
Cohesion: 0.40
Nodes (4): 1. Overview, 2. Standardized Classification Schema, 3. Comparison Matrix, Proxifier vs. Proxlyn Feature and Behavioral Matrix

## Knowledge Gaps
- **73 isolated node(s):** `proxlyn-cli`, `Version`, `TestProxy`, `proxlyn-core`, `Io` (+68 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 323 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `DestinationIdentity` connect `DestinationIdentity` to `ProxySecret`, `rule.rs`, `.new`, `lib.rs`?**
  _High betweenness centrality (0.041) - this node is a cross-community bridge._
- **What connects `proxlyn-cli`, `Version`, `TestProxy` to the rest of the system?**
  _73 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `DestinationIdentity` be split into smaller, more focused modules?**
  _Cohesion score 0.06169772256728778 - nodes in this community are weakly interconnected._
- **Why does `ProxyConfig` connect `ProxyConfig` to `RuleValidationError`, `main.rs`, `.new`, `rule.rs`, `socks5.rs`, `ProxySecret`, `socks5_integration.rs`, `TargetAddr`, `ProxyError`, `lib.rs`?**
  _High betweenness centrality (0.034) - this node is a cross-community bridge._
- **Should `main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0855614973262032 - nodes in this community are weakly interconnected._
- **Why does `TargetAddr` connect `TargetAddr` to `main.rs`, `socks5.rs`, `ProxySecret`, `socks5_integration.rs`, `ProxyError`, `ProxyConfig`, `lib.rs`?**
  _High betweenness centrality (0.029) - this node is a cross-community bridge._
- **Should `steps` be split into smaller, more focused modules?**
  _Cohesion score 0.082010582010582 - nodes in this community are weakly interconnected._