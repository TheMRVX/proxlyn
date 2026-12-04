# CI/CD Architecture and Automation

## 1. Overview

Proxlyn uses GitHub Actions as its primary continuous integration and verification system. The CI/CD workflows enforce code health, memory safety, Windows-native verification, secret scanning, and Rust dependency vulnerability auditing.

## 2. Trigger Strategy

Workflows trigger on:
- `pull_request` targeting `main` (`CI` and `Security`).
- `push` to `main` (`CI` and `Security`).
- Weekly `schedule` (`0 6 * * 1`, Mondays at 06:00 UTC) for the `Security` workflow to catch newly published RustSec advisories.
- `workflow_dispatch` for manual verification (`CI` and `Security`).

## 3. Quality Gate Pipeline (`.github/workflows/ci.yml`)

Every pull request must pass the Windows-native `CI` workflow:

```text
┌────────────────────────────────────────────────────────────────────┐
│                         GitHub Actions CI                          │
├────────────────────────────────────────────────────────────────────┤
│ 1. Metadata & Validation: Required repository governance files     │
│ 2. Format Check: cargo fmt --all -- --check                        │
│ 3. Clippy Lint: cargo clippy --workspace --all-targets --locked    │
│ 4. Test Suite: cargo test --workspace --locked                     │
│ 5. Build Check: cargo build --workspace --locked                   │
└────────────────────────────────────────────────────────────────────┘
```

## 4. Security Verification Pipeline (`.github/workflows/security.yml`)

The `Security` workflow runs on `ubuntu-latest` with `permissions: contents: read` and enforces automated secret and dependency hygiene:

1. **Secret Scanning (`Secret Scanning (Gitleaks)`):**
   - Checks out full git history (`actions/checkout@v7` with `fetch-depth: 0`).
   - Downloads the pinned Gitleaks release (`v8.30.1`) and verifies its SHA-256 digest before extraction and execution.
   - Runs `gitleaks git --redact --verbose --config .gitleaks.toml .` across commit history and `gitleaks dir --redact --verbose --config .gitleaks.toml .` across the working tree.
   - Uses repository-root [`.gitleaks.toml`](../../.gitleaks.toml), which inherits the default Gitleaks ruleset (`useDefault = true`) and allowlists only local build and VCS paths (`target/`, `.git/`, and `.worktrees/`).
2. **Rust Dependency Audit (`Rust Dependency Audit`):**
   - Checks out the repository (`actions/checkout@v7`) and installs `cargo-audit` via `taiki-e/install-action@v2`.
   - Runs `cargo audit` to check `Cargo.lock` against the RustSec Advisory Database.

## 5. Runner & Security Policies

- **Runner Environments:** Windows-hosted runners (`windows-latest`) for native Windows build, lint, and test verification (`.github/workflows/ci.yml`), and Linux-hosted runners (`ubuntu-latest`) for secret scanning and dependency auditing (`.github/workflows/security.yml`).
- **Minimum Permissions:** Set `permissions: contents: read` globally, elevating only when necessary (e.g., for PR status checks).
- **Pinned Actions & Tooling:** Pin actions to reviewed full commit SHAs or official major releases (`actions/checkout@v7`, `dtolnay/rust-toolchain@stable`, `swatinem/rust-cache@v2`, `taiki-e/install-action@v2`), and verify downloaded release archives against pinned SHA-256 checksums (Gitleaks `v8.30.1`).
- **No Unsafe Execution:** No execution of untrusted code in elevated contexts (`pull_request_target`). No automated kernel driver installation in standard PR CI.
- **Dependency Caching:** Use `swatinem/rust-cache` to accelerate build times and minimize CPU consumption.

## 6. Branch Protection Requirements

The `main` branch ruleset requires:
- Pull request before merging.
- Successful completion of the `ci` status check.
- Linear history (enforced via squash merge).
- No force pushes or branch deletions.
