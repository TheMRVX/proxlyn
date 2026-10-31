# REA Setup, Integration, and Diagnostic Validation

## 1. Executive Summary

This document records the verification of the **Reverse Engineer Anything (REA)** integration within the Proxlyn engineering environment, including the MCP server configuration, provider diagnostics, supported native analysis toolchains, tool catalog constraints, and real tool invocation records.

## 2. Server Identity and MCP Registration

The Antigravity MCP integration communicates with the official `rea-agents` daemon via standard stdio JSON-RPC.

| Attribute | Measured Value |
| :--- | :--- |
| **Package Name** | `rea-agents` |
| **Package Version** | `6.7.0` |
| **Server Installation** | `%APPDATA%\npm\node_modules\rea-agents` |
| **Entrypoint Script** | `scripts\rea.mjs` |
| **Protocol Version** | `2026-07-28` |
| **Client Name** | `antigravity-client` (v1.0.0) |
| **Skill Name** | `reverse-engineer-anything` (v42) |
| **Catalog Counts** | 208 MCP tools, 153 CLI commands, 6 prompts |
| **Catalog SHA-256** | `af39310c9591bb981893ec0d2188b1bcf6e9cc8ba3ac513d5bbefc8ddcb85639` |

## 3. Analysis Provider Diagnostic Matrix

A baseline status check was executed using REA's `binary_session` probe. The local availability of each analysis provider was evaluated:

| Provider ID | Provider Name | Host Platform | Status | Diagnostics / Root Cause |
| :--- | :--- | :--- | :--- | :--- |
| `rea-pe-resources` | REA PE Resource Parser | Win32 / x64 | **AVAILABLE** | Bundled Node parser; parses PE32/PE32+ resource trees without external dependencies. |
| `gnu.objdump` | GNU objdump | Win32 / x64 | **AVAILABLE** | Discovered at `C:\msys64\ucrt64\bin\objdump.EXE`. Supports file headers, section headers, relocations, disassembly, and symbols. |
| `session` | REA Session Engine | Win32 / x64 | **AVAILABLE** | Target session lifecycle (`open_binary`, `close_binary`, `binary_session`). |
| `ghidra` | NSA Ghidra | Win32 / x64 | **NOT CONFIGURED** | `GHIDRA_INSTALL_DIR` is not set; `analyzeHeadless` unavailable; Java probe returned Win32 error 87. |
| `hopper` | Hopper Disassembler | Win32 / x64 | **UNSUPPORTED** | Host platform is `win32`. Hopper integration requires macOS. |
| `ida` | Hex-Rays IDA MCP | Win32 / x64 | **NOT CONFIGURED** | `REA_IDA_MCP_CONFIG` environment variable not set. |
| `kuna` | Kuna | Win32 / x64 | **NOT CONFIGURED** | `REA_KUNA_COMMAND` not set; PE format unsupported by Kuna provider. |

## 4. REA Tool Catalog Verification & Specific Tooling Scope

An exhaustive audit of all 208 tool schemas exposed by `rea-agents@6.7.0` (located in the MCP registry under `<appDataDir>\mcp\rea\`) was conducted to evaluate available PE inspection capabilities.

### 4.1. Tool Catalog Findings
- **Absence of `inspect_pe_imports`:** The tool `inspect_pe_imports` is **not present** in `rea-agents@6.7.0`.
- **Absence of `inspect_pe_certificates`:** Dedicated Authenticode certificate extraction tools are **not present** in `rea-agents@6.7.0`.
- **Available Native PE Tools in REA:**
  - `inspect_pe_resources`: Validates PE headers, machine type, subsystem, and parses embedded resources (manifests, versions, dialogs).
  - `inspect_with_objdump`: Wraps GNU `objdump` with supported operations: `file_headers`, `section_headers`, `disassemble`, `disassemble_all`, `relocations`, and `symbols`.
  - `open_binary` / `close_binary` / `binary_session`: Target session lifecycle and metadata indexing.

### 4.2. Tooling Strategy for Import & Certificate Verification
To provide complete and verifiable binary analysis while respecting tool boundaries:
1. REA's `inspect_with_objdump` was executed for section headers, file headers, symbols, and relocations.
2. Binary import directory tables were extracted and cross-verified using verified utilities (`objdump -p` and Python `pefile`).
3. Authenticode certificate chains and signatures were validated using native Windows cryptographic tooling (`Get-AuthenticodeSignature`).

## 5. Traceable Invocations on Target Binaries

The following live REA tool operations were executed against local Proxifier installation binaries:

### 5.1. Probe Session Status
- **Tool:** `binary_session`
- **Arguments:** `{}`
- **Outcome:** Validated running server package `rea-agents@6.7.0` and enumerated available analysis toolchains.

### 5.2. Target Opening
- **Tool:** `open_binary`
- **Arguments:** `{"path": "C:\\Program Files (x86)\\Proxifier\\Proxifier.exe"}`
- **Outcome:** Successfully opened target, validated format `pe`, kind `executable`, architecture `x86_64`, and SHA-256 `8c06f7cbd971405ff269b42aeafa09a79881818e723397fb531728b36e033f79`.

### 5.3. PE Resource Inspection
- **Tool:** `inspect_pe_resources`
- **Target 1:** `C:\Program Files (x86)\Proxifier\Proxifier.exe`
  - **Evidence ID:** `ev_5c017602bf0117d472f17053ba1b43ebd4360683626426888c8c54ee1bfa2884`
  - **Detected Format:** `pe32-plus`, Machine `0x8664` (`x86_64`)
- **Target 2:** `C:\Program Files (x86)\Proxifier\ServiceManager.exe`
  - **Evidence ID:** `ev_6112808f1a8fd2ba4f943712255851c62ac26386bc34050976f883d46251e6ec`
  - **Detected Format:** `pe32`, Machine `0x014c` (`x86`)
- **Target 3:** `C:\Program Files (x86)\Proxifier\ProxyChecker.exe`
  - **Evidence ID:** `ev_12e2132b16b2e5f9c62e992ea27e41c9a7454131218550f295ff40a77630f04a`
  - **Detected Format:** `pe32`, Machine `0x014c` (`x86`)
- **Target 4:** `C:\Program Files (x86)\Proxifier\Driver\ProxifierDrv.sys`
  - **Evidence ID:** `ev_3aa2522c26c65a71ad4f1cff26f16bcdf24c4cd14de2cd90b0630f42c7c710ed`
  - **Detected Format:** `pe32-plus`, Machine `0x8664` (`x86_64`)

### 5.4. Binary Layout and Headers via GNU objdump
- **Tool:** `inspect_with_objdump`
- **Target:** `C:\Program Files (x86)\Proxifier\Driver\ProxifierDrv.sys`
  - **Operation 1:** `file_headers`
    - **Evidence ID:** `ev_3e1819516a049feb9d804e201245c9af73f1aa44c4f6ad64e8b351e3846a85d7`
    - **Observed Format:** `pei-x86-64`, start address `0x0000000140005630`.
  - **Operation 2:** `section_headers`
    - **Evidence ID:** `ev_2909a622c07fb9f919d3bb0a7f7bf10808e7a0d31033cf8ac8d577862eb3e375`
    - **Observed Sections:** `.text` (CODE), `.rdata` (DATA), `.data` (DATA), `.pdata` (DATA), `PAGE` (CODE), `INIT` (CODE), `.rsrc` (DATA), `.reloc` (DATA).
  - **Operation 3:** `symbols`
    - **Evidence ID:** `ev_98bfb502f7e1ec5ba7d8ee4d3d3e3da3d28ac114684052343f2f7d2c5e29577f`
    - **Observed:** Stripped symbol table (`no symbols`).
  - **Operation 4:** `relocations`
    - **Evidence ID:** `ev_bc213ab0ee4d1d6c7c0d49d4b71bd5218f0c144f08b7f841afa27067da430b4c`
    - **Observed:** Relocation table present (`pei-x86-64` relocations against `.text`, `.rdata`, `PAGE`, `INIT`).

### 5.5. Target Closure
- **Tool:** `close_binary`
- **Arguments:** `{}`
- **Outcome:** Clean session release.
