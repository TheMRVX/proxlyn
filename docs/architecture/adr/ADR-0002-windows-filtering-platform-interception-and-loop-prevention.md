# ADR-0002: Dual-Component WFP Interception, Original Destination Recovery, and Loop Prevention

## Status
Accepted

## Date
2026-10-28 (Updated: 2026-10-31)

## Context
Proxlyn requires an application-level network interception mechanism on Windows to transparently route outbound application socket connections according to configured proxy rules.

Investigation of Proxifier confirmed that it utilizes a WHQL-certified Windows Filtering Platform (WFP) kernel callout driver (`ProxifierDrv.sys`) registered under the `BFE` service, hooking `ALE_CONNECT_REDIRECT` layers via `fwpkclnt.sys`.

An earlier hypothesis suggested that modern Windows might permit transparent connection redirection entirely from user-mode without a kernel driver. However, authoritative Microsoft WFP architecture documentation establishes that:
1. While user-mode applications can create filters via the Base Filtering Engine (`FwpmFilterAdd0`), connection redirection (`FWP_ACTION_REDIRECT`) at `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4` and `FWPM_LAYER_ALE_CONNECT_REDIRECT_V6` **strictly requires a kernel-mode callout driver**.
2. Rewriting the target address requires invoking `FwpsAcquireWritableLayerDataPointer0` in the driver's `classifyFn` to modify `FWPS_CONNECT_REQUEST0` (`localRedirectAddress` and `localRedirectPort`), followed by `FwpsApplyModifiedLayerData0`. These APIs exist solely in kernel space (`fwpkclnt.sys`).
3. When an accepted socket is handed to the local proxy server, `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS` returns an *opaque tracking blob* used for loop prevention, **not** the decoded destination address. The original destination must be passed by the callout driver via `localRedirectContext` in `FWPS_CONNECT_REQUEST0` and retrieved by user mode via `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT`.

## Decision

1. **Dual-Component Architecture:** Proxlyn will adopt a two-tier architecture:
   - **Kernel Callout Driver (`ProxlynDrv.sys`):** A lightweight KMDF driver registering callouts at `ALE_CONNECT_REDIRECT_V4` and `_V6`. It intercepts connection attempts, rewrites the destination to the local Proxlyn loopback port, attaches original target metadata in `localRedirectContext`, and permits the modified connection.
   - **User-Mode Proxy Service (`proxlyn-service`):** A native Rust service that listens on loopback, handles accepted connections, evaluates rules, and forwards traffic.

2. **Original Destination Recovery via `localRedirectContext`:**
   - The kernel driver populates a structured `PROXLYN_REDIRECT_CONTEXT` (containing process ID, destination IP, and destination port) into `FWPS_CONNECT_REQUEST0::localRedirectContext`.
   - The user-mode service invokes `WSAIoctl` with `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT` on the accepted socket to retrieve this structure.

3. **Multi-Tier Loop Prevention:**
   - **Redirect Record Attachment:** The user-mode service queries `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS` on the accepted socket and applies the opaque blob to its outbound socket using `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS`. In kernel space, `FwpsQueryConnectionRedirectState0` recognizes the flow as `FWPS_CONNECTION_REDIRECTED_BY_SELF` and prevents secondary redirection.
   - **Process ID Exemption:** The driver inspects `FWPS_METADATA_FIELD_PROCESS_ID` and bypasses redirection for Proxlyn itself and designated upstream proxy daemons.

4. **Phased Roadmap Strategy:**
   - Milestones 1–3 focus entirely on pure user-space protocol implementations (SOCKS5, Rule Matching Engine, HTTP CONNECT) with mock socket harnesses, deferring driver development to Milestone 5.
   - Milestone 5 will deliver `ProxlynDrv.sys` using the Windows Driver Kit (WDK) with test-signing support for development.

## Consequences

### Positive
- Fully aligned with authoritative Microsoft WFP architecture and Winsock specifications.
- Eliminates inaccurate architectural assumptions regarding user-mode redirection.
- Establishes a clear, robust mechanism for original destination recovery and loop prevention.
- Allows user-mode protocol and rule engine engineering to proceed immediately without driver development friction.

### Negative / Trade-offs
- Milestone 5 requires Windows Driver Kit (WDK) tooling and administrative privileges to install.
- Production driver distribution requires Microsoft WHQL attestation or EV code signing. Local development requires Windows test-signing mode (`bcdedit /set testsigning on`).
