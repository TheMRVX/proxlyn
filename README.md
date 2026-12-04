<div align="center">

# Proxlyn

**Native, lightweight Windows application-level proxy router**

A clean-room Windows proxy routing toolkit written primarily in Rust with targeted Win32 and Windows Filtering Platform (WFP) integration. Proxlyn routes application network traffic through upstream SOCKS5 and HTTP CONNECT proxies according to deterministic, rule-driven policies without Electron or heavy web runtimes.

[![CI](https://github.com/TheMRVX/proxlyn/actions/workflows/ci.yml/badge.svg)](https://github.com/TheMRVX/proxlyn/actions/workflows/ci.yml)
[![Security](https://github.com/TheMRVX/proxlyn/actions/workflows/security.yml/badge.svg)](https://github.com/TheMRVX/proxlyn/actions/workflows/security.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-C2185B.svg)](#license)
![Windows 10/11 x64](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D4?logo=windows&logoColor=white)
[![Rust Workspace](https://img.shields.io/badge/core-Rust%201.85%2B-orange?logo=rust&logoColor=white)](crates/)
[![KMDF / WFP Driver](https://img.shields.io/badge/driver-KMDF%20%2F%20WFP-5C2D91?logo=windows&logoColor=white)](driver/)

[Features](#features) · [Getting started](#getting-started) · [Build from source](#build-from-source) · [Documentation](#documentation) · [Contributing](#contributing) · [Security](SECURITY.md) · [Releases](https://github.com/TheMRVX/proxlyn/releases)

</div>

---

## Overview

Proxlyn helps Windows users, developers, and network engineers route application traffic through upstream proxies with low CPU usage, low memory footprint, and strict credential and routing safety boundaries.

**Current status and important limitations:** Proxlyn is under active pre-`1.0.0` development (see [MVP Task Plan](docs/engineering/MVP_TASK_PLAN.md)). Core protocol clients (`SOCKS5`, `HTTP CONNECT`), the deterministic `RuleEngine`, Windows credential/DPAPI storage (`proxlyn-secrets`), Winsock WFP redirect IOCTL bindings (`proxlyn-windows`), the `proxlyn-cli` diagnostic command, and the `ProxlynDrv.sys` KMDF scaffold are implemented and tested. Full transparent system-wide redirection (local loopback router, completed kernel callout logic, Windows Service runner, and management CLI) is in progress toward `v1.0.0`.

Proxlyn does **not** guarantee anonymity or leak resistance on its own—traffic privacy depends on the configured upstream proxy, DNS routing policy, and active interception layer. Use Proxlyn only on systems and networks you own or are authorized to administer.

## Features

- **Standard upstream proxy protocols:** Clean-room implementations of SOCKS5 (`RFC 1928` / `RFC 1929`) and HTTP CONNECT (`RFC 7231`), with strict target validation preventing CRLF injection and bounded response header parsing (`proxlyn-core`).
- **Deterministic rule engine:** Sequential first-match evaluation across application path/binary name, destination IP/CIDR, domain patterns (configurable wildcard apex semantics), and port ranges, with explicit `DestinationIdentity` hostname trust boundaries and fail-closed policies (`proxlyn-core`).
- **Memory-hardened credential handling:** Zero-on-drop `ProxySecret` wrappers with redacted `Debug` output, zeroized authentication wire buffers, interactive no-echo CLI prompts / `--password-stdin`, and persistent Windows Credential Manager + DPAPI storage (`proxlyn-secrets`).
- **Native Windows WFP integration:** ABI-stable `ProxlynRedirectContext` (`40` bytes) and safe wrappers over `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT`, `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`, and `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` (`proxlyn-windows`).
- **KMDF WFP callout driver scaffold:** Clean-room Windows Filtering Platform driver layout (`driver/ProxlynDrv/`) adhering to Microsoft WDK specifications and [ADR-0002](docs/architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md).
- **Automated quality and security gates:** Windows CI (`rustfmt`, `clippy -D warnings`, workspace tests) paired with automated Gitleaks secret scanning and RustSec `cargo-audit` checks.

These describe implemented code paths and active milestones toward `v1.0.0`, **not a production certification for every Windows configuration**. Review [architecture overview](docs/architecture/overview.md) and [security policy](SECURITY.md) before deployment.

## Requirements and safety

- Windows 10 or Windows 11, **x64**.
- Rust **1.85+** (MSVC toolchain recommended) and Git **2.40+** for building user-mode crates.
- Visual Studio 2022 C++ Build Tools and the **Windows Driver Kit (WDK)** only if building `driver/ProxlynDrv/ProxlynDrv.vcxproj`.
- Administrator privileges and Windows Test Signing will be required only when manually installing and testing unsigned/test-signed kernel driver builds in Milestone 5.
- **Before changing Secure Boot or Windows Test Signing settings, back up your BitLocker / device-encryption recovery key.** Boot-configuration changes can trigger recovery and weaken OS integrity protections. Always test kernel drivers inside an isolated VM rather than a daily-driver host.
- Unsigned or test-signed driver builds are **never** installed automatically in CI and do not constitute Microsoft WHQL production signing.

### Component modes

| | User-mode CLI & libraries (available today) | Kernel WFP interception (`ProxlynDrv.sys`, Milestone 5) |
| --- | --- | --- |
| Scope | Proxy handshake testing, rule evaluation, WinCred/DPAPI storage, WFP IOCTL bindings | System-wide transparent TCP redirection at `ALE_CONNECT_REDIRECT_V4/V6` |
| Driver installation | Not required | Required (KMDF callout driver + `BFE` dependency) |
| Administrator / Test Signing | Not required | Required for local test-signed builds (use isolated VM) |
| Entry point | `proxlyn-cli` / Rust workspace crates | `proxlyn-service` + `ProxlynDrv.sys` |

## Getting started

Build and run the `proxlyn-cli` diagnostic tool to verify upstream SOCKS5 proxy connectivity and measure handshake latency:

**In PowerShell:**

```powershell
# Print CLI and core version
cargo run -p proxlyn-cli -- version

# Anonymous SOCKS5 proxy verification
cargo run -p proxlyn-cli -- test-proxy --proxy 127.0.0.1:1080 --target api.github.com:443

# Authenticated SOCKS5 proxy (recommended: interactive no-echo password prompt)
cargo run -p proxlyn-cli -- test-proxy --proxy 10.0.0.1:1080 --target 1.1.1.1:80 --username myuser

# Authenticated SOCKS5 proxy for scripts (recommended: read password from stdin)
"mypass" | cargo run -p proxlyn-cli -- test-proxy --proxy 10.0.0.1:1080 --target 1.1.1.1:80 --username myuser --password-stdin

# Authenticated SOCKS5 proxy for automation via environment variable
$env:PROXLYN_PROXY_PASSWORD = "mypass"
cargo run -p proxlyn-cli -- test-proxy --proxy 10.0.0.1:1080 --target 1.1.1.1:80 --username myuser
```

**In Command Prompt:**

```cmd
rem Print CLI and core version
cargo run -p proxlyn-cli -- version

rem Anonymous SOCKS5 proxy verification
cargo run -p proxlyn-cli -- test-proxy --proxy 127.0.0.1:1080 --target api.github.com:443

rem Authenticated SOCKS5 proxy (interactive no-echo prompt)
cargo run -p proxlyn-cli -- test-proxy --proxy 10.0.0.1:1080 --target 1.1.1.1:80 --username myuser
```

Avoid passing `--password` directly on the command line (deprecated with a security warning) because process arguments can appear in process listings, audit logs, and shell history. See [ADR-0003](docs/architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md) and [SECURITY.md](SECURITY.md) for credential-handling rules.

## Build from source

On Windows x64 with Rust 1.85+ (MSVC toolchain):

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --workspace --locked
```

For resource-constrained development machines (low RAM or CPU):

```powershell
$env:CARGO_BUILD_JOBS = "2"
cargo check --workspace --locked -j 2
cargo test --workspace --locked -j 2
```

For kernel driver development (`driver/ProxlynDrv/ProxlynDrv.vcxproj`), build **Release / x64** using Visual Studio 2022 + WDK per [`driver/README.md`](driver/README.md).

## Project layout

| Path | Purpose |
| --- | --- |
| [`crates/proxlyn-core/`](crates/proxlyn-core/) | `#![deny(unsafe_code)]` core library: SOCKS5, HTTP CONNECT, `TargetAddr`, `ProxySecret`, `DestinationIdentity`, and `RuleEngine` |
| [`crates/proxlyn-cli/`](crates/proxlyn-cli/) | Command-line diagnostic and proxy verification tool (`proxlyn`) |
| [`crates/proxlyn-secrets/`](crates/proxlyn-secrets/) | Windows Credential Manager (`WinCred`) and DPAPI persistent secret storage |
| [`crates/proxlyn-windows/`](crates/proxlyn-windows/) | Safe Win32/Winsock WFP redirect context (`ProxlynRedirectContext`) and IOCTL abstractions |
| [`driver/ProxlynDrv/`](driver/ProxlynDrv/) | KMDF Windows Filtering Platform callout driver scaffold, INF registration, and shared C ABI header |
| [`.github/workflows/`](.github/workflows/) | GitHub Actions CI (`ci.yml`) and security scanning (`security.yml`: Gitleaks + `cargo-audit`) |
| [`docs/`](docs/) | System architecture, ADRs, engineering workflow, CI/CD, testing, and release policies |
| [`graphify-out/`](graphify-out/) | Portable repository knowledge graph and architecture report |

## Documentation

- [Documentation index](docs/README.md)
- [System architecture overview](docs/architecture/overview.md) and [Architecture Decision Records (ADRs)](docs/architecture/adr/)
- [MVP atomic task plan](docs/engineering/MVP_TASK_PLAN.md)
- [Git strategy & Conventional Commits](docs/engineering/GIT_STRATEGY.md)
- [CI/CD & security pipeline](docs/engineering/CI_CD.md) · [Testing policy](docs/engineering/TESTING.md)
- [Release process & Semantic Versioning](docs/engineering/RELEASE_PROCESS.md) · [Changelog](CHANGELOG.md)
- [Contributing guidelines](CONTRIBUTING.md) · [Agent operating guidelines](AGENTS.md)
- [Security policy](SECURITY.md) · [Code of Conduct](CODE_OF_CONDUCT.md)

## Contributing

Bug reports, documentation improvements, and focused pull requests are welcome. Search [existing issues](https://github.com/TheMRVX/proxlyn/issues) first, open or claim a scoped issue, work in an isolated worktree under `.worktrees/`, follow Conventional Commits 1.0.0, and read [CONTRIBUTING.md](CONTRIBUTING.md) before changing code. **Do not report exploitable security issues in public issues**; follow [SECURITY.md](SECURITY.md).

## License

Proxlyn is offered under **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)**, at your option.

Unless explicitly stated otherwise, any contribution intentionally submitted for inclusion in Proxlyn by you, as defined in Apache-2.0, shall be dual-licensed under MIT OR Apache-2.0, without any additional terms or conditions. This does not override separate contributor agreements or rights of third parties.
