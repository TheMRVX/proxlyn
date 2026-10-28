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
