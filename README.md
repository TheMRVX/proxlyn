<div align="center">

# Proxlyn

**Per-application proxy routing for Windows**

A native Rust and Windows Filtering Platform (WFP) proxy routing project designed to direct outbound application traffic through upstream SOCKS5 and HTTP CONNECT proxies under deterministic, rule-driven policies.

[![CI](https://github.com/TheMRVX/proxlyn/actions/workflows/ci.yml/badge.svg)](https://github.com/TheMRVX/proxlyn/actions/workflows/ci.yml)
[![Security](https://github.com/TheMRVX/proxlyn/actions/workflows/security.yml/badge.svg)](https://github.com/TheMRVX/proxlyn/actions/workflows/security.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-C2185B.svg)](#license)
![Windows x64](https://img.shields.io/badge/platform-Windows%20x64-0078D4?logo=windows&logoColor=white)

[Status](#status) · [Limitations](#limitations-and-non-goals) · [Quick start](#quick-start) · [Architecture](#architecture) · [Requirements](#requirements-and-driver-safety) · [Documentation](#documentation) · [Releases](https://github.com/TheMRVX/proxlyn/releases)

</div>

---

## Status

Proxlyn is in **pre-`1.0.0` beta development** (`v0.3.0-beta.1`). Core protocol clients, the rule evaluation engine, Windows secret storage, Winsock WFP IOCTL bindings, and the diagnostic CLI are implemented and tested; system-wide transparent redirection and the Windows Service runner are in progress ([MVP Task Plan](docs/engineering/MVP_TASK_PLAN.md)).

| Component | Status | Crate / Path |
| --- | --- | --- |
| SOCKS5 (`RFC 1928` / `RFC 1929`) & HTTP CONNECT (`RFC 9110` / `RFC 9112`) clients | Implemented & tested | [`crates/proxlyn-core/`](crates/proxlyn-core/) |
| Deterministic `RuleEngine`, `DestinationIdentity`, & `ProxyRegistry` | Implemented & tested | [`crates/proxlyn-core/`](crates/proxlyn-core/) |
| Upstream proxy diagnostic CLI (`proxlyn-cli test-proxy`) | Implemented & tested (pre-release binary available) | [`crates/proxlyn-cli/`](crates/proxlyn-cli/) |
| Windows Credential Manager & DPAPI secret stores | Implemented & tested | [`crates/proxlyn-secrets/`](crates/proxlyn-secrets/) |
| Winsock WFP redirect context & IOCTL wrappers | Implemented & tested | [`crates/proxlyn-windows/`](crates/proxlyn-windows/) |
| KMDF WFP callout driver (`ProxlynDrv.sys`) | Scaffold only ([Milestone 5](docs/engineering/MVP_TASK_PLAN.md)) | [`driver/ProxlynDrv/`](driver/ProxlynDrv/) |
| Local loopback TCP router & DNS synthetic-IP correlation | Planned ([Milestone 4](docs/engineering/MVP_TASK_PLAN.md)) | `proxlyn-router` |
| TOML profile loader, Windows Service (`proxlyn-service`), & management CLI | Planned ([Milestone 6](docs/engineering/MVP_TASK_PLAN.md)) | `proxlyn-service` |

## Limitations and non-goals

- **No system-wide transparent interception yet:** Until Milestones 4–6 are completed, Proxlyn only provides library crates and the `proxlyn-cli test-proxy` connectivity verifier—it does not yet intercept traffic from other applications automatically.
- **TCP-only protocol scope:** Planned transparent interception targets TCP connections (`SOCKS5 CONNECT` and `HTTP CONNECT`). UDP, QUIC/HTTP3, and DNS-over-UDP are **not** intercepted and will bypass or leak unless handled separately.
- **IPv6 status:** Core address parsing, `RuleEngine` CIDR matching, and `ProxlynRedirectContext` support IPv4 and IPv6, while transparent IPv6 redirection awaits Milestones 4–5.
- **Domain rules in transparent mode:** Windows WFP `ALE_CONNECT_REDIRECT` exposes destination IP addresses, not hostnames. `RuleEngine` enforces explicit hostname provenance (`DestinationIdentity` / `HostnameObservation`) so shared IPs do not falsely match domain rules; transparent hostname correlation via a synthetic-IP DNS mapper (`198.18.0.0/15`) is planned in [Milestone 4](docs/engineering/MVP_TASK_PLAN.md) (`TASK-M4-03`).
- **Service crash behavior (fail-open vs. fail-closed):** `RuleEngine` supports `FailClosed` for ambiguous destinations and proxy failures, whereas the planned kernel driver watchdog ([ADR-0002](docs/architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md)) intentionally fails open (bypass) if the user-mode service hangs or exits, preventing host network deadlocks.
- **Threat model boundaries:**
  - Application path and binary-name rules (`ApplicationIdentity`) are a **routing policy**, not a security boundary against local malware (a local process can rename or copy executables).
  - `proxlyn-secrets` uses Windows Credential Manager (`CredWriteW`/`CredReadW`, backed by DPAPI) for interactive user credentials and `CRYPTPROTECT_LOCAL_MACHINE` DPAPI for service credentials. Machine-scoped DPAPI blobs require strict file DACLs and optional entropy, and do not defend against privileged or same-user malware.
  - Proxlyn does not provide anonymity on its own; traffic confidentiality depends on the upstream proxy and transport encryption.
- **Pre-`1.0.0` stability & distribution:** Public Rust APIs, CLI flags, and driver layouts may change before `1.0.0`. Workspace crates are marked `publish = false` and are not published to `crates.io`.
- **Non-goals:** Proxlyn is not a VPN or virtual TUN adapter (such as `sing-box` TUN or Wintun-based tools) and does not ship an Electron or browser-based UI. Use Proxlyn only on systems and networks you own or are authorized to administer.

## Features

- **Upstream proxy protocols:** SOCKS5 (`RFC 1928` / `RFC 1929`) and HTTP CONNECT (`RFC 9110 §9.3.6` / `RFC 9112`) clients with strict `TargetAddr` validation (rejecting CRLF, control characters, and authority delimiters) and 8 KiB bounded response header parsing.
- **Deterministic rule evaluation:** Ordered first-match `RuleEngine` matching application paths/names, IP/CIDR ranges, domain patterns (configurable wildcard apex matching), and port ranges, with validated `ProxyRegistry` references and pure failure-policy evaluation.
- **Credential lifecycle controls:** Best-effort zeroization on drop (`zeroize::Zeroizing`) and redacted `Debug` output via `ProxySecret`, zeroized auth wire buffers, interactive no-echo CLI prompts, `--password-stdin`, and Windows Credential Manager / DPAPI backends.
- **Fixed-layout WFP context & IOCTLs:** Fixed-layout `#[repr(C)]` `ProxlynRedirectContextRaw` shared with the driver (verified by compile-time `C_ASSERT` and Rust layout tests) plus safe `WSAIoctl` wrappers for WFP redirect context and tracking records.

## Quick start

### Option 1: Download pre-release CLI binary

Download `proxlyn-v0.3.0-beta.1-windows-x64.zip` and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/TheMRVX/proxlyn/releases), verify the checksum, and extract `proxlyn-cli.exe`:

```powershell
Get-FileHash .\proxlyn-v0.3.0-beta.1-windows-x64.zip -Algorithm SHA256
# Compare with SHA256SUMS.txt before extracting
Expand-Archive .\proxlyn-v0.3.0-beta.1-windows-x64.zip -DestinationPath .\proxlyn
.\proxlyn\proxlyn-cli.exe version
```

### Option 2: Run from source (PowerShell)

Use `proxlyn-cli test-proxy` to verify connectivity and handshake latency through an upstream SOCKS5 proxy (equivalent invocations work in Command Prompt):

```powershell
# 1. Anonymous SOCKS5 proxy verification
cargo run -p proxlyn-cli -- test-proxy --proxy 127.0.0.1:1080 --target example.com:443

# 2. Authenticated proxy — Option A (preferred for humans): interactive no-echo prompt
cargo run -p proxlyn-cli -- test-proxy --proxy 127.0.0.1:1080 --target 203.0.113.10:443 --username alice

# 3. Authenticated proxy — Option B (preferred for scripts): read password from stdin
#    Avoid piping literal secrets (they persist in PSReadLine history). Trailing CR/LF is trimmed.
$sec = Read-Host "Proxy password" -AsSecureString
[Net.NetworkCredential]::new('', $sec).Password |
  cargo run -p proxlyn-cli -- test-proxy --proxy 127.0.0.1:1080 --target example.com:443 --username alice --password-stdin

# 4. Authenticated proxy — Option C (CI / containers only): environment variable
#    Note: environment variables are readable by same-user processes and inherited by child processes.
$env:PROXLYN_PROXY_PASSWORD = "<PASSWORD>"
cargo run -p proxlyn-cli -- test-proxy --proxy 127.0.0.1:1080 --target example.com:443 --username alice
```

Command-line `--password` flags are intentionally unsupported to prevent exposure in process listings, Windows Event ID 4688 audit logs, and shell histories ([ADR-0003](docs/architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md)).

**Example output:**

```text
[SUCCESS] Upstream proxy verification succeeded.
Handshake latency: 14.32 ms
```

## Rule evaluation API

Declarative TOML profile loading is planned for [Milestone 6](docs/engineering/MVP_TASK_PLAN.md) (`TASK-M6-02`). Today, routing rules are constructed and validated programmatically via `proxlyn-core`:

```rust
use proxlyn_core::{
    ApplicationMatcher, ConnectionContext, DestinationIdentity, ProxyConfig,
    Rule, RuleAction, RuleEngine, TargetAddr, TargetMatcher,
};

let mut engine = RuleEngine::new(RuleAction::Direct);
let proxy_addr: TargetAddr = "127.0.0.1:1080".parse().unwrap();
engine.register_proxy(1, ProxyConfig::anonymous(proxy_addr));

engine.add_rule(Rule {
    name: "Route curl via local proxy".to_string(),
    enabled: true,
    applications: vec![ApplicationMatcher::BinaryName("curl.exe".to_string())],
    targets: vec![TargetMatcher::Any],
    ports: vec![],
    action: RuleAction::Proxy(1),
}).unwrap();

let dest = DestinationIdentity::from_explicit_domain("example.com", 443);
let ctx = ConnectionContext::from_legacy(Some("curl.exe"), None, &dest);
let outcome = engine.evaluate(&ctx);
assert_eq!(outcome.action, RuleAction::Proxy(1));
```

## Architecture

Proxlyn separates OS-agnostic protocol and rule logic (`proxlyn-core`, `#![deny(unsafe_code)]`) from Win32/WFP integration and the planned kernel callout driver ([Architecture Overview](docs/architecture/overview.md), [ADR-0002](docs/architecture/adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md)):

```mermaid
flowchart LR
    App["Windows App\n(TCP connect)"] -->|"WFP ALE_CONNECT_REDIRECT\n(Milestone 5)"| Drv["ProxlynDrv.sys\n(KMDF Callout)"]
    Drv -->|"Loopback + RedirectContext"| Svc["proxlyn-service\n(Milestone 4/6)"]
    Svc --> Core["proxlyn-core\n(RuleEngine + SOCKS5 / HTTP CONNECT)"]
    Svc --> Secrets["proxlyn-secrets\n(WinCred / DPAPI)"]
    Core -->|"Tagged outbound socket\n(loop-exempt)"| Upstream["Upstream Proxy\n(SOCKS5 / HTTP CONNECT)"]
```

## Build from source

Check [`Cargo.toml`](Cargo.toml) (`[workspace.package].rust-version`) for the authoritative Minimum Supported Rust Version (MSVC toolchain on Windows x64):

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --workspace --locked
```

For low-resource compilation guidance, see [CONTRIBUTING.md](CONTRIBUTING.md). For building the optional KMDF driver scaffold (`driver/ProxlynDrv/ProxlynDrv.vcxproj`) with Visual Studio 2022 and the Windows Driver Kit (WDK), see [`driver/README.md`](driver/README.md).

## Requirements and driver safety

- **Platform:** Windows 10 (21H2+; note Windows 10 reached end of mainstream support in October 2025) or Windows 11 on **x64**. **Windows ARM64 is not supported.**
- **CI environment note:** Automated CI runs on GitHub-hosted `windows-latest` (Windows Server) runners, not client desktop SKUs.
- **User-mode crates & CLI:** Require no administrator privileges and no kernel driver installation.
- **Kernel driver (`ProxlynDrv.sys`, Milestone 5):**
  - Requires Visual Studio 2022 C++ Build Tools + Windows Driver Kit (WDK) to compile, and Administrator privileges + Windows Test Signing to load local test-signed builds.
  - **Before modifying Secure Boot or Test Signing, back up your BitLocker / device-encryption recovery key.** Boot changes can trigger recovery and weaken OS integrity protections. Always test kernel drivers inside an isolated VM.
  - Production distribution requires an EV code-signing certificate and submission through the Microsoft Hardware Dev Center (attestation or WHQL signing), as well as HVCI / Memory Integrity verification. Passing CI does not imply Microsoft production driver certification.

## Project layout

| Path | Purpose |
| --- | --- |
| [`crates/proxlyn-core/`](crates/proxlyn-core/) | `#![deny(unsafe_code)]` core library: SOCKS5, HTTP CONNECT, `TargetAddr`, `ProxySecret`, `DestinationIdentity`, `RuleEngine` |
| [`crates/proxlyn-cli/`](crates/proxlyn-cli/) | Diagnostic CLI (`proxlyn-cli`) |
| [`crates/proxlyn-secrets/`](crates/proxlyn-secrets/) | Windows Credential Manager and DPAPI secret storage backends |
| [`crates/proxlyn-windows/`](crates/proxlyn-windows/) | Safe Win32/Winsock WFP redirect context and `WSAIoctl` wrappers |
| [`driver/ProxlynDrv/`](driver/ProxlynDrv/) | KMDF WFP callout driver scaffold, INF registration, and shared C ABI header |
| [`.github/workflows/`](.github/workflows/) | CI (`ci.yml`), security (`security.yml`: Gitleaks, `cargo-audit`, `cargo-deny`), and release (`release.yml`) workflows |
| [`docs/`](docs/) | Architecture overview, ADRs, engineering standards, CI/CD, testing, and release policies |

## Documentation

- [Documentation index](docs/README.md)
- [Architecture overview](docs/architecture/overview.md) and [Architecture Decision Records (ADRs)](docs/architecture/adr/)
- [MVP task plan](docs/engineering/MVP_TASK_PLAN.md)
- [Git strategy](docs/engineering/GIT_STRATEGY.md) · [CI/CD & security pipeline](docs/engineering/CI_CD.md) · [Testing policy](docs/engineering/TESTING.md)
- [Release process & Semantic Versioning](docs/engineering/RELEASE_PROCESS.md) · [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md) · [Security policy](SECURITY.md) · [Code of Conduct](CODE_OF_CONDUCT.md)

## Contributing

Bug reports, documentation fixes, and focused pull requests are welcome. Search [existing issues](https://github.com/TheMRVX/proxlyn/issues) first and read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. **Do not report exploitable security vulnerabilities in public issues**; follow [SECURITY.md](SECURITY.md).

## License

Proxlyn is dual-licensed under either the [MIT License](LICENSE-MIT) or the [Apache License, Version 2.0](LICENSE-APACHE), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
