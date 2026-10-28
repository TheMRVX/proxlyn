# Research Limitations, Tooling Constraints, and Epistemic Boundaries

## 1. Overview

This document explicitly defines the boundaries, technical limitations, and epistemic classifications governing the reverse-engineering research conducted on Proxifier for the Proxlyn project.

## 2. Tooling and Provider Constraints

| Tool / Provider | Status | Constraint / Root Cause | Impact on Research |
| :--- | :--- | :--- | :--- |
| **NSA Ghidra** | Not Configured | `GHIDRA_INSTALL_DIR` not configured on host; Java process probe failed (`Win32 87`). | Whole-program decompilation and control-flow graph (CFG) generation were omitted. |
| **Hopper Disassembler** | Unsupported Host | Host OS is Windows (`win32`); Hopper integration requires macOS. | No impact; alternative Windows tooling utilized. |
| **IDA Pro MCP** | Not Configured | `REA_IDA_MCP_CONFIG` environment variable not set. | Disassembly was performed via GNU objdump instead. |
| **Kuna** | Not Configured | Executable path unconfigured; PE file format unsupported by provider. | No impact. |

## 3. Hardware and Resource Discipline

Development and analysis were performed on a resource-constrained laptop with limited memory and CPU cores:
- Avoided whole-program decompiler indexing or headless Ghidra batches that consume gigabytes of heap memory.
- Prioritized bounded static analysis tools: REA's `inspect_pe_resources`, `open_binary`, `inspect_with_objdump`, and lightweight PE parsing scripts.
- Analysis operations completed in seconds with negligible CPU and memory impact.

## 4. Safety and System Boundaries

All research strictly adhered to the safety boundaries defined in `AGENTS.md`:
1. **No Kernel Driver Installation:** `ProxifierDrv.sys` was inspected statically as a regular file. It was not loaded or executed in the host kernel.
2. **No Elevated Network Interception:** Did not attach kernel debuggers or inject packets into the host physical adapter.
3. **No Proprietary Code Reproduction:** Clean-room principles were preserved. No disassembled assembly routines, proprietary logic, licensing validation routines, or copyrighted assets were reproduced.
4. **No Private Traffic Inspection:** No user network packets, credentials, or TLS sessions were intercepted or inspected.

## 5. Epistemic Classifications

Findings throughout the research documentation are classified into distinct confidence categories:

1. **Directly Observed Facts (High Confidence):**
   - PE architecture, headers, and section layouts observed via REA and GNU objdump.
   - Import table entries from `fwpkclnt.sys`, `KERNEL32.dll`, `WS2_32.dll`, and `ADVAPI32.dll`.
   - INF callout driver registration (`Class = WFPCALLOUTS`, `ClassGuid = {57465043-616C-6C6F-7574-5F636C617373}`).
   - Configuration profile XML schemas (`.ppx`) and string tables (`\\.\ProxifierDrv`, `\\.\pipe\proxifier`).

2. **Facts Grounded in Microsoft Documentation (Authoritative):**
   - Mechanics of WFP ALE connection redirection (`ALE_CONNECT_REDIRECT_V4` / `_V6`).
   - Retrieval of original target addresses via `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`.
   - User-mode WFP redirection capabilities via `FwpmFilterAdd0`.

3. **Hypotheses (Moderate Confidence):**
   - Proxifier uses named pipes (`\\.\pipe\proxifier`) for GUI-to-Service synchronization and status updates.
   - The driver uses the `activeFlowCount` IOCTL parameter to report connection counts to the user-mode GUI.

4. **Unknowns (Explicitly Acknowledged):**
   - The internal binary data structure of Proxifier's proprietary profile encryption mode (`<Encryption mode="basic|aes" />`).
   - Internal memory layout of kernel flow context objects in `ProxifierDrv.sys` (unnecessary for clean-room implementation).
