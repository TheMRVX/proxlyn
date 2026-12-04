# ADR-0003: Command-Line and Configuration Credential Protection

## Status
Accepted

## Date
2026-10-28 (Updated 2026-12-04: removed `--password` flag and clarified threat boundaries)

## Context
During security auditing of the Proxlyn diagnostic command line tool (`proxlyn-cli test-proxy`), an issue was identified regarding credential exposure.

Passing proxy authentication passwords as command-line arguments (e.g. `--password <secret>`) poses severe security risks on Windows:
1. Process creation auditing (Event ID 4688) logs the full command line with parameters to the Windows Security Event Log.
2. Any non-elevated process running under the same user session can inspect command-line arguments of active processes via `CreateToolhelp32Snapshot` or WMI (`Win32_Process.CommandLine`).
3. Shell history files (PowerShell `ConsoleHost_history.txt`) persist plaintext passwords on disk.

In addition, passing secrets via `PROXLYN_PROXY_PASSWORD` avoids command-line and shell-history leakage, but environment variables are readable by same-user processes and can be inherited by child processes or captured in process diagnostics.

Proxlyn requires a Windows-native credential lifecycle covering CLI input, in-memory secret lifetimes, and persistent daemon configurations without storing plaintext or statically keyed passwords on disk.

## Decision

### 1. Tiered CLI Credential Input Precedence
Command-line `--password` arguments are **not supported** (removed prior to `1.0.0`). When `--username` is specified in `proxlyn-cli test-proxy`, passwords are resolved in the following precedence order:
1. **`--password-stdin` (Recommended for Automation):** Reads a single line from standard input, trims trailing `\r`/`\n`, and wraps the secret in `Zeroizing<String>` without exposing credentials in process command lines or inherited environment blocks. Scripts should feed stdin from a secure prompt (`Read-Host -AsSecureString`) or secret manager rather than shell literals.
2. **`PROXLYN_PROXY_PASSWORD` Environment Variable (CI / Containers):** Supported when stdin piping is impractical; documentation notes that environment variables can be read by same-user processes and inherited by child processes.
3. **Interactive No-Echo Prompt (Recommended for Human Operators):** When running on an interactive TTY without `--password-stdin` or `PROXLYN_PROXY_PASSWORD`, `proxlyn-cli` prompts on the console with terminal echo disabled (`ENABLE_ECHO_INPUT` disabled on Windows via `rpassword`).
4. **Fail Closed in Non-Interactive Mode:** If `--username` is supplied on a non-interactive stream with no password source, `proxlyn-cli` fails deterministically rather than silently downgrading to anonymous authentication.

Supplying `--password-stdin` without `--username` is rejected as an invalid invocation.

### 2. In-Memory Secret Lifecycle (`ProxySecret`)
- **Best-Effort Zeroization on Drop:** `proxlyn-core` wraps upstream proxy passwords in `ProxySecret`, backed by `zeroize::Zeroizing<String>`. Dropping a `ProxySecret` overwrites heap memory with volatile writes while keeping `proxlyn-core` `#![deny(unsafe_code)]`. This is best-effort: it does not lock pages against paging/swap (`VirtualLock`), stack copies, or crash dumps.
- **Log & Format Redaction:** `ProxySecret` implements `fmt::Debug` as `ProxySecret([REDACTED])` and intentionally omits `fmt::Display`, preventing accidental leakage via `tracing` events or formatted error strings.
- **Wire Buffer Zeroization:** Protocol authentication buffers (RFC 1929 subnegotiation frames in `Socks5Client` and Basic auth headers in `HttpConnectClient`) are allocated inside `Zeroizing` containers so serialized credentials are scrubbed after transmission.

### 3. Persistent Credential Storage Architecture (Milestone 6)
Future persistent configuration files (TOML/JSON) will **never** store plaintext passwords or statically keyed encrypted secrets. Instead, configuration schemas store only a non-secret `credential_ref` (or proxy identifier), while the actual secret is resolved by the Windows integration layer (`proxlyn-service` / `proxlyn-windows`, tracked in [Issue #33](https://github.com/TheMRVX/proxlyn/issues/33)):
1. **Interactive User Profiles — Windows Credential Manager (`wincred.h`):**
   - Use `CredWriteW`, `CredReadW`, and `CredDeleteW` with `CRED_TYPE_GENERIC`.
   - Canonical target name format: `Proxlyn/proxy/<proxy-id>` (UTF-16 wide string).
   - Default persistence: `CRED_PERSIST_LOCAL_MACHINE` (scoped to the local machine; enterprise roaming requires explicit opt-in).
2. **Headless Windows Service (`proxlyn-service`) — Account Isolation & DPAPI:**
   - Windows Credential Manager vaults are bound to the logon user/security context; credentials written in an interactive administrator session are **not** readable by `LocalSystem` or a virtual service account (`NT SERVICE\ProxlynService`).
   - Therefore, daemon-scoped credentials MUST either be provisioned directly within the service security context via authenticated IPC, or encrypted at rest with Windows DPAPI (`CryptProtectData` / `CryptUnprotectData` using `CRYPTPROTECT_LOCAL_MACHINE` and optional entropy) stored in a file protected by strict Windows ACLs granting read access exclusively to `SYSTEM`, `NT SERVICE\ProxlynService`, and `Administrators`.
3. **OS-Agnostic Core Boundary:**
   - `proxlyn-core` remains platform-independent and `#![deny(unsafe_code)]`, accepting resolved `ProxySecret` values without direct Win32 FFI calls.

## Consequences
### Positive
- Prevents accidental leakage of proxy credentials into Windows Event logs, process monitoring utilities, shell histories, child-process environments, and debug logs.
- Minimizes plaintext password lifetime in heap memory across both protocol negotiation and CLI input.
- Establishes a clear Windows-native security boundary between interactive user sessions and the future Milestone 6 system service.

### Negative / Trade-offs
- Headless automation using `--username` must pass `--password-stdin` or `PROXLYN_PROXY_PASSWORD`; omitting both fails fast rather than silently falling back to anonymous access.
- Supporting `proxlyn-service` credential provisioning requires explicit ACL and service-context handling in Milestone 6.
