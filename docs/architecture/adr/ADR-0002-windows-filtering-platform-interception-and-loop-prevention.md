# ADR-0002: Dual-Component WFP Interception, Original Destination Recovery, and Loop Prevention

## Status
Accepted

## Date
2026-10-28 (Updated: 2026-10-31)

## Context
Proxlyn requires an application-level network interception mechanism on Windows to transparently route outbound application socket connections according to configured proxy rules.

Investigation of Proxifier confirmed that it utilizes a WHQL-certified Windows Filtering Platform (WFP) kernel callout driver (`ProxifierDrv.sys`) registered under the `BFE` service, hooking `ALE_CONNECT_REDIRECT` layers via `fwpkclnt.sys`.

Authoritative Microsoft Windows Driver Kit (WDK) documentation (`fwpsk.h`, `fwpstypes.h`) and Winsock specifications establish the technical rules for connection redirection:
1. **Kernel Callout Requirement:** Transparent connection redirection at `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4` and `FWPM_LAYER_ALE_CONNECT_REDIRECT_V6` strictly requires a **Kernel-Mode Callout Driver**. A user-mode BFE filter can specify an action type of `FWP_ACTION_CALLOUT_TERMINATING` or `FWP_ACTION_CALLOUT_INSPECTION` referencing the callout GUID, but the redirection itself occurs inside the kernel callout's `classifyFn`.
2. **Correct WFP Redirection Identifiers:**
   - In `FWPS_CONNECT_REQUEST0`, connection destination modification is performed via the documented member **`remoteAddressAndPort`** (of type `SOCKADDR_STORAGE`), which holds the target IP address and port. Members named `localRedirectAddress` and `localRedirectPort` do not exist.
   - For local redirection, the callout must set **`localRedirectTargetPID`** to the process ID of the local proxy listener service, and provide a valid redirection handle in **`localRedirectHandle`** obtained from `FwpsRedirectHandleCreate0`.
   - Modifying `remoteAddressAndPort` requires acquiring a writable layer data pointer via `FwpsAcquireWritableLayerDataPointer0`, applying changes via `FwpsApplyModifiedLayerData0`, and setting `classifyOut->actionType = FWP_ACTION_PERMIT`. There is no constant named `FWP_ACTION_REDIRECT`.
3. **Destination Recovery vs. Loop Prevention:**
   - On the accepted socket, **`SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`** returns an *opaque tracking BLOB* created by WFP. This record is passed to **`SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS`** on outbound proxy sockets to inform WFP (`FwpsQueryConnectionRedirectState0`) that the outbound connection belongs to the proxied session (`FWPS_CONNECTION_REDIRECTED_BY_SELF`), preventing recursive redirection loops.
   - Original destination parameters (target IP, port, and client PID) must be attached by the kernel callout to **`FWPS_CONNECT_REQUEST0::localRedirectContext`** (with length `localRedirectContextSize`) and retrieved by the user-mode service via **`SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT`**.

## Decision

1. **Dual-Component Architecture:** Proxlyn will adopt a two-tier architecture:
   - **Kernel Callout Driver (`ProxlynDrv.sys`):** Hooks `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4` and `_V6`. Modifies `remoteAddressAndPort` in `FWPS_CONNECT_REQUEST0` to point to Proxlyn's local loopback port (`127.0.0.1:local_proxy_port` or `[::1]:local_proxy_port`), sets `localRedirectTargetPID` to the Proxlyn service PID, sets `localRedirectHandle`, attaches original target parameters in `localRedirectContext`, and permits the connection.
   - **User-Mode Proxy Service (`proxlyn-service`):** A native Rust service that listens on loopback, handles accepted connections, recovers original target metadata, evaluates rules, and forwards traffic.

2. **Framework Selection (KMDF vs. WDM):**
   - Microsoft supports WFP callout drivers written using either the Windows Driver Framework (KMDF) or Windows Driver Model (WDM).
   - WDM offers minimal binary footprint and direct IRP handling, but requires manual object lifecycle tracking and custom synchronization.
   - KMDF provides structured device/queue lifecycle management (`WDFDEVICE`, `WDFQUEUE`), built-in synchronization, and standardized PnP/Power state handling.
   - **Decision:** Proxlyn selects **KMDF** as the baseline driver model for `ProxlynDrv.sys` to ensure memory safety, predictable cleanup, and robust concurrency under high network load.

3. **Driver Lifecycle, Handle Ownership, and Fail-Safe Behavior:**
   - **Handle Lifetime:** `localRedirectHandle` is allocated once during driver initialization via `FwpsRedirectHandleCreate0` and destroyed during driver unload via `FwpsRedirectHandleDestroy0`.
   - **Context Ownership:** Memory for `localRedirectContext` is allocated from the non-paged pool (`ExAllocatePoolWithTag`). Ownership is maintained across the flow lifecycle until the socket is terminated or flow context is released.
   - **Emergency Watchdog / Fail-Safe:** If the user-mode service terminates abnormally or becomes unresponsive, pending redirection requests will stall. The driver implements a watchdog counter and queue threshold: if unserviced requests exceed the limit, the driver enters a fail-safe bypass mode rather than deadlocking the host networking stack.
   - **Startup Sequencing:** Windows Base Filtering Engine (`BFE`) starts first -> `ProxlynDrv.sys` starts (`Dependencies = BFE`) -> `proxlyn-service` starts and verifies driver connectivity via `\\.\ProxlynDrv`.

4. **Multi-Tier Loop Prevention:**
   - **Redirect Record Attachment:** The user-mode service queries `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS` on accepted sockets and applies the opaque blob to outbound sockets via `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS`. In kernel space, `FwpsQueryConnectionRedirectState0` recognizes the flow as `FWPS_CONNECTION_REDIRECTED_BY_SELF` and bypasses redirection.
   - **Process ID Exemption:** The callout driver inspects `FWPS_METADATA_FIELD_PROCESS_ID` and bypasses redirection for Proxlyn's own service PID (`localRedirectTargetPID`) and designated local proxy daemons.

5. **Phased Roadmap and CI Discipline:**
   - Milestones 1–3 focus entirely on user-space protocol implementations (SOCKS5, Rule Engine, HTTP CONNECT) with mock socket harnesses, independent of the driver.
   - Milestone 5 will deliver `ProxlynDrv.sys` using the Windows Driver Kit (WDK) with test-signing support.
   - **CI Safety:** Unsigned drivers and test-signing modes are strictly forbidden in normal GitHub Actions CI workflows.

## Consequences

### Positive
- Fully compliant with authoritative Microsoft WDK headers (`fwpsk.h`, `fwpstypes.h`) and Winsock specifications.
- Eliminates inaccurate member names and nonexistent constants.
- Clear separation of concerns between opaque redirect records (loop prevention) and redirect context (destination recovery).
- Robust fail-safe watchdog design prevents system deadlocks if user space crashes.
- Allows user-mode Rule Engine engineering to proceed without kernel driver dependencies.

### Negative / Trade-offs
- Milestone 5 driver development requires the Windows Driver Kit (WDK) and test-signing mode (`bcdedit /set testsigning on`) on local development machines.
- KMDF adds a dependency on `WDFLDR.SYS` (standard on modern Windows).
