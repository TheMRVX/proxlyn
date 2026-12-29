# CI/CD Architecture and Automation

## 1. Overview

Proxlyn uses GitHub Actions as its primary continuous integration and verification system. The CI/CD workflows enforce code health, memory safety, Windows-native verification, secret scanning, Rust dependency vulnerability auditing, and documentation integrity.

## 2. Trigger Strategy

Workflows trigger on:
- `pull_request` targeting `main` (`CI`, `Security`, and path-filtered `Docs CI`).
- `push` to `main` (`CI`, `Security`, and path-filtered `Docs CI`).
- `push` of annotated SemVer tags matching `v*` (`Release`).
- Weekly `schedule` (`0 6 * * 1`, Mondays at 06:00 UTC) for the `Security` workflow to catch newly published RustSec advisories.
- `workflow_dispatch` for manual verification (`CI`, `Security`, `Docs CI`, and dry-run/publish `Release`).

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
   - Uses repository-root [`.gitleaks.toml`](../../.gitleaks.toml), which inherits the default Gitleaks ruleset (`useDefault = true`) and allowlists local build, VCS, and gitignored directories (`target/`, `.git/`, `.worktrees/`, and `graphify-out/`).
2. **Rust Dependency & License Audit (`Rust Dependency Audit`):**
   - Checks out the repository (`actions/checkout@v7`) and installs `cargo-audit` and `cargo-deny` via `taiki-e/install-action@v2`.
   - Runs `cargo audit` to check `Cargo.lock` against the RustSec Advisory Database.
   - Runs `cargo deny check licenses bans sources` against repository-root [`deny.toml`](../../deny.toml) to enforce permissive OSS license compatibility (`MIT OR Apache-2.0`), disallow wildcard dependencies, and restrict crates to `crates.io`.

## 5. Documentation Integrity Pipeline (`.github/workflows/docs-ci.yml`)

The `Docs CI` workflow runs unconditionally on every push and pull request targeting `main` (reporting **`Docs CI / docs-check`**) on `ubuntu-latest` with `permissions: contents: read`, `concurrency` cancellation, and a 10-minute timeout so it can serve cleanly as a required status check:

1. **Markdown Structural Linting (`DavidAnson/markdownlint-cli2-action@v19`):**
   - Validates heading hierarchy, link syntax, duplicate sibling headings, and formatting rules across root `*.md`, `docs/**/*.md`, `driver/**/*.md`, and `.agents/**/*.md` using repository-root [`.markdownlint-cli2.jsonc`](../../.markdownlint-cli2.jsonc).
2. **Link Verification (`lycheeverse/lychee-action@v2`):**
   - Verifies internal relative file links and external URLs across all tracked Markdown files using repository-root [`.lychee.toml`](../../.lychee.toml), excluding `target/`, `.worktrees/`, `docs/archive/`, `graphify-out/`, and loopback/example placeholders.

## 6. Kernel Driver WDK Pipeline (`.github/workflows/driver-wdk.yml`)

The `Driver WDK Build` workflow compiles `driver/ProxlynDrv/ProxlynDrv.vcxproj` (`Debug|x64` and `Release|x64`) on `windows-latest` using Microsoft's official WDK NuGet packages (`Microsoft.Windows.WDK.x64 10.0.28000.3231`):

- Triggers on `push` / `pull_request` to `main` touching `driver/**` or `.github/workflows/driver-wdk.yml`, and on `workflow_dispatch`.
- Compiles with `/W4 /WX`, `/p:PreferredToolArchitecture=x64`, and strict PREfast `/p:RunCodeAnalysis=true /p:CodeAnalysisTreatWarningsAsErrors=true`.
- Verifies and uploads `ProxlynDrv.sys` and `ProxlynDrv.inf` as workflow artifacts (never installs unsigned drivers or enables test-signing in CI per `ADR-0002` §5).

## 7. Automated Release Pipeline (`.github/workflows/release.yml`)

The `Release` workflow automates Windows x64 packaging and GitHub Release publication on `v*` tag pushes (and supports manual dry-runs via `workflow_dispatch`):

1. **Tag & Version Verification (`Build & Package Release (Windows x64)`):**
   - Validates strict SemVer 2.0.0 tag syntax (`vMAJOR.MINOR.PATCH[-prerelease]`), verifies the tagged commit is an ancestor of `origin/main`, and enforces exact equality with `[workspace.package].version` in `Cargo.toml`.
   - Re-runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked` before building `x86_64-pc-windows-msvc` release binaries.
   - Smoke-tests `proxlyn-cli.exe version` and `proxlyn-service.exe --version`, packages both binaries into `proxlyn-<tag>-windows-x64.zip` with legal/documentation files, verifies extracted archive contents, and writes `SHA256SUMS.txt`.
2. **Release Security Gate (`Release Security Gate (Gitleaks & Cargo Audit)`):**
   - Runs in parallel on `ubuntu-latest` against the exact tagged commit with SHA-256 verified Gitleaks `v8.30.1`, `cargo-audit`, and `cargo-deny`.
3. **Publication (`Publish GitHub Release`):**
   - Elevates to `permissions: contents: write` solely for release publication after both build and security gates pass.
   - Extracts version-specific notes from `CHANGELOG.md`, attaches `proxlyn-<tag>-windows-x64.zip` and `SHA256SUMS.txt`, and automatically marks `-alpha`/`-beta`/`-rc` tags as GitHub Pre-releases.
4. **Version Metadata Sync (`Sync Version Metadata to main`):**
   - Runs after `publish` with `permissions: contents: write, pull-requests: write`.
   - Checks `Cargo.toml` on `main` against the released tag version; exits cleanly when already synchronized (idempotent), or otherwise opens a PR (`chore/sync-version-v<version>`) updating `Cargo.toml` and the local `proxlyn-*` entries in `Cargo.lock` while respecting the `Protect main` ruleset.

## 8. Runner & Security Policies

- **Runner Environments:** Windows-hosted runners (`windows-latest`) for native Windows build, lint, and test verification (`.github/workflows/ci.yml`), and Linux-hosted runners (`ubuntu-latest`) for secret scanning, dependency auditing, and documentation checks (`.github/workflows/security.yml`, `.github/workflows/docs-ci.yml`).
- **Minimum Permissions:** Set `permissions: contents: read` globally, elevating only when necessary (e.g., release publication).
- **Pinned Actions & Tooling:** Pin actions to reviewed full commit SHAs or official major releases (`actions/checkout@v7`, `dtolnay/rust-toolchain@stable`, `swatinem/rust-cache@v2`, `taiki-e/install-action@v2`, `DavidAnson/markdownlint-cli2-action@v19`, `lycheeverse/lychee-action@v2`), and verify downloaded release archives against pinned SHA-256 checksums (Gitleaks `v8.30.1`).
- **No Unsafe Execution:** No execution of untrusted code in elevated contexts (`pull_request_target`). No automated kernel driver installation in standard PR CI.
- **Dependency Caching:** Use `swatinem/rust-cache` to accelerate build times and minimize CPU consumption.

## 9. Branch Protection Requirements

The `main` branch ruleset requires:
- Pull request before merging.
- Successful completion of the `ci` status check.
- Linear history (enforced via squash merge).
- No force pushes or branch deletions.
