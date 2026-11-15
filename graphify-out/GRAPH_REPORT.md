# Graph Report - 39-driver-kmdf-scaffold  (2026-11-15)

## Corpus Check
- 48 files · ~35,399 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 5 file(s) not represented in the graph (top: (none) 3, .inf 1, .vcxproj 1)

## Summary
- 618 nodes · 1099 edges · 37 communities (33 shown, 4 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS · INFERRED: 4 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `8ed57079`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- DestinationIdentity
- main.rs
- rule.rs
- steps
- The Atomic Task Lifecycle
- socks5.rs
- ApplicationIdentity
- ProxySecret
- bug_report.yml
- feature_request.yml
- http_connect.rs
- TargetAddr
- ProxyError
- GIT_STRATEGY.md
- Git & GitHub Engineering Strategy
- updates
- contact_links
- _PROXLYN_REDIRECT_CONTEXT
- MVP Atomic Task Plan (M3-M6)
- proxlyn-cli
- protocol.rs
- Proxlyn
- DomainPattern
- 2. Profile Configuration Schema (`.ppx`) (`STATIC_BINARY_OBSERVATION`)
- UnknownDestinationPolicy
- The Atomic Task Lifecycle
- Research Limitations, Tooling Constraints, and Epistemic Boundaries
- GIT_STRATEGY.md
- 2. Testing Tiers
- Proxlyn
- PULL_REQUEST_TEMPLATE.md
- [Unreleased]
- PortMatcher
- ProxyFailureError
- Security Policy

## God Nodes (most connected - your core abstractions)
1. `DestinationIdentity` - 39 edges
2. `RuleValidationError` - 30 edges
3. `TargetAddr` - 26 edges
4. `ProxyConfig` - 24 edges
5. `IdentityError` - 23 edges
6. `ProxyError` - 23 edges
7. `ProxySecret` - 20 edges
8. `HostnameObservation` - 19 edges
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

## Communities (37 total, 4 thin omitted)

### Community 0 - "DestinationIdentity"
Cohesion: 0.06
Nodes (25): DestinationIdentity, EndpointResolution, IntentionalIp, MissingHostname, HostnameConfidence, ClientDeclared, Correlated, Untrusted (+17 more)

### Community 2 - "main.rs"
Cohesion: 0.09
Nodes (17): Cli, Commands, TestProxy, Version, main(), read_password_from_stdin(), resolve_proxy_password(), resolve_proxy_password_with() (+9 more)

### Community 3 - "rule.rs"
Cohesion: 0.05
Nodes (62): test_core_version(), version(), ApplicationMatcher, Any, BinaryName, FullPath, ConnectionContext<'a>, DomainPattern (+54 more)

### Community 4 - "steps"
Cohesion: 0.08
Nodes (27): jobs, metadata, rust-checks, name, runs-on, steps, name, on (+19 more)

### Community 5 - "The Atomic Task Lifecycle"
Cohesion: 0.18
Nodes (11): Step 10: Squash Merge and Cleanup, Step 1: Issue Intake and Scope Definition, Step 2: Worktree Creation, Step 3: Incremental Implementation, Step 4: Documentation Synchronization, Step 5: Local Quality Verification, Step 6: Commit, Step 7: Push & Open Pull Request (+3 more)

### Community 6 - "socks5.rs"
Cohesion: 0.08
Nodes (23): ATYP_DOMAIN, ATYP_IPV4, ATYP_IPV6, AUTH_METHOD_NO_ACCEPTABLE, AUTH_METHOD_NO_AUTH, AUTH_METHOD_USER_PASS, CMD_CONNECT, REP_ADDRESS_NOT_SUPPORTED (+15 more)

### Community 7 - "ApplicationIdentity"
Cohesion: 0.07
Nodes (18): ApplicationIdentity, normalize_windows_path(), test_application_identity_windows_normalization(), ConnectionContext, IpNetworkMatcher, Exact, Ipv4Net, Ipv6Net (+10 more)

### Community 8 - "ProxySecret"
Cohesion: 0.18
Nodes (7): ProxySecret, test_proxy_config_with_auth(), test_proxy_secret_debug_redacted(), ADR-0001 Native Rust & Win32, ADR-0002 WFP Interception & Loop Prevention, ADR-0003 Credential Protection & WinCred, Architecture Overview

### Community 9 - "bug_report.yml"
Cohesion: 0.14
Nodes (13): description, label, value, body, attributes, id, type, validations (+5 more)

### Community 10 - "feature_request.yml"
Cohesion: 0.14
Nodes (13): description, label, value, body, attributes, id, type, validations (+5 more)

### Community 11 - "http_connect.rs"
Cohesion: 0.08
Nodes (32): BASE64_ALPHABET, base64_encode(), HttpConnectClient, MAX_HEADER_SIZE, parse_status_code(), read_response_headers(), test_base64_encode_credentials(), test_base64_encode_rfc4648_test_vectors() (+24 more)

### Community 12 - "TargetAddr"
Cohesion: 0.29
Nodes (3): TargetAddr, Domain, Ip

### Community 13 - "ProxyError"
Cohesion: 0.23
Nodes (9): ProxyError, AuthenticationFailed, ConnectionRefused, InvalidAddress, Io, ProtocolError, Timeout, test_error_display() (+1 more)

### Community 14 - "GIT_STRATEGY.md"
Cohesion: 0.25
Nodes (4): Code of Conduct & Operating Standards, Contributing to Proxlyn, Development Process, Development Workflow

### Community 15 - "Git & GitHub Engineering Strategy"
Cohesion: 0.11
Nodes (19): 1. Overview and Core Principles, 2. Repository Governance, 3. Branching Model and Naming Conventions, 4. Git Worktree Lifecycle, 5. Conventional Commits Specification, 6. Pull Request Policy, 7. Mandatory CI/CD Gates, 8. Rollback and Hotfix Procedures (+11 more)

### Community 16 - "updates"
Cohesion: 0.25
Nodes (7): interval, updates, directory, open-pull-requests-limit, package-ecosystem, schedule, version

### Community 17 - "contact_links"
Cohesion: 0.33
Nodes (5): blank_issues_enabled, contact_links, about, name, url

### Community 18 - "_PROXLYN_REDIRECT_CONTEXT"
Cohesion: 0.12
Nodes (16): 1. `fwpkclnt.sys` (Windows Filtering Platform Kernel Client — Exactly 26 APIs), 1. Scope and Target Artifacts, 2.1. INF Installation Registration (`STATIC_BINARY_OBSERVATION`), 2.2. Verified Complete PE Import Tables (`STATIC_BINARY_OBSERVATION`), 2.3. WFP Layers and Filtering Callouts (`STATIC_BINARY_OBSERVATION` + `MICROSOFT_DOCUMENTATION`), 2. Kernel Driver Architecture (`ProxifierDrv.sys`), 2. `ntoskrnl.exe` (Windows Kernel Executive — Exactly 15 APIs), 3.1. Kernel Driver Communication (`STATIC_BINARY_OBSERVATION` + `INFERENCE`) (+8 more)

### Community 19 - "MVP Atomic Task Plan (M3-M6)"
Cohesion: 0.67
Nodes (4): AGENTS.md Operating Guidelines, Proxlyn Gap Analysis & Roadmap, MVP Atomic Task Plan (M3-M6), Subagent & Doc-Maintainer Playbook

### Community 21 - "protocol.rs"
Cohesion: 0.17
Nodes (5): ProxyAuth, None, UsernamePassword, ProxyClient, test_proxy_config_anonymous()

### Community 22 - "Proxlyn"
Cohesion: 0.25
Nodes (8): Building Locally, CLI Proxy Verification, Governance and Workflow, Key Goals, Low-Resource Compilation, Prerequisites, Proxlyn, Repository Structure

### Community 27 - "DomainPattern"
Cohesion: 0.22
Nodes (9): 1. Overview, 2. Tooling and Provider Constraints, 3. Hardware and Resource Discipline, 4. Safety and System Boundaries, 5. Standardized Epistemic Classifications, 6.1. GitHub Actions Status vs. Commit Status API, 6.2. Engineering Self-Review Standards, 6. GitHub Quality Gate Verification and Review Standards (+1 more)

### Community 28 - "2. Profile Configuration Schema (`.ppx`) (`STATIC_BINARY_OBSERVATION`)"
Cohesion: 0.25
Nodes (7): 1. Objectives, 2. Testing Tiers, 3. Coverage and Quality Criteria, Testing Policy, Tier 1: Unit Tests, Tier 2: Protocol Integration Tests, Tier 3: System & Platform Tests (Future Milestones)

### Community 29 - "UnknownDestinationPolicy"
Cohesion: 0.14
Nodes (13): 1. Executive Summary, 2. Server Identity and MCP Registration, 3. Analysis Provider Diagnostic Matrix, 4.1. Tool Catalog Findings, 4.2. Tooling Strategy for Import & Certificate Verification, 4. REA Tool Catalog Verification & Specific Tooling Scope, 5.1. Probe Session Status, 5.2. Target Opening (+5 more)

### Community 30 - "The Atomic Task Lifecycle"
Cohesion: 0.17
Nodes (11): 1. Overview, 2.1. `<Options>` Section (`STATIC_BINARY_OBSERVATION`), 2.2. `<ProxyList>` Section (`STATIC_BINARY_OBSERVATION`), 2.3. `<ChainList>` Section (`STATIC_BINARY_OBSERVATION`), 2.4. `<RuleList>` Section and Routing Evaluation (`STATIC_BINARY_OBSERVATION` + `VENDOR_DOCUMENTATION`), 2. Profile Configuration Schema (`.ppx`) (`STATIC_BINARY_OBSERVATION`), 3.1. Kernel-Level Loop Prevention, 3.2. User-Mode Process Identification (`STATIC_BINARY_OBSERVATION` + `INFERENCE`) (+3 more)

### Community 31 - "Research Limitations, Tooling Constraints, and Epistemic Boundaries"
Cohesion: 0.29
Nodes (6): Changes, Documentation, Rationale, Risks, Summary, Validation

### Community 32 - "GIT_STRATEGY.md"
Cohesion: 0.33
Nodes (5): Allowed Write Scope (Docs & Graph Only), Execution Checklist (Run After Every Feature/Fix Task), Prohibited Actions, Proxlyn Documentation Maintainer Subagent, Strict File Ownership Boundaries

### Community 33 - "2. Testing Tiers"
Cohesion: 0.33
Nodes (5): Added, Changed, Changelog, Security, [Unreleased]

### Community 34 - "Proxlyn"
Cohesion: 0.33
Nodes (3): ProxyProtocol, HttpConnect, Socks5

### Community 35 - "PULL_REQUEST_TEMPLATE.md"
Cohesion: 0.33
Nodes (6): 1. Overview, 2. Trigger Strategy, 3. Quality Gate Pipeline, 4. Runner & Security Policies, 5. Branch Protection Requirements, CI/CD Architecture and Automation

### Community 37 - "[Unreleased]"
Cohesion: 0.33
Nodes (5): Credential Protection & Secret Lifecycle, Reporting a Vulnerability, Security Policy, Security Principles, Supported Versions

### Community 39 - "ProxyFailureError"
Cohesion: 0.40
Nodes (4): 1. Versioning Specification, 2. Release Lifecycle, 3. Signing and Security, Release Process

### Community 41 - "Security Policy"
Cohesion: 0.40
Nodes (4): 1. Overview, 2. Standardized Classification Schema, 3. Comparison Matrix, Proxifier vs. Proxlyn Feature and Behavioral Matrix

## Knowledge Gaps
- **52 isolated node(s):** `None`, `UsernamePassword`, `Socks5`, `HttpConnect`, `IntentionalIp` (+47 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 273 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ProxyConfig` connect `http_connect.rs` to `main.rs`, `rule.rs`, `socks5.rs`, `ProxySecret`, `TargetAddr`, `ProxyError`, `protocol.rs`?**
  _High betweenness centrality (0.058) - this node is a cross-community bridge._
- **What connects `None`, `UsernamePassword`, `Socks5` to the rest of the system?**
  _52 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `DestinationIdentity` be split into smaller, more focused modules?**
  _Cohesion score 0.06169772256728778 - nodes in this community are weakly interconnected._
- **Why does `DestinationIdentity` connect `DestinationIdentity` to `ProxySecret`, `rule.rs`, `ApplicationIdentity`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
- **Should `main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0855614973262032 - nodes in this community are weakly interconnected._
- **Why does `TargetAddr` connect `TargetAddr` to `address.rs`, `main.rs`, `rule.rs`, `socks5.rs`, `ProxySecret`, `http_connect.rs`, `ProxyError`, `protocol.rs`?**
  _High betweenness centrality (0.045) - this node is a cross-community bridge._
- **Should `rule.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05380333951762523 - nodes in this community are weakly interconnected._