# Proxlyn

> Native Windows Application Proxy Router

Proxlyn is a lightweight, high-performance application-level proxy router for Windows 10/11. Built primarily in Rust with targeted Win32 integration, Proxlyn directs network traffic from Windows applications through upstream proxies based on customizable, rule-driven policies.

## Key Goals

- **Native Performance:** Built in Rust with minimal Windows-native bindings. No Electron, webview, or heavy runtime dependencies.
- **Resource Efficient:** Engineered for low memory footprint, minimal CPU overhead, and small binary size.
- **Rule Engine:** Flexible routing policies supporting application-specific rules, destination IP/CIDR filtering, port matching, and fallback chains.
- **Standard Protocol Support:** Support for SOCKS5 (RFC 1928, RFC 1929) and HTTP CONNECT (RFC 7231).
- **Clean Architecture:** Modular separation between core protocol routing, rule evaluation, Windows integration, and UI.

## Repository Structure

```text
proxlyn/
├── .github/              # GitHub Actions workflows and issue/PR templates
├── docs/                 # Architecture, engineering policies, and ADRs
│   ├── architecture/     # System architecture and ADR records
│   └── engineering/      # Git strategy, CI/CD, testing, release procedures
├── crates/               # Rust workspace crates (added in Milestone 1)
│   ├── proxlyn-core/     # Protocol parsing, connection routing, rule engine
│   └── proxlyn-cli/      # Diagnostic command-line interface
├── AGENTS.md             # Persistent operating guidelines for AI agents
├── CHANGELOG.md          # Curated human-readable change log
├── CONTRIBUTING.md       # Contribution guidelines and engineering standards
└── SECURITY.md           # Security disclosure policy and boundaries
```

## Building Locally

### Prerequisites

- Windows 10/11 x64
- Rust 1.85+ (MSVC toolchain recommended)
- Git 2.40+

### Low-Resource Compilation

For resource-constrained machines (low RAM/CPU):

```powershell
$env:CARGO_BUILD_JOBS = "2"
cargo check --workspace -j 2
cargo test --workspace -j 2
```

### CLI Proxy Verification

Verify connectivity through an upstream SOCKS5 proxy:

```powershell
# Anonymous SOCKS5 proxy
cargo run -p proxlyn-cli -- test-proxy --proxy 127.0.0.1:1080 --target api.github.com:443

# Authenticated SOCKS5 proxy (recommended: interactive no-echo prompt)
cargo run -p proxlyn-cli -- test-proxy --proxy 10.0.0.1:1080 --target 1.1.1.1:80 --username myuser

# Authenticated SOCKS5 proxy for scripts (recommended: read password from stdin)
"mypass" | cargo run -p proxlyn-cli -- test-proxy --proxy 10.0.0.1:1080 --target 1.1.1.1:80 --username myuser --password-stdin

# Authenticated SOCKS5 proxy for CI/containers (environment variable)
$env:PROXLYN_PROXY_PASSWORD = "mypass"
cargo run -p proxlyn-cli -- test-proxy --proxy 10.0.0.1:1080 --target 1.1.1.1:80 --username myuser
```

## Governance and Workflow

Proxlyn follows a strict GitHub-first engineering workflow:
- **Trunk-based development:** `main` is protected and deployable.
- **Worktree isolation:** Features are developed in `.worktrees/`.
- **Conventional commits:** Commit history adheres to Conventional Commits 1.0.0.
- **Automated CI:** PRs require passing lint, format, and test checks prior to squash merge.

Refer to [`docs/engineering/GIT_STRATEGY.md`](docs/engineering/GIT_STRATEGY.md) and [`AGENTS.md`](AGENTS.md) for detailed guidelines.

## Community & License

- **Code of Conduct:** Participation in this project is governed by our [Code of Conduct](CODE_OF_CONDUCT.md).
- **License:** Dual-licensed under either the [MIT License](LICENSE-MIT) or the [Apache License, Version 2.0](LICENSE-APACHE), at your option.
