# ADR-0003: Command-Line and Configuration Credential Protection

## Status
Accepted

## Date
2026-10-28

## Context
During security auditing of the Proxlyn diagnostic command line tool (`proxlyn-cli test-proxy`), an issue was identified regarding credential exposure.

Passing proxy authentication passwords as command-line arguments (e.g. `--password <secret>`) poses severe security risks on Windows:
1. Process creation auditing (Event ID 4688) logs the full command line with parameters to the Windows Security Event Log.
2. Any non-elevated process running under the same user session can inspect command-line arguments of active processes via `CreateToolhelp32Snapshot` or WMI (`Win32_Process.CommandLine`).
3. Shell history files (PowerShell `ConsoleHost_history.txt`) persist plaintext passwords on disk.

Proxifier stores credentials in encrypted XML profile files (`.ppx`) with master password protection. Proxlyn requires an equivalent secure mechanism for both CLI diagnostics and future configuration files.

## Decision
1. **Environment Variable Injection:** `proxlyn-cli` will support reading proxy passwords from the `PROXLYN_PROXY_PASSWORD` environment variable.
2. **CLI Deprecation & Warning:** If `--password` is supplied on the command line, the application will emit a clear security warning to `stderr` explaining the exposure risks.
3. **Configuration Secret Handling:** Future configuration files will avoid plaintext secrets; credentials will be loaded from the Windows Credential Manager (`CredReadW` / `CredWriteW`) or environment variables.

## Consequences
### Positive
- Prevents accidental leakage of proxy credentials into Windows Event logs, process monitoring utilities, and shell history.
- Compatible with automated CI environments and container runtimes via standard environment variables.

### Negative / Trade-offs
- Users who rely on shell scripts must configure environment variables rather than passing inline flags.
