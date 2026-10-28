# CI/CD Architecture and Automation

## 1. Overview

Proxlyn uses GitHub Actions as its primary continuous integration and verification system. The CI pipeline functions as the automated enforcement mechanism for code health, memory safety, and cross-platform correctness on Windows runners.

## 2. Trigger Strategy

Workflows trigger on:
- `pull_request` targeting `main`.
- `push` to `main`.
- `workflow_dispatch` for manual verification.

## 3. Quality Gate Pipeline

Every pull request must pass the following sequence of checks:

```text
┌────────────────────────────────────────────────────────┐
│                   GitHub Actions CI                    │
├────────────────────────────────────────────────────────┤
│ 1. Metadata Check: Conventional PR title & commits     │
│ 2. Formatting Check: cargo fmt --all -- --check        │
│ 3. Lint Check: cargo clippy --workspace --all-targets  │
│ 4. Unit & Integration Tests: cargo test --workspace    │
│ 5. Windows Compilation Check: Build x64 MSVC target    │
└────────────────────────────────────────────────────────┘
```

## 4. Runner & Security Policies

- **Runner Environment:** Windows-hosted runners (`windows-latest`) for native Windows verification.
- **Minimum Permissions:** Set `permissions: contents: read` globally, elevating only when necessary (e.g., for PR status checks).
- **Pinned Actions:** Pin actions to reviewed full commit SHAs or official major releases (`actions/checkout@v4`, `dtolnay/rust-toolchain@stable`, `swatinem/rust-cache@v2`).
- **No Unsafe Execution:** No execution of untrusted code in elevated contexts (`pull_request_target`). No automated kernel driver installation in standard PR CI.
- **Dependency Caching:** Use `swatinem/rust-cache` to accelerate build times and minimize CPU consumption.

## 5. Branch Protection Requirements

The `main` branch ruleset requires:
- Pull request before merging.
- Successful completion of the `ci` status check.
- Linear history (enforced via squash merge).
- No force pushes or branch deletions.
