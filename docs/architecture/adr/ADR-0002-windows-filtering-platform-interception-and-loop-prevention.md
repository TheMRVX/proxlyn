# ADR-0002: Dual-Component WFP Interception, Original Destination Recovery, and Loop Prevention

## Status
Accepted

## Date
2026-10-28 (Updated: 2026-11-01)

## Context
Proxlyn requires an application-level network interception mechanism on Windows to transparently route outbound application socket connections according to configured proxy rules.

Authoritative Microsoft Windows Driver Kit (WDK) documentation (`fwpsk.h`, `fwpstypes.h`) and Winsock specifications establish the technical rules for connection redirection:
1. **Kernel Callout Requirement and Filter Action Types:** Transparent connection redirection at `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4` and `FWPM_LAYER_ALE_CONNECT_REDIRECT_V6` strictly requires a **Kernel-Mode Callout Driver**. A user-mode BFE filter must specify an action type of `FWP_ACTION_CALLOUT_TERMINATING` referencing the callout GUID. The redirection itself occurs inside the kernel callout's `classifyFn`. An inspection callout (`FWP_ACTION_CALLOUT_INSPECTION`) cannot perform terminating redirection or permit modified layer data with `FWP_ACTION_PERMIT`.
2. **Correct WFP Redirection Identifiers:**
   - In `FWPS_CONNECT_REQUEST0`, connection destination modification is performed via the documented member **`remoteAddressAndPort`** (of type `SOCKADDR_STORAGE`), which holds the target IP address and port. Members named `localRedirectAddress` and `localRedirectPort` do not exist.
   - For local redirection, the callout must set **`localRedirectTargetPID`** to the process ID of the local proxy listener service, and provide a valid redirection handle in **`localRedirectHandle`** obtained from `FwpsRedirectHandleCreate0`.
   - Modifying `remoteAddressAndPort` requires acquiring a writable layer data pointer via `FwpsAcquireWritableLayerDataPointer0`, applying changes via `FwpsApplyModifiedLayerData0`, and setting `classifyOut->actionType = FWP_ACTION_PERMIT`. There is no constant named `FWP_ACTION_REDIRECT`. Per Microsoft WDK documentation, `FwpsApplyModifiedLayerData0` returns `void` (it does not return an `NTSTATUS` status code); error handling is governed by whether `FwpsAcquireWritableLayerDataPointer0` succeeded prior to modifying layer data.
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
   - KMDF provides structured device/queue lifecycle management (`WDFDEVICE`, `WDFQUEUE`), built-in synchronization, and standardized PnP/Power state handling. While KMDF drivers remain C/C++ in kernel space and do not guarantee language-level memory safety, KMDF substantially mitigates handle leaks, race conditions, and boilerplate lifecycle bugs compared to bare WDM.
   - **Decision:** Proxlyn selects **KMDF** as the baseline driver model for `ProxlynDrv.sys`.

   **Why a dedicated WFP callout driver instead of WinDivert or virtual TUN/Wintun adapters:**
   - **Vs. WinDivert:** WinDivert intercepts raw L3/L4 packets rather than socket-level `ALE_CONNECT_REDIRECT` flows, requiring user-space TCP stream reconstruction (or NAT translation) and still bundling a third-party kernel driver (`WinDivert64.sys`) that is frequently flagged by enterprise EDR/antivirus software. WFP `ALE_CONNECT_REDIRECT` redirects TCP connects natively inside the Windows TCP/IP stack with originating PID attribution and zero user-space TCP stack reimplementation.
   - **Vs. Virtual TUN / Wintun:** TUN adapters capture system-wide IP routes rather than per-application sockets, requiring route-table manipulation and a full user-space TCP/IP stack (`smoltcp`/gVisor netstack). WFP redirection leaves routing tables and physical adapters untouched.

   **Signing, HVCI, and Distribution Requirements:**
   - Local test builds require Windows Test Signing inside an isolated VM.
   - Production distribution requires an EV code-signing certificate and submission through the Microsoft Hardware Dev Center (attestation signing or WHQL), along with Hypervisor-Protected Code Integrity (HVCI / Memory Integrity) compliance (`NonPagedPoolNx`, zero RWX sections, Static Driver Verifier / `/analyze` clean).

3. **Driver Lifecycle, Context Ownership, and Fail-Safe Behavior:**
   - **Handle Lifetime:** `localRedirectHandle` is allocated once during driver initialization via `FwpsRedirectHandleCreate0` and destroyed during driver unload via `FwpsRedirectHandleDestroy0`.
   - **Context Ownership:** Memory for `localRedirectContext` is allocated from the non-paged pool (`ExAllocatePoolWithTag`). On supported Windows versions (Windows 8 and later), once `localRedirectContext` is successfully passed to `FwpsApplyModifiedLayerData0`, **ownership of the buffer transfers to WFP**. WFP frees this memory automatically when the redirected flow is deleted. The callout driver must not free the context buffer after applying layer data, as doing so would trigger a double-free bugcheck.
   - **Emergency Watchdog Architecture Requirement:** If the user-mode service terminates abnormally or becomes unresponsive, pending redirection requests will stall. As an architectural requirement for Milestone 5, the driver design must incorporate a watchdog counter and queue threshold: if unserviced requests exceed the threshold, the driver will enter a fail-safe bypass mode rather than deadlocking the host networking stack.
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
- Accurate context ownership specification prevents fatal double-free kernel panics during driver implementation.
- Allows user-mode Rule Engine engineering to proceed without kernel driver dependencies.

### Negative / Trade-offs
- Milestone 5 driver development requires the Windows Driver Kit (WDK), isolated VM test-signing (`bcdedit /set testsigning on`), and for production distribution, Microsoft Hardware Dev Center signing (attestation or WHQL) with an EV certificate and HVCI validation.
- KMDF adds a dependency on `WDFLDR.SYS` (standard on modern Windows).

### Architectural Boundaries and Remaining Limitations
1. **Application Identity:** Application identification currently operates via Windows textual path normalization (case-folding and separator conversion) and process ID attribution. Full binary hash verification, NTFS symlink/alias resolution, and PID recycling mitigation are deferred to Windows integration in Milestone 5.
2. **Pure Failure Decision vs. Live Availability:** `decide_proxy_failure` is a pure deterministic decision function. Live upstream socket health monitoring, active probing, and connection pooling are deferred to Milestone 3 / 4.
3. **Driver Watchdog Status:** The emergency watchdog counter and fail-safe bypass mechanism are architectural design requirements for Milestone 5, not yet implemented in user space.
4. **Pure Rule Engine Scope:** The pure Rust rule engine guarantees configuration and matching invariants; system-wide 'zero leak' guarantees require the kernel WFP driver and OS network adapter bindings.
