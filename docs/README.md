# Proxlyn Documentation

This directory contains the authoritative technical and engineering documentation for Proxlyn.

## Contents

- **[Architecture](architecture/)**
  - [System Overview](architecture/overview.md): Component breakdown, data flow, and runtime boundaries.
  - [Architecture Decision Records (ADRs)](architecture/adr/): Permanent records of significant architectural and technical decisions.
- **[Reverse Engineering Research](research/)**
  - [REA Setup and Validation](research/REA_SETUP_AND_VALIDATION.md): REA MCP server status, provider diagnostics, and execution records.
  - [Proxifier Native Windows Analysis](research/PROXIFIER_NATIVE_ANALYSIS.md): Binary PE inspection, hashes, WFP callout driver, and import tables.
  - [Proxifier Behavioral Analysis](research/PROXIFIER_BEHAVIORAL_ANALYSIS.md): XML profile schemas, rule processing, and loop prevention.
  - [Feature Compatibility Matrix](research/PROXIFIER_FEATURE_MATRIX.md): Granular comparison between observed target behavior and Proxlyn.
  - [Proxlyn Gap Analysis](research/PROXLYN_GAP_ANALYSIS.md): Architectural delta and corrected development roadmap.
  - [Research Limitations](research/RESEARCH_LIMITATIONS.md): Tooling constraints, resource boundaries, and epistemic classifications.
- **[Engineering Policies](engineering/)**
  - [MVP Atomic Task Plan](engineering/MVP_TASK_PLAN.md): Dependency-ordered atomic task breakdown from Milestone 3 through MVP v1.0.
  - [Subagent & Documentation Playbook](engineering/SUBAGENT_PLAYBOOK.md): Multi-agent orchestration, `doc-maintainer` subagent contract, and skill mappings.
  - [Git Strategy](engineering/GIT_STRATEGY.md): Branching, commits, worktrees, and repository governance.
  - [Development Workflow](engineering/DEVELOPMENT_WORKFLOW.md): Issue-to-merge lifecycle, self-review, and quality standards.
  - [CI/CD Pipeline](engineering/CI_CD.md): GitHub Actions automation, quality gates, and runner configuration.
  - [Testing Policy](engineering/TESTING.md): Testing tiers, deterministic mocks, and verification matrices.
  - [Release Process](engineering/RELEASE_PROCESS.md): Semantic versioning, tagging, and artifact provenance.
