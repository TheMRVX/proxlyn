<div align="center">

# Proxlyn

**Per-application proxy routing for Windows, written in Rust**

[![CI](https://github.com/TheMRVX/proxlyn/actions/workflows/ci.yml/badge.svg)](https://github.com/TheMRVX/proxlyn/actions/workflows/ci.yml)
[![Security](https://github.com/TheMRVX/proxlyn/actions/workflows/security.yml/badge.svg)](https://github.com/TheMRVX/proxlyn/actions/workflows/security.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-C2185B.svg)](#license)
![Windows x64](https://img.shields.io/badge/platform-Windows%20x64-0078D4?logo=windows&logoColor=white)

[Features](#features) · [Quick start](#quick-start) · [Build](#build-from-source) · [Documentation](#documentation) · [Releases](https://github.com/TheMRVX/proxlyn/releases)

</div>

---

Proxlyn is a native Windows proxy routing project built with Rust and the Windows Filtering Platform (WFP)—no Electron and no virtual TUN adapter.

> **Pre-1.0 development:** Core protocol clients, rule engine, Windows credential/WFP bindings, and the diagnostic CLI are implemented and tested; system-wide transparent interception and the Windows service are still in progress. See the [roadmap](docs/engineering/MVP_TASK_PLAN.md).

## Features

- **Proxy protocols:** SOCKS5 (`RFC 1928` / `RFC 1929`) and HTTP CONNECT (`RFC 9110` / `RFC 9112`) clients with strict target validation.
- **Rule engine:** Ordered first-match routing by application, IP/CIDR, domain pattern, and port range.
- **Credential safety:** No CLI `--password` flag; supports interactive no-echo prompts, `--password-stdin`, Windows Credential Manager, and DPAPI.
- **Native Windows integration:** Winsock WFP redirect context/IOCTL wrappers and a KMDF callout driver scaffold (`driver/ProxlynDrv/`).

## Quick start

Download the latest Windows x64 archive and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/TheMRVX/proxlyn/releases), or run directly with Cargo:

```powershell
# Verify an anonymous SOCKS5 proxy
cargo run -p proxlyn-cli -- test-proxy --proxy 127.0.0.1:1080 --target example.com:443

# Authenticated proxy (interactive no-echo prompt)
cargo run -p proxlyn-cli -- test-proxy --proxy 127.0.0.1:1080 --target example.com:443 --username alice

# Authenticated proxy from stdin (trims trailing CR/LF)
$p = Read-Host "Password" -AsSecureString
[Net.NetworkCredential]::new('', $p).Password |
  cargo run -p proxlyn-cli -- test-proxy --proxy 127.0.0.1:1080 --target example.com:443 --username alice --password-stdin
```

## Build from source

Requires **Windows x64** (ARM64 is not supported) and the Rust MSVC toolchain specified in [`Cargo.toml`](Cargo.toml):

```powershell
cargo test --workspace --locked
cargo build --release --workspace --locked
```

Building the optional kernel driver scaffold requires Visual Studio 2022 + WDK—see [`driver/README.md`](driver/README.md). Always test kernel driver builds inside an isolated VM and back up BitLocker recovery keys before changing Secure Boot or Test Signing settings.

## Project layout

| Path | Description |
| --- | --- |
| [`crates/proxlyn-core/`](crates/proxlyn-core/) | Core protocols, `RuleEngine`, and `ProxySecret` (`#![deny(unsafe_code)]`) |
| [`crates/proxlyn-cli/`](crates/proxlyn-cli/) | Diagnostic CLI (`proxlyn-cli`) |
| [`crates/proxlyn-secrets/`](crates/proxlyn-secrets/) | Windows Credential Manager & DPAPI backends |
| [`crates/proxlyn-windows/`](crates/proxlyn-windows/) | Winsock WFP redirect context & IOCTL wrappers |
| [`driver/ProxlynDrv/`](driver/ProxlynDrv/) | KMDF WFP callout driver scaffold & shared C ABI |
| [`docs/`](docs/) | Architecture, ADRs, roadmap, and engineering policies |

## Documentation & security

- [Documentation index](docs/README.md) · [Architecture overview](docs/architecture/overview.md) · [ADRs](docs/architecture/adr/)
- [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security policy & threat boundaries](SECURITY.md) — **do not report vulnerabilities in public issues.**

## License

Dual-licensed under **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)**, at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
