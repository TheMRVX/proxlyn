# Research Limitations, Tooling Constraints, and Epistemic Boundaries

## 1. Overview

This document explicitly defines the technical boundaries, tool catalog constraints, and epistemic classifications governing the reverse-engineering research conducted on Proxifier for the Proxlyn project.

## 2. Tooling and Provider Constraints

| Tool / Provider | Status | Constraint / Root Cause | Impact on Research |
| :--- | :--- | :--- | :--- |
| **`rea-agents@6.7.0` Catalog** | Active / Evaluated | Catalog does not contain `inspect_pe_imports` or `inspect_pe_certificates`. | Verified native tools (`objdump -p`, `pefile`, `Get-AuthenticodeSignature`) were utilized to extract complete import tables and certificates. |
| **NSA Ghidra** | Not Configured | `GHIDRA_INSTALL_DIR` not configured on host; Java process probe failed (`Win32 87`). | Whole-program decompilation and control-flow graph (CFG) generation were omitted. |
| **Hopper Disassembler** | Unsupported Host | Host OS is Windows (`win32`); Hopper integration requires macOS. | No impact; Windows tooling utilized. |
| **IDA Pro MCP** | Not Configured | `REA_IDA_MCP_CONFIG` environment variable not set. | Disassembly and header inspection performed via GNU `objdump` instead. |
| **Kuna** | Not Configured | Executable path unconfigured; PE format unsupported by provider. | No impact. |

## 3. Hardware and Resource Discipline

Development and analysis were performed on a resource-constrained development environment:
- Avoided memory-intensive background decompilation indexing or heavy Java/Ghidra heaps.
- Prioritized lightweight, bounded static inspection: REA's `open_binary`, `inspect_pe_resources`, `inspect_with_objdump`, and script-based PE analysis.
- Analysis tasks completed with zero disruption to the host environment.

## 4. Safety and System Boundaries

All research strictly adhered to the safety boundaries defined in `AGENTS.md`:
1. **No Kernel Driver Loading:** `ProxifierDrv.sys` was inspected statically as a binary file. It was not loaded into the host kernel.
2. **No Live Kernel Debugging / Interception:** Did not attach kernel debuggers or inject packets into the host physical adapter.
3. **No Proprietary Code Reproduction:** Clean-room boundaries were rigorously preserved. No assembly routines, proprietary data structures, licensing logic, or copyrighted materials were reproduced.
4. **No Private Traffic Inspection:** No private user network packets or credentials were intercepted.
5. **No CI Driver Loading:** Kernel drivers and test-signing modes are never installed or enabled in automated GitHub Actions CI runners.

## 5. Standardized Epistemic Classifications

Findings throughout the research documentation are classified into six rigorous epistemic categories:

1. **`STATIC_BINARY_OBSERVATION` (High Confidence):**
   - Directly observed attributes in binary files: PE headers, section layouts, machine types, sizes, hashes, embedded strings, and imported API symbols from `fwpkclnt.sys`, `ntoskrnl.exe`, `WS2_32.dll`, `KERNEL32.dll`, and `ADVAPI32.dll`.
   - Manifest contents and INF driver registration directives (`WFPCALLOUTS`, `ClassGuid`).
   - Authenticode certificate signatures and timestamps verified via `Get-AuthenticodeSignature`.

2. **`CONTROLLED_RUNTIME_OBSERVATION` (High Confidence):**
   - Measurements observed during controlled test execution, such as Proxlyn's mock SOCKS5 client integration tests in CI.
   - *Note: Proxifier itself was not executed under a live runtime packet capture harness during this phase.*

3. **`VENDOR_DOCUMENTATION` (External Grounding):**
   - Documented feature behaviors, UI options, and profile configuration semantics published in official vendor manuals.

4. **`MICROSOFT_DOCUMENTATION` (Authoritative System Specification):**
   - Official Windows Filtering Platform (WFP) architecture specifications for `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4/V6`, `FWPS_CONNECT_REQUEST0`, `localRedirectContext`, and Winsock control codes `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT` and `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS`.

5. **`INFERENCE` (Engineering Deductions):**
   - Deductions connecting observed static symbols to system behavior (e.g., inferring that Proxifier uses `\\.\pipe\proxifier` for IPC between UI and Service based on string tables and named pipe APIs).

6. **`UNKNOWN` (Explicitly Unverified):**
   - Details that cannot be confirmed without dynamic kernel tracing or proprietary key access, such as the exact cryptographic key derivation in `<Encryption mode="basic|aes" />`.

## 6. GitHub Quality Gate Verification and Review Standards

### 6.1. GitHub Actions Status vs. Commit Status API
- Modern GitHub Actions workflow runs populate the GitHub **Check Runs API** (`/repos/{owner}/{repo}/commits/{ref}/check-runs`) rather than the legacy combined commit status API (`/repos/{owner}/{repo}/statuses`).
- Verification of CI gates must inspect actual Check Runs (`Metadata & Validation` and `Rust Windows Suite`) or query GitHub CLI (`gh pr checks <PR>` or `gh api repos/{owner}/{repo}/commits/{ref}/check-runs`).
- An empty or pending result from the legacy status endpoint does not indicate that GitHub Actions failed or is unconfigured.

### 6.2. Engineering Self-Review Standards
- Automated agent reviews are structured self-audits and checklists recorded in pull request descriptions.
- Self-reviews verify code formatting (`cargo fmt`), static linting (`cargo clippy`), test execution (`cargo test`), path privacy, and architectural consistency.
- Self-reviews are transparently documented as automated engineering checklists and are never represented as independent third-party human reviews.
