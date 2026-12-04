# Graph Report - 52-clean-room-public-docs  (2026-12-04)

## Corpus Check
- 55 files · ~36,545 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 8 file(s) not represented in the graph (top: (none) 5, .toml 1, .inf 1)

## Summary
- 840 nodes · 1468 edges · 61 communities (52 shown, 9 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS · INFERRED: 6 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `77424b36`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- DestinationIdentity
- proxlyn-windows/src/lib.rs
- main.rs
- .new
- steps
- dpapi.rs
- socks5.rs
- proxlyn-core/src/lib.rs
- ProxySecret
- bug_report.yml
- feature_request.yml
- http_connect.rs
- TargetAddr
- ProxyError
- secrets_integration.rs
- Git & GitHub Engineering Strategy
- updates
- contact_links
- AGENTS.md Operating Guidelines
- proxlyn-core
- steps
- The Atomic Task Lifecycle
- _DEVICE_CONTEXT
- RuleValidationError
- _PROXLYN_REDIRECT_CONTEXT
- http_connect_integration.rs
- 2. Testing Tiers
- PULL_REQUEST_TEMPLATE.md
- Proxlyn Documentation Maintainer Subagent
- [Unreleased]
- driver.c
- CI/CD Architecture and Automation
- ioctl_abi_tests.rs
- Security Policy
- GIT_STRATEGY.md
- winsock.rs
- Proxlyn Kernel Callout Driver (`ProxlynDrv.sys`)
- Contributor Covenant Code of Conduct
- MockRedirectContextSource
- DomainPattern
- ProxlynRedirectContextRaw
- ApplicationIdentity
- rule.rs
- UnknownDestinationPolicy
- ProxyFailureError
- ProxlynRedirectContext
- PortMatcher
- CredentialManagerStore
- ProxyConfig
- Proxlyn
- SecretError
- credman.rs
- WfpSocketExt
- _PROXLYN_DRIVER_STATS
- Architecture Overview
- driver.h
- ProxyProtocol
- shared_abi.h
- Release Process

## God Nodes (most connected - your core abstractions)
1. `DestinationIdentity` - 39 edges
2. `RuleValidationError` - 30 edges
3. `ProxySecret` - 28 edges
4. `TargetAddr` - 27 edges
5. `ProxyError` - 26 edges
6. `ProxyConfig` - 24 edges
7. `IdentityError` - 23 edges
8. `HostnameObservation` - 19 edges
9. `_DEVICE_CONTEXT` - 19 edges
10. `ProxlynRedirectContext` - 18 edges

## Surprising Connections (you probably didn't know these)
- `DestinationIdentity` --modeled_by--> `ADR-0002 WFP Interception & Loop Prevention`  [EXTRACTED]
  crates/proxlyn-core/src/identity.rs → docs/architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md
- `ProxySecret` --enforces--> `ADR-0003 Credential Protection & WinCred`  [EXTRACTED]
  crates/proxlyn-core/src/protocol.rs → docs/architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md
- `Socks5Client` --implements--> `Architecture Overview`  [EXTRACTED]
  crates/proxlyn-core/src/socks5.rs → docs/architecture/overview.md
- `test_process_path_resolution()` --calls--> `resolve_process_path()`  [INFERRED]
  crates/proxlyn-windows/tests/ioctl_abi_tests.rs → crates/proxlyn-windows/src/redirect_context.rs
- `AGENTS.md Operating Guidelines` --governs--> `MVP Atomic Task Plan (M3-M6)`  [EXTRACTED]
  AGENTS.md → docs/engineering/MVP_TASK_PLAN.md

## Import Cycles
- None detected.

## Communities (61 total, 9 thin omitted)

### Community 0 - "DestinationIdentity"
Cohesion: 0.06
Nodes (25): DestinationIdentity, EndpointResolution, IntentionalIp, MissingHostname, HostnameConfidence, ClientDeclared, Correlated, Untrusted (+17 more)

### Community 1 - "proxlyn-windows/src/lib.rs"
Cohesion: 0.36
Nodes (4): AF_INET, AF_INET6, SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT, SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS

### Community 2 - "main.rs"
Cohesion: 0.09
Nodes (17): Cli, Commands, TestProxy, Version, main(), read_password_from_stdin(), resolve_proxy_password(), resolve_proxy_password_with() (+9 more)

### Community 3 - ".new"
Cohesion: 0.21
Nodes (17): ConnectionContext<'a>, dummy_proxy(), RuleAction, Block, Direct, Proxy, test_application_identity_path_and_name_matching(), test_configuration_update_atomicity_and_deregistration() (+9 more)

### Community 4 - "steps"
Cohesion: 0.08
Nodes (27): jobs, metadata, rust-checks, name, runs-on, steps, name, on (+19 more)

### Community 6 - "socks5.rs"
Cohesion: 0.08
Nodes (23): ATYP_DOMAIN, ATYP_IPV4, ATYP_IPV6, AUTH_METHOD_NO_ACCEPTABLE, AUTH_METHOD_NO_AUTH, AUTH_METHOD_USER_PASS, CMD_CONNECT, REP_ADDRESS_NOT_SUPPORTED (+15 more)

### Community 7 - "proxlyn-core/src/lib.rs"
Cohesion: 0.15
Nodes (15): test_core_version(), version(), ApplicationMatcher, Any, BinaryName, FullPath, ConnectionContext, MatchOutcome (+7 more)

### Community 8 - "ProxySecret"
Cohesion: 0.20
Nodes (4): ProxySecret, test_proxy_config_with_auth(), test_proxy_secret_debug_redacted(), DpapiStore

### Community 9 - "bug_report.yml"
Cohesion: 0.14
Nodes (13): description, label, value, body, attributes, id, type, validations (+5 more)

### Community 10 - "feature_request.yml"
Cohesion: 0.14
Nodes (13): description, label, value, body, attributes, id, type, validations (+5 more)

### Community 11 - "http_connect.rs"
Cohesion: 0.18
Nodes (16): BASE64_ALPHABET, base64_encode(), MAX_HEADER_SIZE, parse_status_code(), read_response_headers(), test_base64_encode_credentials(), test_base64_encode_rfc4648_test_vectors(), test_build_connect_request_anonymous() (+8 more)

### Community 12 - "TargetAddr"
Cohesion: 0.13
Nodes (5): TargetAddr, Domain, Ip, test_reject_crlf_and_smuggling_characters(), validate_domain_name()

### Community 13 - "ProxyError"
Cohesion: 0.25
Nodes (9): ProxyError, AuthenticationFailed, ConnectionRefused, InvalidAddress, Io, ProtocolError, Timeout, test_error_display() (+1 more)

### Community 14 - "secrets_integration.rs"
Cohesion: 0.16
Nodes (3): CredentialCleanupGuard, test_credman_roundtrip_with_raii_cleanup(), test_credman_update_existing()

### Community 15 - "Git & GitHub Engineering Strategy"
Cohesion: 0.11
Nodes (19): 1. Overview and Core Principles, 2. Repository Governance, 3. Branching Model and Naming Conventions, 4. Git Worktree Lifecycle, 5. Conventional Commits Specification, 6. Pull Request Policy, 7. Mandatory CI/CD Gates, 8. Rollback and Hotfix Procedures (+11 more)

### Community 16 - "updates"
Cohesion: 0.25
Nodes (7): interval, updates, directory, open-pull-requests-limit, package-ecosystem, schedule, version

### Community 17 - "contact_links"
Cohesion: 0.33
Nodes (5): blank_issues_enabled, contact_links, about, name, url

### Community 19 - "AGENTS.md Operating Guidelines"
Cohesion: 1.00
Nodes (3): AGENTS.md Operating Guidelines, MVP Atomic Task Plan (M3-M6), Subagent & Doc-Maintainer Playbook

### Community 20 - "proxlyn-core"
Cohesion: 0.50
Nodes (4): proxlyn-cli, proxlyn-core, proxlyn-secrets, proxlyn-windows

### Community 21 - "steps"
Cohesion: 0.07
Nodes (30): name, runs-on, steps, GITLEAKS_SHA256, GITLEAKS_VERSION, env, name, runs-on (+22 more)

### Community 22 - "The Atomic Task Lifecycle"
Cohesion: 0.18
Nodes (11): Step 10: Squash Merge and Cleanup, Step 1: Issue Intake and Scope Definition, Step 2: Worktree Creation, Step 3: Incremental Implementation, Step 4: Documentation Synchronization, Step 5: Local Quality Verification, Step 6: Commit, Step 7: Push & Open Pull Request (+3 more)

### Community 23 - "_DEVICE_CONTEXT"
Cohesion: 0.11
Nodes (12): _DEVICE_CONTEXT, ActiveRedirects, CalloutIdV4, CalloutIdV6, ConfigLock, LocalProxyPortV4, LocalProxyPortV6, ProxyServicePid (+4 more)

### Community 24 - "RuleValidationError"
Cohesion: 0.18
Nodes (10): ProxyRegistry, RoutingPolicy, RuleEngine, RuleValidationError, DanglingProxyReference, EmptyRuleName, InvalidApplication, ReversedPortRange (+2 more)

### Community 25 - "_PROXLYN_REDIRECT_CONTEXT"
Cohesion: 0.22
Nodes (7): _PROXLYN_REDIRECT_CONTEXT, AddressFamily, DestinationIp, DestinationPort, FlowId, ProcessId, RedirectFlags

### Community 26 - "http_connect_integration.rs"
Cohesion: 0.15
Nodes (15): read_http_request(), test_http_connect_basic_auth_failure_407(), test_http_connect_basic_auth_success(), test_http_connect_connection_refused_codes(), test_http_connect_ipv6_target_handshake(), test_http_connect_oversized_header_rejection(), test_http_connect_pipelined_byte_preservation(), test_http_connect_success_200_ok() (+7 more)

### Community 28 - "2. Testing Tiers"
Cohesion: 0.25
Nodes (7): 1. Objectives, 2. Testing Tiers, 3. Coverage and Quality Criteria, Testing Policy, Tier 1: Unit Tests, Tier 2: Protocol Integration Tests, Tier 3: System & Platform Tests (Future Milestones)

### Community 31 - "PULL_REQUEST_TEMPLATE.md"
Cohesion: 0.29
Nodes (6): Changes, Documentation, Rationale, Risks, Summary, Validation

### Community 32 - "Proxlyn Documentation Maintainer Subagent"
Cohesion: 0.33
Nodes (5): Allowed Write Scope (Docs & Graph Only), Execution Checklist (Run After Every Feature/Fix Task), Prohibited Actions, Proxlyn Documentation Maintainer Subagent, Strict File Ownership Boundaries

### Community 33 - "[Unreleased]"
Cohesion: 0.29
Nodes (6): Added, Changed, Changelog, Removed, Security, [Unreleased]

### Community 34 - "driver.c"
Cohesion: 0.25
Nodes (12): DriverEntry(), ProxlynAleConnectRedirectClassifyV4(), ProxlynAleConnectRedirectClassifyV6(), ProxlynAleConnectRedirectFlowDeleteV4(), ProxlynAleConnectRedirectFlowDeleteV6(), ProxlynAleConnectRedirectNotifyV4(), ProxlynAleConnectRedirectNotifyV6(), ProxlynEvtDeviceAdd() (+4 more)

### Community 35 - "CI/CD Architecture and Automation"
Cohesion: 0.18
Nodes (9): 1. Overview, 2. Trigger Strategy, 3. Quality Gate Pipeline (`.github/workflows/ci.yml`), 4. Security Verification Pipeline (`.github/workflows/security.yml`), 5. Runner & Security Policies, 6. Branch Protection Requirements, CI/CD Architecture and Automation, Contents (+1 more)

### Community 37 - "Security Policy"
Cohesion: 0.33
Nodes (5): Credential Protection & Secret Lifecycle, Reporting a Vulnerability, Security Policy, Security Principles, Supported Versions

### Community 38 - "GIT_STRATEGY.md"
Cohesion: 0.29
Nodes (4): Code of Conduct & Operating Standards, Contributing to Proxlyn, Development Process, Development Workflow

### Community 39 - "winsock.rs"
Cohesion: 0.17
Nodes (7): SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS, LiveRedirectSource, query_socket_redirect_context(), query_socket_redirect_records(), set_socket_redirect_records(), T, test_wfp_socket_ext_on_standard_socket()

### Community 40 - "Proxlyn Kernel Callout Driver (`ProxlynDrv.sys`)"
Cohesion: 0.12
Nodes (15): 1.1. Dual-Component System Model, 1. Overview and Architecture, 2. Clean-Room Design Justification, 3.1. 40-Byte Layout Table, 3.2. WFP Winsock IOCTL Codes, 3. ABI Specification & Memory Layout, 4. Memory Ownership Rules (WFP Lifetime), 5. Build Requirements (+7 more)

### Community 41 - "Contributor Covenant Code of Conduct"
Cohesion: 0.22
Nodes (7): Attribution, Contributor Covenant Code of Conduct, Enforcement, Enforcement Responsibilities, Our Pledge, Our Standards, Scope

### Community 42 - "MockRedirectContextSource"
Cohesion: 0.15
Nodes (3): LiveRedirectSource<T>, MockRedirectContextSource, RedirectContextSource

### Community 43 - "DomainPattern"
Cohesion: 0.23
Nodes (9): DomainPattern, Any, Exact, Wildcard, InvalidDomainPattern, test_wildcard_apex_domain_semantics(), WildcardApexPolicy, IncludeApex (+1 more)

### Community 44 - "ProxlynRedirectContextRaw"
Cohesion: 0.23
Nodes (4): ProxlynRedirectContextRaw, RedirectContextError, BufferTooSmall, UnsupportedAddressFamily

### Community 45 - "ApplicationIdentity"
Cohesion: 0.18
Nodes (3): ApplicationIdentity, normalize_windows_path(), test_application_identity_windows_normalization()

### Community 46 - "rule.rs"
Cohesion: 0.20
Nodes (7): IpNetworkMatcher, Exact, Ipv4Net, Ipv6Net, InvalidCidr, Domain, test_direct_matcher_validation_bypasses_caught()

### Community 47 - "UnknownDestinationPolicy"
Cohesion: 0.18
Nodes (10): ProxyFailurePolicy, BypassDirect, FailClosed, FallbackProxy, test_dangling_proxy_reference_locations(), UnknownDestinationPolicy, BypassDirect, FailClosed (+2 more)

### Community 48 - "ProxyFailureError"
Cohesion: 0.53
Nodes (5): ProxyFailureError, FailClosed, FallbackCycle, FallbackUnavailable, UnregisteredProxy

### Community 50 - "PortMatcher"
Cohesion: 0.40
Nodes (4): PortMatcher, Any, Range, Single

### Community 52 - "ProxyConfig"
Cohesion: 0.13
Nodes (7): HttpConnectClient, ProxyAuth, None, UsernamePassword, ProxyClient, ProxyConfig, test_proxy_config_anonymous()

### Community 53 - "Proxlyn"
Cohesion: 0.22
Nodes (9): Building Locally, CLI Proxy Verification, Community & License, Governance and Workflow, Key Goals, Low-Resource Compilation, Prerequisites, Proxlyn (+1 more)

### Community 54 - "SecretError"
Cohesion: 0.25
Nodes (5): SecretError, CredManError, DpapiError, InvalidSecret, Io

### Community 57 - "_PROXLYN_DRIVER_STATS"
Cohesion: 0.22
Nodes (7): _PROXLYN_DRIVER_STATS, ActiveRedirectedFlows, LocalProxyPortV4, LocalProxyPortV6, RegisteredProxyPid, TotalConnectionsBypassed, TotalConnectionsRedirected

### Community 58 - "Architecture Overview"
Cohesion: 0.50
Nodes (4): ADR-0001 Native Rust & Win32, ADR-0002 WFP Interception & Loop Prevention, ADR-0003 Credential Protection & WinCred, Architecture Overview

### Community 61 - "ProxyProtocol"
Cohesion: 0.33
Nodes (3): ProxyProtocol, HttpConnect, Socks5

### Community 62 - "shared_abi.h"
Cohesion: 0.33
Nodes (4): PPROXLYN_DRIVER_STATS, PPROXLYN_REDIRECT_CONTEXT, PROXLYN_DRIVER_STATS, PROXLYN_REDIRECT_CONTEXT

### Community 63 - "Release Process"
Cohesion: 0.40
Nodes (4): 1. Versioning Specification, 2. Release Lifecycle, 3. Signing and Security, Release Process

## Knowledge Gaps
- **81 isolated node(s):** `proxlyn-cli`, `Version`, `TestProxy`, `Io`, `ProtocolError` (+76 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 373 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **9 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ProxySecret` connect `ProxySecret` to `main.rs`, `dpapi.rs`, `socks5.rs`, `proxlyn-core/src/lib.rs`, `http_connect.rs`, `ProxyError`, `secrets_integration.rs`, `CredentialManagerStore`, `ProxyConfig`, `credman.rs`, `Architecture Overview`, `proxlyn-secrets/src/lib.rs`, `ProxyProtocol`?**
  _High betweenness centrality (0.101) - this node is a cross-community bridge._
- **What connects `proxlyn-cli`, `Version`, `TestProxy` to the rest of the system?**
  _81 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `DestinationIdentity` be split into smaller, more focused modules?**
  _Cohesion score 0.06308610400682012 - nodes in this community are weakly interconnected._
- **Why does `DestinationIdentity` connect `DestinationIdentity` to `Architecture Overview`, `.new`, `rule.rs`, `proxlyn-core/src/lib.rs`?**
  _High betweenness centrality (0.039) - this node is a cross-community bridge._
- **Should `main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0855614973262032 - nodes in this community are weakly interconnected._
- **Why does `ProxyConfig` connect `ProxyConfig` to `main.rs`, `.new`, `socks5.rs`, `proxlyn-core/src/lib.rs`, `ProxySecret`, `http_connect.rs`, `TargetAddr`, `ProxyError`, `rule.rs`, `RuleValidationError`, `http_connect_integration.rs`?**
  _High betweenness centrality (0.039) - this node is a cross-community bridge._
- **Should `steps` be split into smaller, more focused modules?**
  _Cohesion score 0.082010582010582 - nodes in this community are weakly interconnected._