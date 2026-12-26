---
trigger: model_decision
description: Mandatory Semantic Versioning 2.0.0 and annotated Git tagging policy. Apply whenever preparing releases, bumping Cargo.toml versions, updating CHANGELOG.md, or creating Git tags.
---

## Semantic Versioning & Git Tagging (`SemVer 2.0.0`)

Proxlyn follows [Semantic Versioning 2.0.0](https://semver.org/) strictly for workspace versions and Git release tags.

### Mandatory Rules

1. **Tag Format:**
   - Every release tag MUST be an **annotated** Git tag prefixed with lowercase `v`: `vMAJOR.MINOR.PATCH` (e.g. `v0.2.0`, `v1.0.0`) or with SemVer 2.0.0 pre-release identifiers (`v0.2.0-alpha.1`, `v1.0.0-rc.1`).
   - Lightweight tags (`git tag vX.Y.Z` without `-a`) are strictly prohibited.
   - The `X.Y.Z` portion of the tag MUST match `[workspace.package].version` in root `Cargo.toml` exactly.

2. **Version Increment Policy (Conventional Commits → SemVer 2.0.0):**
   - **Pre-`1.0.0` (`0.y.z`, initial development — SemVer §4):**
     - Increment **`MINOR`** (`0.Y.0`, resetting `PATCH` to `0`) for completed milestones, new workspace crates, or breaking public API/config/ABI changes.
     - Increment **`PATCH`** (`0.y.Z`) for backward-compatible bug fixes, security fixes (`fix`), or non-breaking incremental changes between milestones.
     - Use dot-separated pre-release identifiers (`-alpha.N`, `-beta.N`, `-rc.N`, SemVer §9) for preview builds prior to promoting a milestone or `v1.0.0`.
   - **Stable (`>=1.0.0`, public API — SemVer §6–§8):**
     - **`MAJOR` (`X.0.0`):** Incompatible public API, CLI flag removal, config schema break, or wire/ABI incompatibility (`feat!:` / `BREAKING CHANGE:`).
     - **`MINOR` (`x.Y.0`):** Backward-compatible new features or protocol/rule capabilities (`feat`).
     - **`PATCH` (`x.y.Z`):** Backward-compatible bug fixes, security patches, and dependency updates (`fix`, `perf`, security `chore`).

3. **Pre-Tag Verification Gate:**
   - Tag ONLY a commit on `main` (never a feature branch or worktree commit) where all GitHub Actions `CI` and `Security` checks are green.
   - Merge an atomic release PR (`chore(release): prepare vX.Y.Z`) first that updates:
     - `Cargo.toml` (`[workspace.package].version`) and `Cargo.lock`
     - `CHANGELOG.md` (moving items from `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` with compare links at the bottom)
   - Create the annotated tag on the merged `main` commit:
     ```bash
     git tag -a vX.Y.Z -m "Release vX.Y.Z"
     ```

4. **Immutability & Authorization (SemVer §3):**
   - Once a release tag `vX.Y.Z` is pushed to `origin`, NEVER delete, overwrite, or move it. Any fix after tagging MUST ship as a new incremented version (`vX.Y.(Z+1)`).
   - Never push a release tag (`git push origin vX.Y.Z`) or publish a GitHub Release without explicit repository owner authorization.
