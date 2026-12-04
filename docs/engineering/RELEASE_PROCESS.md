# Release Process

## 1. Versioning Specification (`SemVer 2.0.0`)

Proxlyn adheres strictly to [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html) (`MAJOR.MINOR.PATCH` with optional pre-release identifiers).

### Pre-`1.0.0` Development (`0.y.z`, SemVer §4)
- **MINOR (`0.Y.0`):** Completed milestone, newly added workspace crate, or breaking public API, configuration schema, or driver ABI change. Resets `PATCH` to `0`.
- **PATCH (`0.y.Z`):** Backward-compatible bug fixes, security remediations, or non-breaking incremental additions between milestones.
- **Pre-release (`0.y.z-alpha.N`, `0.y.z-beta.N`, `1.0.0-rc.N`):** Preview builds prior to promoting a milestone or `v1.0.0` (dot-separated numeric identifiers per SemVer §9).

### Stable Releases (`>=1.0.0`, SemVer §6–§8)
- **MAJOR (`X.0.0`):** Incompatible public API, CLI flag removal, configuration schema break, or wire/driver ABI break (`feat!:` / `BREAKING CHANGE:`).
- **MINOR (`x.Y.0`):** Backward-compatible new features, rule engine extensions, or protocol support (`feat`).
- **PATCH (`x.y.Z`):** Backward-compatible bug fixes, security remediations, dependency patches, and performance enhancements (`fix`, `perf`, security `chore`).

## 2. Tagging Policy

- **Format:** All Git release tags MUST be **annotated tags** prefixed with lowercase `v` (`vX.Y.Z` or `vX.Y.Z-rc.N`), matching `[workspace.package].version` in `Cargo.toml` without the `v` prefix. Lightweight tags (`git tag vX.Y.Z`) are prohibited.
- **Branch Restriction:** Tags MUST only be created on commits already merged to `main` with all required `CI` and `Security` (Gitleaks + `cargo-audit`) checks passing.
- **Immutability (SemVer §3):** Once a tag `vX.Y.Z` is pushed to `origin`, it MUST NEVER be deleted, moved, or overwritten. Any post-release fix MUST be released under a new incremented version (`vX.Y.(Z+1)`).
- **Authorization:** Pushing release tags and publishing GitHub Releases require explicit repository owner authorization.

## 3. Release Lifecycle

1. **Milestone Completion:** Verify all issues targeted for the release are closed and verified on `main`.
2. **Version Bump & Lockfile Sync:** Update `[workspace.package].version` in root `Cargo.toml` to `X.Y.Z` and verify `Cargo.lock` updates cleanly.
3. **Changelog Preparation:** Move entries from `## [Unreleased]` in `CHANGELOG.md` into `## [X.Y.Z] - YYYY-MM-DD` (Keep a Changelog 1.1.0 format) and update version comparison links at the bottom of `CHANGELOG.md`.
4. **Knowledge Graph Sync:** Run `graphify update .` so `graphify-out/` reflects the release state.
5. **Release PR:** Submit an atomic release PR (`chore(release): prepare vX.Y.Z`) from an isolated worktree and squash-merge to `main` once all `CI` and `Security` checks pass.
6. **Annotated Tagging:** After the release PR merges to `main` and with owner approval, create and push an annotated (and optionally GPG/SSH-signed) tag on the merged `main` commit:
   ```bash
   git checkout main
   git pull --ff-only origin main
   git tag -a vX.Y.Z -m "Release vX.Y.Z"
   git push origin vX.Y.Z
   ```
7. **Automated Release Workflow (`.github/workflows/release.yml`):** Pushing an annotated `v*` tag triggers the `Release` workflow automatically:
   - Validates strict SemVer 2.0.0 tag syntax, `origin/main` ancestry, and equality with `[workspace.package].version` in `Cargo.toml`.
   - Executes all Rust quality gates (`fmt`, `clippy -D warnings`, `test --locked`) and parallel security gates (SHA-256 verified Gitleaks + `cargo-audit`).
   - Builds `proxlyn-cli.exe` (`x86_64-pc-windows-msvc`), smoke-tests it, packages `proxlyn-<tag>-windows-x64.zip` with legal/documentation files, verifies archive integrity, and computes `SHA256SUMS.txt`.
   - Publishes the GitHub Release with changelog notes and automatically flags `-alpha`/`-beta`/`-rc` tags as **Pre-release**.
   - Supports manual `workflow_dispatch` dry-runs (`publish: false` by default) to test packaging without publishing.

## 4. Signing and Security

- Production release binaries and Windows kernel drivers require valid digital signatures prior to broad public distribution.
- Production signing certificates and private keys remain strictly outside the repository and are never committed or exposed in CI logs.
