---
trigger: always_on
description: Consult the local (gitignored) graphify knowledge graph at graphify-out/ when available.
---

## graphify

`graphify-out/` is a **local-only, gitignored** directory and must never be committed to Git.

Rules:
- When `graphify-out/graph.json` exists locally, run `graphify query "<question>"` (CLI) or `query_graph` (MCP) for codebase or architecture questions. Use `graphify path "<A>" "<B>"` / `shortest_path` for relationships and `graphify explain "<concept>"` / `get_node` for focused concepts.
- After modifying code files in this session, run `graphify update .` locally (AST-only, no API cost) if `graphify-out/` is initialized.
- Never force-add (`git add -f`) files under `graphify-out/`.
