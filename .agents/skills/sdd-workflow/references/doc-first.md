# Doc-First Pre-Generation Checklist (Proxlyn)

Run these 5 checks before creating or editing any specification, architecture document, or ADR:

1. **Inventory Overlap:** List existing docs and ADRs covering this domain with exact `file:line` references:
   - `docs/architecture/overview.md`
   - `docs/architecture/adr/ADR-*.md`
   - `docs/specs/*.md`
   - `docs/engineering/MVP_TASK_PLAN.md` and policy docs under `docs/engineering/`
   - `driver/README.md`, `SECURITY.md`, and `README.md`
2. **Reuse / Extend / New:** Classify every section (`Architecture`, `Protocol / ABI Contracts`, `Data Model`, `Security`, `Testing`, `Rollout`) as `REUSE`, `EXTEND`, or `NEW`. Default to `EXTEND` in place; never create parallel `*-v2.md` files, duplicate `docs/decisions/` directories, or append `## Update` blocks.
3. **Respect ADR Immutability:** Never edit or strike through accepted ADRs in `docs/architecture/adr/`. Mark a superseded ADR `status: superseded by ADR-NNNN` and add a new sequential `ADR-NNNN-<kebab-title>.md` referencing it.
4. **Preserve Stable Boundaries:** List existing crate names, public Rust types (`RuleEngine`, `DestinationIdentity`, `ProxySecret`, `ProxlynRedirectContext`), CLI flags, and C ABI structs (`driver/ProxlynDrv/shared_abi.h`) that must stay backward-compatible (or require a SemVer bump).
5. **Downstream Impact:** List downstream docs (`README.md`, `CHANGELOG.md`, `SECURITY.md`, `driver/README.md`, `docs/engineering/MVP_TASK_PLAN.md`) that must be updated via `proxlyn-doc-maintainer` in the same PR.

If contradictory docs or duplicate design files exist, stop and report drift to the owner before generating new content.
