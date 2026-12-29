# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- Modernized GitHub Actions workflows with `concurrency` cancellation and `timeout-minutes` across `ci.yml`, `security.yml`, `driver-wdk.yml`, `docs-ci.yml`, and `release.yml`, made `Docs CI / docs-check` run unconditionally on every PR/push to `main`, expanded `Metadata & Validation` required workflow/runbook checks, added idempotent `Release / Sync Version Metadata to main` PR automation, and updated `docs/engineering/CI_CD.md` (#97).

## [1.0.0] - 2026-12-29

### Added
- WDK NuGet CI workflow (`.github/workflows/driver-wdk.yml`, `driver/ProxlynDrv/packages.config`, `driver/ProxlynDrv/Directory.Build.props`) building `ProxlynDrv.sys` (`Debug|x64` and `Release|x64`) with `/W4 /WX` and PREfast `/analyze` on `windows-latest`, companion `ALE_FLOW_ESTABLISHED_V4/V6` flow-closure tracking (`PROXLYN_TRACKED_FLOW_CONTEXT`, pairing `ProxlynWatchdogTryEnterRedirect`/`OnRedirectComplete` and `ActiveRedirects` with zero heap allocation), `RedirectFlags` `u64` ABI reconciliation in `crates/proxlyn-windows` matching `shared_abi.h`, and release packaging for both `proxlyn-cli.exe` and `proxlyn-service.exe` in `.github/workflows/release.yml` (#92).
- Management subcommands in `proxlyn-cli` (`profile validate <path>`, `cred set|delete|status <proxy-id>`, and `service ping|status|reload|telemetry [--pipe-name <pipe>]`) with secret-safe password resolution (`ADR-0003`), Tier 1/Tier 2 tests (`AC-CLI-001`–`AC-CLI-010`), and `docs/specs/management-cli-spec.md` (#88).
- Lock-free, non-paged fail-safe watchdog bypass (`driver/ProxlynDrv/watchdog.{h,c}`) wired into `driver.{h,c}` (device file create/close liveness tracking and heartbeat refresh on valid control IOCTLs), `callout.c` (fail-open `ProxlynWatchdogShouldBypass` guard on `ALE_CONNECT_REDIRECT_V4/V6`), `ProxlynDrv.vcxproj`, `docs/engineering/DRIVER_TESTING_RUNBOOK.md`, and `docs/specs/driver-watchdog-spec.md` (`AC-WDG-001`–`AC-WDG-008`) (#87).
- Extracted WFP `ALE_CONNECT_REDIRECT_V4/V6` callout registration, teardown, and classification handlers into `driver/ProxlynDrv/callout.{h,c}` with `ConfigLock` config snapshotting, `inMetaValues->redirectRecords` loop prevention, `ExAllocatePool2`/`NonPagedPoolNx` allocation (pre-acquire with pre-apply error cleanup), defensive `classifyOut`/right/null guards, underflow-safe `ActiveRedirects` decrement, single-TU GUID definitions, and `docs/specs/driver-callouts-spec.md` (`AC-DRV-001`–`AC-DRV-008`) (#86).
- `proxlyn-service` crate (`proxlyn-service.exe`) implementing the headless Windows Service runner (SCM + `--console` / `--mock-wfp`), dynamic BFE WFP filter manager (`FWPM_SESSION_FLAG_DYNAMIC`), `\\.\ProxlynDrv` IOCTL/watchdog heartbeat channel matching `driver/ProxlynDrv/shared_abi.h`, DACL-hardened Named Pipe IPC (`\\.\pipe\proxlyn`, `D:P(A;;GA;;;SY)(A;;GA;;;BA)`, bounded 64 KiB TOML frames for `Ping`/`Status`/`Reload`/`Telemetry`), Tier 1/Tier 2 tests (`AC-SVC-001`–`AC-SVC-012`), and `docs/specs/windows-service-spec.md` (#84).
- Declarative TOML profile configuration loader (`crates/proxlyn-core/src/config.rs`, `schema_version = 1`), recursive plaintext-secret rejection (`ADR-0003`), OS-agnostic `CredentialResolver` / `NoopCredentialResolver`, dry-run validation (`validate_str` / `validate_file`), atomic full-configuration reload (`RuleEngine::apply_configuration`, `CompiledProfile::apply_to`, `reload_rule_engine_from_*`), Tier 1/Tier 2 tests (`AC-CFG-001`–`AC-CFG-012`), and `docs/specs/toml-profile-config-spec.md` (#82).
- `DnsCorrelator` (RFC 2544 `198.18.0.0/15` synthetic carrier IP allocator with bounded LRU + TTL eviction implementing `DestinationResolver`), compact RFC 1035 loopback UDP `DnsProxyServer` (`A` -> synthetic IPv4, `AAAA` -> `NOERROR` empty answer), `RouterError::UnresolvableSyntheticIp` direct-dial guard in `LoopbackRouter`, Tier 1/Tier 2 deterministic tests (`AC-DNS-001`–`AC-DNS-012`), and `docs/specs/dns-synthetic-ip-spec.md` (#80).
- `proxlyn-router` crate (`#![deny(unsafe_code)]`) implementing `LoopbackRouter`, `RedirectRuntime` (`WfpRedirectRuntime` pre-connect `TcpSocket` tagging on Windows), `DestinationResolver` extension seam, `relay_bidirectional` (fixed 16 KiB per-direction buffers, half-close, activity-resetting idle timeout), bounded concurrency, graceful shutdown, and atomic `RwLock<RuleEngine>` reloads with Tier 1/Tier 2 deterministic loopback tests (`AC-001`–`AC-015`) (#78).
- `ProxyConfig::protocol` (defaulting to `ProxyProtocol::Socks5` for backward compatibility) with protocol-aware constructors and `RuleEngine::proxy_registry()` / `get_proxy()` getters in `proxlyn-core` (#78).
- `ADR-0004` and loopback router product/technical specifications under `docs/specs/` (#78).
- `--protocol <socks5|http>` flag on `proxlyn-cli test-proxy` (defaulting to `socks5`) exposing `HttpConnectClient` alongside `Socks5Client` with shared password resolution and loopback mock tests (#76).
- Spec-Driven Development (SDD) workflow skill (`.agents/skills/sdd-workflow/`), slash-command workflows (`.agents/workflows/`), critical-module guardrails (`.agents/rules/critical-modules.md`), and `docs/specs/`, `docs/plans/`, and `docs/archive/tracking/` directories aligned with Proxlyn's existing documentation layout (#74).
- Automated `Docs CI` GitHub Actions workflow (`.github/workflows/docs-ci.yml`) running `markdownlint-cli2` (`.markdownlint-cli2.jsonc`) and `lychee` link verification (`.lychee.toml`) (#74).
- `deny.toml` and `cargo-deny` (`licenses`, `bans`, `sources`) verification in `.github/workflows/security.yml` and `.github/workflows/release.yml` (#60).

### Changed
- Refined root `AGENTS.md` with explicit Cargo verification commands, architecture map, 3-tier operational boundaries, and post-compaction re-read rules; added valid YAML frontmatter to `.agents/rules/semver-tagging.md`; extended `.agents/skills/proxlyn-doc-maintainer/SKILL.md`, `docs/README.md`, `docs/engineering/DEVELOPMENT_WORKFLOW.md`, and `docs/engineering/CI_CD.md` (#74).
- Rewrote `README.md` with top-level status table, consolidated limitations/non-goals, safe PowerShell credential examples (`Read-Host -AsSecureString`), `RuleEngine` API snippet, Mermaid architecture diagram, driver signing/HVCI notes, and standard Rust dual-license text (#61).
- Updated `ADR-0001`, `ADR-0002` (adding WinDivert/Wintun rationale, HVCI, and WHQL/attestation signing path), `ADR-0003`, `driver/README.md` (aligning TCP-only scope), `SECURITY.md`, `CONTRIBUTING.md`, `CI_CD.md`, `RELEASE_PROCESS.md`, and `MVP_TASK_PLAN.md` (#61).
- Updated HTTP CONNECT protocol documentation references from obsoleted RFC 7231 to RFC 9110 (§9.3.6) and RFC 9112 (#60).

### Removed
- Removed generated `graphify-out/` artifacts from Git tracking (now gitignored as local-only), `docs/engineering/SUBAGENT_PLAYBOOK.md`, and legacy `.agents/workflows/graphify.md` (#61).
- Removed the deprecated `--password` CLI flag from `proxlyn-cli test-proxy` in favor of interactive no-echo prompting, `--password-stdin`, and `PROXLYN_PROXY_PASSWORD` (#60).

### Security
- Hardened Win32 FFI pointer handling in `proxlyn-secrets` (`CredGuard` using `NonNull<CREDENTIALW>` with explicit post-`CredReadW` null checks, and non-null slice guards in `DpapiStore`), resolving CodeQL `rust/access-invalid-pointer` (#68).

## [0.3.0-beta.1] - 2026-12-04

### Added
- Automated GitHub Actions release workflow (`.github/workflows/release.yml`) building Windows x64 release binaries, verifying SemVer 2.0.0 tag and `Cargo.toml` alignment, enforcing `CI` and `Security` gates, generating `SHA256SUMS.txt`, and publishing GitHub Releases with automatic pre-release detection (#58).
- Standardized `README.md` with CI/Security/License/Platform/Stack badges, candid status/limitations, safety precautions, PowerShell/CMD quickstart, project layout table, and documentation index, plus codified Semantic Versioning 2.0.0 (`https://semver.org/`) Git tagging rules in `AGENTS.md`, `.agents/rules/semver-tagging.md`, and `docs/engineering/RELEASE_PROCESS.md` (#56).
- Dual open-source license files (`LICENSE-MIT`, `LICENSE-APACHE`) matching `Cargo.toml` (`MIT OR Apache-2.0`) and Contributor Covenant v2.1 `CODE_OF_CONDUCT.md` (#50).

### Changed
- Updated `uuid` (`1.29.2` -> `1.29.3`), `zeroize` (`1.9.1` -> `1.9.2`), and `clap` (`4.6.7` -> `4.6.10`) in `Cargo.lock` (#45, #46, #47).
- Updated `proxlyn-core` version unit test to validate against `env!("CARGO_PKG_VERSION")` cleanly across SemVer increments (#58).

### Removed
- Removed third-party binary research documents (`docs/research/`) and updated architectural documentation references to rely solely on public RFCs and official Microsoft WDK/WFP specifications in preparation for clean-room public release (#52).

### Security
- Hardened `TargetAddr::from_host_and_port`, `TargetAddr::validate`, `HttpConnectClient`, and `Socks5Client` to reject control characters (`\r`, `\n`, `\0`), whitespace, and invalid URI authority delimiters in domain names, preventing HTTP CONNECT CRLF injection and request smuggling (#51).
- Added GitHub Actions `Security` workflow (`.github/workflows/security.yml`) and `.gitleaks.toml` configuration for automated SHA-256 verified Gitleaks secret scanning (`v8.30.1`, full git history and working tree) and `cargo-audit` RustSec dependency auditing on push, pull requests, and weekly schedules (#48).

## [0.3.0-alpha.1] - 2026-11-15

### Added
- `proxlyn-secrets` crate implementing persistent Windows Credential Manager (`CredentialManagerStore`) and DPAPI (`DpapiStore`) secret stores returning zero-on-drop `ProxySecret` instances (#33).
- `proxlyn-windows` crate providing ABI-stable `ProxlynRedirectContextRaw` / `ProxlynRedirectContext`, Windows SDK WFP redirect IOCTLs (`SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`, `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT`, `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS`), `WfpSocketExt`, `resolve_process_path`, and `MockRedirectContextSource` (#38).
- KMDF Windows Filtering Platform (WFP) callout driver scaffold (`driver/ProxlynDrv/` with `driver.c`, `driver.h`, `shared_abi.h` 40-byte `PROXLYN_REDIRECT_CONTEXT` ABI, `ProxlynDrv.inf`, `ProxlynDrv.vcxproj`, and `driver/README.md`) (#39).
- RFC 7231 HTTP CONNECT client (`HttpConnectClient`) with zero-on-drop Basic authentication encoding, bounded 8 KiB response header parsing, deterministic mock integration tests, and `ProxyProtocol` enum (`Socks5`, `HttpConnect`) (#37).
- Atomic MVP task plan (`docs/engineering/MVP_TASK_PLAN.md`), multi-agent playbook (`docs/engineering/SUBAGENT_PLAYBOOK.md`), dedicated documentation maintainer skill, and Graphify knowledge graph integration (`graphify-out/`) (#35).
- Zero-on-drop `ProxySecret` wrapper with redacted `Debug` output in `proxlyn-core`, zeroized RFC 1929 auth buffers in `Socks5Client`, interactive no-echo password prompting, `--password-stdin` support in `proxlyn-cli test-proxy`, and `ADR-0003` (#16).

### Changed
- Upgraded `actions/checkout` from `v4` to `v7` in CI (#1).

## [0.2.0-alpha.1] - 2026-11-01

### Added
- Incomplete destination semantics with `EndpointResolution` (`IntentionalIp` vs `MissingHostname`) and indeterminate domain rule handling preventing silent Direct leaks (#31).
- Recursive matcher validation across `PortMatcher`, `IpNetworkMatcher`, `DomainPattern`, and `ApplicationMatcher`, plus deterministic proxy failure decision engine (`RuleEngine::decide_proxy_failure`, `ProxyFailureError`), configuration validation boundary (`RoutingPolicy::validate`, `RuleEngine::validate_configuration`), atomic updates (`set_policy`, `set_rules`), and guarded `deregister_proxy` (#29).
- Explicit administrative hostname provenance (`HostnameProvenance::AdminConfigured`) and authorized constructor (`HostnameObservation::new_admin_configured`) (#27).
- Validated rule configuration (`RuleValidationError`), `ProxyRegistry`, `UnknownDestinationPolicy`, `ProxyFailurePolicy`, and configurable `WildcardApexPolicy` (#25).
- `ApplicationIdentity` with Windows-aware path normalization, `HostnameObservation` trust boundaries, and redesigned `DestinationIdentity` retaining both IP endpoints and observed hostnames (#23).
- Rule evaluation engine (`RuleEngine`, `Rule`, `ApplicationMatcher`, `TargetMatcher`, `PortMatcher`, `RuleAction`) with deterministic first-match precedence (#19).
- Architecture Decision Record `ADR-0002` specifying dual-component WFP interception (`FWPM_LAYER_ALE_CONNECT_REDIRECT_V4/V6`), original destination recovery, context ownership transfer, KMDF lifecycle, and loop prevention (#17, #19, #21, #31).

### Security
- Closed trust escalation loophole in `HostnameObservation::new` constraining unverified manual observations to `Untrusted`, and documented the boundary between routing eligibility and cryptographic server identity authentication (#27).

## [0.1.0-alpha.1] - 2026-10-28

### Added
- Command-line diagnostic tool `proxlyn-cli test-proxy` for verifying upstream SOCKS5 proxy connectivity and measuring handshake latency (#6).
- Deterministic in-process mock SOCKS5 integration test suite covering IPv4/domain connect, auth success/failure, and server error replies (#5).
- RFC 1928 SOCKS5 client with method negotiation, RFC 1929 username/password subnegotiation, and CONNECT request framing (`Socks5Client`) (#4).
- Core proxy protocol abstractions (`ProxyClient`, `ProxyConfig`, `ProxyAuth`), target address parsing (`TargetAddr`), and error types (`ProxyError`) (#3).
- Minimal Rust workspace containing `proxlyn-core` and `proxlyn-cli` with low-resource compilation profiles (#2).
- Repository governance, engineering strategy, CI/CD quality gates, `AGENTS.md`, `ADR-0001`, GitHub templates, and Dependabot configuration.

### Security
- Added secure proxy password fallback via `PROXLYN_PROXY_PASSWORD` environment variable and security warnings when credentials are provided as command-line arguments (#12).

[Unreleased]: https://github.com/TheMRVX/proxlyn/compare/v0.3.0-beta.1...HEAD
[1.0.0]: https://github.com/TheMRVX/proxlyn/compare/v0.3.0-beta.1...main
[0.3.0-beta.1]: https://github.com/TheMRVX/proxlyn/compare/v0.3.0-alpha.1...v0.3.0-beta.1
[0.3.0-alpha.1]: https://github.com/TheMRVX/proxlyn/compare/v0.2.0-alpha.1...v0.3.0-alpha.1
[0.2.0-alpha.1]: https://github.com/TheMRVX/proxlyn/compare/v0.1.0-alpha.1...v0.2.0-alpha.1
[0.1.0-alpha.1]: https://github.com/TheMRVX/proxlyn/releases/tag/v0.1.0-alpha.1
