# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Standardized `README.md` with badges, candid status/limitations, safety precautions, PowerShell/CMD quickstart, project layout table, and documentation index, and codified Semantic Versioning 2.0.0 (`https://semver.org/`) Git tagging rules in `AGENTS.md`, `.agents/rules/semver-tagging.md`, and `docs/engineering/RELEASE_PROCESS.md` (#56).
- Dual open-source license files (`LICENSE-MIT`, `LICENSE-APACHE`) matching `Cargo.toml` (`MIT OR Apache-2.0`) and Contributor Covenant v2.1 `CODE_OF_CONDUCT.md` (#50).
- `proxlyn-secrets` crate implementing persistent Windows Credential Manager (`WinCredStore`) and DPAPI (`DpapiStore`) secret stores returning zero-on-drop `ProxySecret` instances (`#33`).
- `proxlyn-windows` crate providing ABI-stable `ProxlynRedirectContextRaw` / `ProxlynRedirectContext`, Windows SDK WFP redirect IOCTLs (`SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`, `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT`, `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS`), `WfpSocketExt`, `resolve_process_path`, and `MockRedirectContextSource` (`#38`).
- KMDF Windows Filtering Platform (WFP) callout driver scaffold (`driver/ProxlynDrv/` with `driver.c`, `driver.h`, `shared_abi.h` 40-byte `PROXLYN_REDIRECT_CONTEXT` ABI, `ProxlynDrv.inf`, `ProxlynDrv.vcxproj`, and `driver/README.md`) (#39).
- RFC 7231 HTTP CONNECT client (`HttpConnectClient`) with zero-on-drop Basic authentication encoding, bounded 8 KiB response header parsing, and `ProxyProtocol` enum (`Socks5`, `HttpConnect`) (#37).
- Atomic MVP task plan (`docs/engineering/MVP_TASK_PLAN.md`) and multi-agent playbook (`docs/engineering/SUBAGENT_PLAYBOOK.md`) covering Milestones 3–6 (#35).
- Dedicated documentation maintainer subagent skill (`.agents/skills/proxlyn-doc-maintainer/SKILL.md`) (#35).
- Graphify knowledge graph integration (`graphify-out/`, `.agents/rules/graphify.md`, `.agents/workflows/graphify.md`) and mandatory post-task graph synchronization policy in `AGENTS.md` (#35).
- Zero-on-drop `ProxySecret` wrapper with redacted `Debug` output in `proxlyn-core` and zeroized RFC 1929 auth buffers in `Socks5Client` (#16).
- Interactive no-echo password prompting and `--password-stdin` support in `proxlyn-cli test-proxy` (#16).
- Incomplete destination semantics with `EndpointResolution` (`IntentionalIp` vs `MissingHostname`) and indeterminate domain rule handling preventing silent Direct leaks (#31).
- Recursive matcher validation across `PortMatcher`, `IpNetworkMatcher`, `DomainPattern`, and `ApplicationMatcher` closing public construction bypasses (#29).
- Pure, deterministic proxy failure decision engine (`RuleEngine::decide_proxy_failure` and `ProxyFailureError`) with cycle detection and explicit policy routing (#29).
- Configuration validation boundary (`RoutingPolicy::validate` and `RuleEngine::validate_configuration`) checking proxy references across default action, unknown destination policy, and fallback proxy (#29).
- Atomic configuration updates (`set_policy`, `set_rules`) and guarded proxy deregistration (`deregister_proxy`) preventing dangling proxy references (#29).
- Explicit administrative hostname provenance (`HostnameProvenance::AdminConfigured`) and authorized constructor (`HostnameObservation::new_admin_configured`) (#27).
- Validated rule configuration (`RuleValidationError`) rejecting empty names, invalid domain patterns, reversed or zero port ranges, invalid CIDR prefixes, and unregistered proxy IDs (#25).
- Upstream proxy pool registration via `ProxyRegistry` with validation during rule insertion (#25).
- Routing policies with explicit handling for ambiguous hostnames via `UnknownDestinationPolicy` (`FailClosed`, `BypassDirect`, `FallbackToDefault`, `RouteToProxy`) and upstream proxy failures via `ProxyFailurePolicy` (#25).
- Configurable wildcard domain matching semantics via `WildcardApexPolicy` (`IncludeApex` vs `SubdomainsOnly`) (#25).
- `ApplicationIdentity` with Windows-aware path normalization (case-folding, separator conversion, binary name extraction) and process ID attribution (#23).
- `HostnameObservation` with validated constructors (`new_client_declared`, `new_dns_correlated`, `new_untrusted`) establishing strict trust boundaries and rejecting forged confidence levels (#23).
- Redesigned `DestinationIdentity` to simultaneously retain both destination IP endpoints and observed hostnames, enabling concurrent IP/CIDR and domain evaluation (#23).
- `DestinationIdentity`, `HostnameConfidence`, and `HostnameProvenance` abstractions in `proxlyn-core` resolving the hostname-matching gap between transparent WFP interception and domain rules (#19).
- Rule evaluation engine (`RuleEngine`, `Rule`, `ApplicationMatcher`, `TargetMatcher`, `PortMatcher`, `RuleAction`) with deterministic first-match precedence and protection against false domain matching on shared IPs (#19).
- Reverse-engineering research suite utilizing REA MCP and GNU objdump to analyze Proxifier PE binaries, WFP callout driver, and XML profiles (#13).
- Architecture Decision Records `ADR-0002` (Dual-component WFP interception, original destination recovery, and loop prevention) and `ADR-0003` (CLI and config credential protection).
- Command-line diagnostic tool `proxlyn-cli test-proxy` for verifying upstream proxy connectivity and measuring handshake latency (#6).
- Deterministic in-process mock SOCKS5 integration test suite covering IPv4/domain connect, auth success/failure, and server error replies (#5).
- RFC 1928 SOCKS5 client with method negotiation, RFC 1929 username/password subnegotiation, and CONNECT request framing (`Socks5Client`) (#4).
- Core proxy protocol abstractions (`ProxyClient`, `ProxyConfig`, `ProxyAuth`), target address parsing (`TargetAddr`), and error types (`ProxyError`) (#3).
- Minimal Rust workspace containing `proxlyn-core` and `proxlyn-cli` with low-resource compilation profiles (#2).
- Repository governance, engineering strategy, and CI/CD quality gates.
- Persistent agent guidelines in `AGENTS.md`.
- Architecture Decision Record `ADR-0001` establishing the native Rust and Win32 architecture.
- GitHub issue templates, pull request template, and Dependabot configuration.

### Changed
- Corrected `FwpsApplyModifiedLayerData0` documentation in `ADR-0002` and `PROXLYN_GAP_ANALYSIS.md` to reflect `void` return type per Microsoft WDK specifications (#31).
- Documented remaining architectural limitations including textual application identity, pure failure decisions vs live health monitoring, and pure rule engine scope (#31).
- Clarified WFP `localRedirectContext` ownership transfer to WFP upon flow modification and distinguished terminating callouts from inspection callouts in `ADR-0002` (#21).
- Clarified KMDF lifecycle management benefits and emergency watchdog status in `ADR-0002` (#21).
- Corrected WFP API identifiers in `ADR-0002`, `overview.md`, and gap analysis (`remoteAddressAndPort`, `localRedirectTargetPID`, `localRedirectHandle`, removing nonexistent `FWP_ACTION_REDIRECT`, `localRedirectAddress`, `localRedirectPort`) (#19).
- Reconciled PE import table counts in `PROXIFIER_NATIVE_ANALYSIS.md` to match exact binary extraction counts (26 `fwpkclnt.sys`, 15 `ntoskrnl.exe`, 7 `NDIS.SYS`, 4 `WDFLDR.SYS`, 3 `WppRecorder.sys`) (#19).
- Documented WDM vs KMDF driver framework selection, driver lifecycle/fail-safe watchdog, and GitHub Check Runs vs legacy status verification in `ADR-0002` and research docs (#19).
- Corrected WFP architecture in `ADR-0002` and gap analysis to a dual-component model (KMDF callout driver + user-mode proxy service) adhering to Microsoft WFP specifications (#17).
- Clarified original destination recovery via `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT` and loop prevention via `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` (#17).
- Documented verified complete PE import tables for `ProxifierDrv.sys` and `Proxifier.exe`, Authenticode signature validation, and standardized evidence classifications (#17).
- Documented REA MCP catalog tooling scope in `REA_SETUP_AND_VALIDATION.md` clarifying the absence of `inspect_pe_imports` and recording verified objdump invocations (#17).

### Removed
- Removed third-party binary research documents (`docs/research/`) and updated architectural documentation references to rely solely on public RFCs and official Microsoft WDK/WFP specifications in preparation for clean-room public release (#52).

### Security
- Hardened `TargetAddr::from_host_and_port`, `TargetAddr::validate`, `HttpConnectClient`, and `Socks5Client` to reject control characters (`\r`, `\n`, `\0`), whitespace, and invalid URI authority delimiters in domain names, preventing HTTP CONNECT CRLF injection and request smuggling (#51).
- Added GitHub Actions `Security` workflow (`.github/workflows/security.yml`) and `.gitleaks.toml` configuration for automated SHA-256 verified Gitleaks secret scanning (`v8.30.1`, full git history and working tree) and `cargo-audit` RustSec dependency auditing on push, pull requests, and weekly schedules (#48).
- Closed trust escalation loophole in `HostnameObservation::new` where `HostnameProvenance::Manual` could self-assign `ClientDeclared` or `Correlated` confidence, constraining unverified manual observations to `Untrusted` (#27).
- Documented boundary between routing eligibility and cryptographic server identity authentication (#27).
- Added secure proxy password fallback via `PROXLYN_PROXY_PASSWORD` environment variable and security warnings when credentials are provided as command-line arguments (#12).
