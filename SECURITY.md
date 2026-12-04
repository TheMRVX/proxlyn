# Security Policy

## Supported Versions

Only the latest pre-release / release on the `main` branch receives security updates.

| Version | Supported          |
| ------- | ------------------ |
| 0.3.x   | :white_check_mark: |

## Reporting a Vulnerability

If you discover a security vulnerability in Proxlyn, do not open a public issue. Please follow these reporting procedures:

1. Draft a private security advisory via GitHub Security Advisories or contact the repository owner directly.
2. Provide a detailed summary of the vulnerability, including affected components, proof-of-concept steps, and potential impact.
3. Allow reasonable time for investigation and coordinated remediation prior to public disclosure.

## Security Principles

- **No Elevated Execution Without Approval:** Proxlyn user-mode crates and CLI run without administrator privileges. Future kernel drivers and Windows services require explicit user consent and proper code signing.
- **Explicit Routing & Leak Boundaries:** Planned transparent interception targets TCP connections; UDP, QUIC/HTTP3, and DNS-over-UDP are not currently intercepted. Application path/binary-name rules are a routing policy, not a security boundary against local malware.
- **Secret Isolation:** Proxy credentials and authentication tokens must never be written to plaintext logs or repository history. Automated Gitleaks secret scanning runs on every push and pull request.
- **Dependency & License Auditing:** Dependencies are tracked with Dependabot and verified in CI using RustSec (`cargo-audit`) and `cargo-deny` (`deny.toml` license, ban, and source policies).

## Credential Protection & Secret Lifecycle

Per [ADR-0003](docs/architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md), Proxlyn enforces clear boundaries around proxy authentication credentials:

- **In-Memory Protection (Best-Effort):** `proxlyn-core` stores passwords in `ProxySecret`, a wrapper backed by `zeroize::Zeroizing<String>` with redacted `Debug` formatting (`ProxySecret([REDACTED])`) and no `Display` implementation. Protocol authentication buffers are likewise wrapped in `Zeroizing`. Note that `zeroize` is best-effort and does not defend against memory paging/swap, stack copies, or crash dumps.
- **CLI Input Safety:** Command-line `--password` flags are not supported. Human operators should pass `--username` on an interactive terminal so `proxlyn-cli` prompts with echo disabled. Automation should prefer `--password-stdin` (trailing CR/LF trimmed; avoid literal secrets in shell history) over `PROXLYN_PROXY_PASSWORD` (which is readable by same-user processes and inherited by child processes).
- **Persistent Storage (`proxlyn-secrets`):** Configuration files must only reference credential identifiers (`Proxlyn/proxy/<proxy-id>`), never plaintext or statically keyed encrypted passwords. Interactive credentials use Windows Credential Manager (`CredReadW`/`CredWriteW`), while service credentials use DPAPI (`CRYPTPROTECT_LOCAL_MACHINE`), which requires strict Windows file DACLs (`SYSTEM`, service account, `Administrators`) and optional entropy when persisted on disk.
