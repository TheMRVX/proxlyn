# Security Policy

## Supported Versions

Only the latest release on the `main` branch receives security updates.

| Version | Supported          |
| ------- | ------------------ |
| 0.1.x   | :white_check_mark: |

## Reporting a Vulnerability

If you discover a security vulnerability in Proxlyn, do not open a public issue. Please follow these reporting procedures:

1. Draft a private security advisory via GitHub Security Advisories or contact the repository owner directly.
2. Provide a detailed summary of the vulnerability, including affected components, proof-of-concept steps, and potential impact.
3. Allow reasonable time for investigation and coordinated remediation prior to public disclosure.

## Security Principles

- **No Elevated Execution Without Approval:** Proxlyn components must run with minimum required Windows privileges. Drivers and elevated services require explicit user consent and signature verification.
- **DNS Leak Prevention:** All DNS resolution must respect the configured proxy policy to prevent query leakage.
- **Secret Isolation:** Proxy credentials and authentication tokens must never be written to plaintext log files or repository history.
- **Dependency Auditing:** Dependencies are tracked with Dependabot and subject to vulnerability scanning during CI.

## Credential Protection & Secret Lifecycle

Per [ADR-0003](docs/architecture/adr/ADR-0003-cli-and-configuration-credential-protection.md), Proxlyn enforces strict boundaries around proxy authentication credentials:

- **In-Memory Protection:** `proxlyn-core` stores passwords in `ProxySecret`, a zero-on-drop wrapper backed by `zeroize::Zeroizing<String>` with redacted `Debug` formatting (`[REDACTED]`) and no `Display` implementation. Wire-framing buffers (e.g. RFC 1929 auth payloads) are likewise zeroized on drop.
- **CLI Input Safety:** Human operators should omit password flags when passing `--username` so `proxlyn-cli` prompts interactively with terminal echo disabled. Non-interactive automation should prefer `--password-stdin` over `--password` (deprecated with a warning) or `PROXLYN_PROXY_PASSWORD` (which can be inherited by child processes).
- **Persistent Daemon Storage (Milestone 6):** Configuration files must only reference credential identifiers (`Proxlyn/proxy/<proxy-id>`), never plaintext or statically-keyed encrypted passwords. Windows Credential Manager (`CredReadW`/`CredWriteW`) and ACL-protected DPAPI (`CryptProtectData`) storage for `proxlyn-service` are tracked in Milestone 6.
