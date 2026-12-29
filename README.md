<div align="center">

# Proxlyn

**Per-application proxy routing for Windows, written in Rust** *(pre-1.0, experimental)*

[![CI](https://github.com/TheMRVX/proxlyn/actions/workflows/ci.yml/badge.svg)](https://github.com/TheMRVX/proxlyn/actions/workflows/ci.yml)
[![Security](https://github.com/TheMRVX/proxlyn/actions/workflows/security.yml/badge.svg)](https://github.com/TheMRVX/proxlyn/actions/workflows/security.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-C2185B.svg)](#license)
![Windows x64](https://img.shields.io/badge/platform-Windows%20x64-0078D4?logo=windows&logoColor=white)

[Status](#status) · [Limitations](#limitations) · [Quick start](#quick-start) · [Build](#build-from-source) · [Documentation](#documentation) · [Contributing](#contributing--security) · [Releases](https://github.com/TheMRVX/proxlyn/releases)

</div>

---

Proxlyn aims to send the TCP traffic of selected Windows applications through upstream SOCKS5 / HTTP CONNECT proxies, using the Windows Filtering Platform (WFP) and ordered rules, without a virtual TUN adapter.

> [!IMPORTANT]
> **Proxlyn cannot route any application's traffic yet.** Today it can verify upstream SOCKS5 and HTTP CONNECT proxies and provides the libraries that will power the router. Use it only on systems you own or are authorized to administer.

## Status

| Component | State |
| --- | --- |
| SOCKS5 client (`RFC 1928` / `RFC 1929`) and `test-proxy` CLI | Working, tested in CI |
| HTTP CONNECT client (`RFC 9110` / `RFC 9112`) | Working, tested in CI (`proxlyn-core` and `test-proxy --protocol http`) |
| Rule engine (application, IP/CIDR, domain, port; first match wins) | Working, tested in CI with declarative TOML profile loader, `profile validate` CLI, & atomic reload (`proxlyn-core`) |
| Credential storage (Credential Manager and DPAPI backends) | Working (library + `proxlyn-cli cred set/delete/status` for Credential Manager) |
| WFP redirect context / IOCTL wrappers | Working (library) |
| Kernel callout driver (`ProxlynDrv.sys`) | Implemented (`ALE_CONNECT_REDIRECT_V4/V6`, `ALE_FLOW_ESTABLISHED_V4/V6`, fail-safe watchdog); builds cleanly in GitHub WDK CI (`/W4 /WX`, PREfast `/analyze`); unsigned — live VM validation required |
| Local loopback router & bidirectional TCP relay (`proxlyn-router`) | Working, tested in CI with mock runtime (no kernel driver required) |
| DNS synthetic IP correlator & loopback UDP responder (`198.18.0.0/15`) | Working, tested in CI (`proxlyn-router`); not yet wired to Windows service / adapter DNS |
| Windows service runner, BFE manager & Named Pipe IPC (`proxlyn-service`) | Implemented, tested in CI with mocked BFE/driver (`--console --mock-wfp`) and `proxlyn-cli service` IPC commands; live traffic redirection awaits kernel callouts |
| Transparent kernel redirection | Driver callouts & watchdog implemented and WDK-CI verified; awaits isolated VM Driver Verifier runbook & signing |

## Limitations

- **No anonymity or leak-resistance guarantee.** Privacy depends on the upstream proxy, DNS policy, and the interception layer.
- **TCP only.** UDP is not intercepted, including DNS over UDP and QUIC/HTTP3, so that traffic bypasses the proxy.
- **Fail-open by design.** If the user-mode service crashes or stops, the driver is designed ([ADR-0002](docs/architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md)) to bypass rather than block the system network. Traffic that should have been proxied then leaves directly and exposes your real IP. This differs from the rule engine's `FailClosed` policy, which only covers ambiguous destinations and proxy errors.
- **Domain rules in transparent mode.** The WFP redirect layer sees IP addresses only. Hostname correlation via synthetic DNS IPs (`198.18.0.0/15`) is implemented as a library component in `proxlyn-router` (`DnsCorrelator` / `DnsProxyServer`), pending integration into `proxlyn-service` and the kernel driver. Uncorrelated or expired synthetic IPs fail closed as `MissingHostname` rather than matching a domain rule by mistake or dialing `198.18.0.0/15` directly.
- **Application-path rules are routing policy, not a security boundary.** A hostile local process can evade them, for example by renaming a binary.
- **Machine-scoped DPAPI.** `DpapiStore` uses `CRYPTPROTECT_LOCAL_MACHINE`, so other users and processes on the same machine may be able to decrypt blobs unless extra entropy or ACLs are applied. Credential Manager entries are scoped to the user. `zeroize` is best-effort and does not cover swap, crash dumps, or copies made by the runtime. See [SECURITY.md](SECURITY.md).
- **Platform.** Windows 10 (21H2+) or Windows 11, x64 only; ARM64 is not supported. CI runs on GitHub-hosted `windows-latest` (Windows Server), so client editions are not covered by CI. Windows 10 reached end of support on 14 October 2025.

## Quick start

`test-proxy` supports **SOCKS5** (default, `--protocol socks5`) and **HTTP CONNECT** (`--protocol http`). It exits with `0` on success and `1` on failure.

### Option A: release binary

Download the Windows x64 zip and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/TheMRVX/proxlyn/releases). Releases are currently **pre-releases**, so open the full list rather than "latest". Verify the checksum, extract, then run:

```powershell
Get-FileHash .\proxlyn-<version>-windows-x64.zip -Algorithm SHA256   # compare with SHA256SUMS.txt

.\proxlyn-cli.exe test-proxy --proxy 127.0.0.1:1080 --target example.com:443
.\proxlyn-cli.exe test-proxy --protocol http --proxy 127.0.0.1:8080 --target example.com:443
```

### Option B: from source

```powershell
cargo run -p proxlyn-cli -- test-proxy --proxy 127.0.0.1:1080 --target example.com:443
```

Successful run:

```text
[SUCCESS] Upstream proxy verification succeeded.
Handshake latency: <ms> ms
```

Failures print `[ERROR] Proxy verification failed: <reason>` to stderr.

### Proxy password

Pass `--username <name>` to authenticate. The password is resolved in this order:

| Order | Source | Notes |
| --- | --- | --- |
| 1 | `--password-stdin` | For scripts; trailing CR/LF is trimmed. Pipe it from a secret manager, never a literal. |
| 2 | `PROXLYN_PROXY_PASSWORD` | Last resort. Visible to child processes, and it **takes precedence over the interactive prompt**, so a stale variable silently wins. |
| 3 | Interactive no-echo prompt | Recommended for humans; used when a TTY is available. |
| – | None of the above | Exits with an error in non-interactive sessions. |

There is no `--password` flag; passwords on the command line leak into shell history and process listings.

```powershell
# Example using PowerShell SecretManagement
Get-Secret -Name proxlyn-proxy -AsPlainText |
  .\proxlyn-cli.exe test-proxy --proxy 127.0.0.1:1080 --target example.com:443 --username alice --password-stdin
```

> Windows PowerShell 5.1 pipes text to native programs as ASCII by default, which corrupts non-ASCII passwords. Use PowerShell 7+ or the interactive prompt for those.

### Management commands

`proxlyn-cli` also provides local profile, credential, and service management commands:

```powershell
.\proxlyn-cli.exe profile validate .\profile.toml
.\proxlyn-cli.exe cred set corp-proxy --username alice
.\proxlyn-cli.exe cred status corp-proxy
.\proxlyn-cli.exe cred delete corp-proxy
.\proxlyn-cli.exe service ping
.\proxlyn-cli.exe service status
.\proxlyn-cli.exe service reload --profile .\profile.toml
.\proxlyn-cli.exe service telemetry
```

Pass `--password-stdin` (or `PROXLYN_PROXY_PASSWORD`) for non-interactive `cred set`; there is no `--password` flag. Pass `--pipe-name <path>` to target a non-default Named Pipe endpoint. Relative `--profile` paths on `service reload` are resolved against the caller's working directory and must be valid UTF-8.

> Note ([ADR-0003 §3.2](docs/architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md)): Credential Manager entries written by `cred set` in an interactive user session are not visible to `LocalSystem` or `NT SERVICE\ProxlynService`.

## Build from source

Requires Windows x64 and Rust **1.85 or newer** (MSRV, set as `rust-version` in [`Cargo.toml`](Cargo.toml); no toolchain is pinned).

```powershell
cargo test --workspace --locked
cargo build --release --workspace --locked
```

> [!WARNING]
> The kernel driver scaffold (`driver/ProxlynDrv/`) needs Visual Studio 2022 and the WDK; see [`driver/README.md`](driver/README.md). No signed driver has been published, and CI never installs one. Test driver builds only inside an isolated VM. Before changing Secure Boot or Test Signing settings, back up your BitLocker recovery key.

## Project layout

| Path | Description |
| --- | --- |
| [`crates/proxlyn-core/`](crates/proxlyn-core/) | SOCKS5 and HTTP CONNECT clients, `RuleEngine`, `ProxySecret` (`#![deny(unsafe_code)]`) |
| [`crates/proxlyn-router/`](crates/proxlyn-router/) | Local loopback TCP router and bidirectional relay (`#![deny(unsafe_code)]`) |
| [`crates/proxlyn-service/`](crates/proxlyn-service/) | Headless Windows Service runner, dynamic BFE filter manager, and Named Pipe IPC (`proxlyn-service.exe`) |
| [`crates/proxlyn-cli/`](crates/proxlyn-cli/) | Diagnostic CLI (binary: `proxlyn-cli.exe`) |
| [`crates/proxlyn-secrets/`](crates/proxlyn-secrets/) | Credential Manager and DPAPI backends |
| [`crates/proxlyn-windows/`](crates/proxlyn-windows/) | Winsock WFP redirect context and IOCTL wrappers |
| [`driver/ProxlynDrv/`](driver/ProxlynDrv/) | KMDF WFP callout driver scaffold and shared C header |
| [`docs/`](docs/) | Architecture, ADRs, roadmap, engineering policies |

## Documentation

- [Documentation index](docs/README.md) · [Architecture overview](docs/architecture/overview.md) · [ADRs](docs/architecture/adr/) · [Roadmap](docs/engineering/MVP_TASK_PLAN.md)
- [Changelog](CHANGELOG.md) · [Code of Conduct](CODE_OF_CONDUCT.md)

## Contributing & security

Search [existing issues](https://github.com/TheMRVX/proxlyn/issues) first, then read [CONTRIBUTING.md](CONTRIBUTING.md). **Do not report vulnerabilities in public issues**; follow [SECURITY.md](SECURITY.md).

## License

Dual-licensed under **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)**, at your option. The driver sources are under the same terms.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
