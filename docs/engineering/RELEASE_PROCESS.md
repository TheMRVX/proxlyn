# Release Process

## 1. Versioning Specification

Proxlyn adheres strictly to [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html):
- **MAJOR (`x.0.0`):** Incompatible API, configuration schema, or protocol changes.
- **MINOR (`0.x.0`):** Backward-compatible new features, rule engine extensions, or protocol support.
- **PATCH (`0.0.x`):** Backward-compatible bug fixes, security remediations, and performance enhancements.

## 2. Release Lifecycle

1. **Milestone Completion:** All issues assigned to the release milestone must be closed and verified on `main`.
2. **Changelog Preparation:** Update `CHANGELOG.md` converting unreleased bullet points into a versioned section with release date.
3. **Version Bump:** Update crate versions in `Cargo.toml`.
4. **Release PR:** Submit an atomic release PR (`chore(release): prepare vX.Y.Z`).
5. **Tagging:** After PR merges to `main`, create an annotated, signed git tag:
   ```bash
   git tag -a vX.Y.Z -m "Release vX.Y.Z"
   git push origin vX.Y.Z
   ```
6. **Artifact Generation:** GitHub Actions builds release binaries (`proxlyn-cli.exe`) from the tagged commit, computes SHA256 checksums, and attaches them to the GitHub Release.

## 3. Signing and Security

- Release binaries and future Windows drivers require digital signatures before public distribution.
- Production signing certificates and keys remain strictly outside the repository and are never committed or exposed in CI logs.
