# Proxlyn Kernel Callout Driver (`ProxlynDrv.sys`)

## 1. Overview and Architecture

`ProxlynDrv.sys` is a Kernel-Mode Driver Framework (KMDF 1.x) callout driver scaffold for the Windows Filtering Platform (WFP). Its target scope is transparent application-level **TCP** connection redirection on Windows 10 (21H2+) and Windows 11 (x64). UDP, QUIC/HTTP3, and DNS-over-UDP are out of scope for the current scaffold.

### 1.1. Dual-Component System Model

Proxlyn splits network interception and routing logic into two distinct tiers:

1. **Kernel Callout Driver (`ProxlynDrv.sys`):**
   - Hooks WFP Application Layer Enforcement (ALE) connect redirection layers:
     - `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4` (IPv4)
     - `FWPM_LAYER_ALE_CONNECT_REDIRECT_V6` (IPv6)
   - Rewrites outbound socket destination addresses in `FWPS_CONNECT_REQUEST0::remoteAddressAndPort` to point to Proxlyn's local user-mode listener (`127.0.0.1:local_proxy_port` or `[::1]:local_proxy_port`).
   - Attaches original connection parameters (originating Process ID, original destination IP, original destination port, flow identifier) to `FWPS_CONNECT_REQUEST0::localRedirectContext`.
   - Passes opaque connection records to ensure transparent tracking.
   - Enforces multi-tier loop prevention to prevent infinite redirection cycles.

2. **User-Mode Proxy Service (`proxlyn-service` / `proxlyn-windows`):**
   - Binds to the configured local loopback port.
   - Accepts intercepted incoming TCP connections.
   - Queries `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT` via `WSAIoctl` on the accepted socket to recover the 40-byte `PROXLYN_REDIRECT_CONTEXT`.
   - Queries `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS` to extract the opaque WFP tracking record.
   - Evaluates user-defined routing rules (domain rules, process rules, IP CIDR rules).
   - Establishes outbound proxy tunnels (SOCKS5, HTTP CONNECT).
   - Applies the redirect record via `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` on outbound sockets, informing WFP that the outbound session belongs to the proxy daemon, thereby exempting it from recursive interception.

```
+-----------------------------------------------------------------------------+
|                            User-Mode Application                            |
|                          (Client Socket, e.g. curl)                         |
+-----------------------------------------------------------------------------+
                                      | connect(target_ip:target_port)
                                      v
+=============================================================================+
|                      Kernel Space: WFP Subsystem & Driver                   |
|                                                                             |
|  [FWPM_LAYER_ALE_CONNECT_REDIRECT_V4 / V6]                                   |
|                          |                                                  |
|                          v                                                  |
|  ProxlynDrv.sys::classifyFn:                                                |
|    1. FwpsQueryConnectionRedirectState0 == REDIRECTED_BY_SELF? -> PERMIT    |
|    2. Metadata PID == ProxyServicePid?                         -> PERMIT    |
|    3. Target is Loopback?                                      -> PERMIT    |
|    4. Allocate 40-byte PROXLYN_REDIRECT_CONTEXT ('NlxP')                        |
|    5. Rewrite remoteAddressAndPort -> 127.0.0.1:proxy_port                 |
|    6. FwpsApplyModifiedLayerData0 (Transfers context ownership to WFP)      |
|    7. actionType = FWP_ACTION_PERMIT                                        |
+=============================================================================+
                                      |
                                      v (redirected connection)
+-----------------------------------------------------------------------------+
|                         User-Mode: proxlyn-service                          |
|                                                                             |
|  1. accept() redirected connection on 127.0.0.1:proxy_port                  |
|  2. WSAIoctl(SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT) -> original target  |
|  3. WSAIoctl(SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS) -> tracking record  |
|  4. Match RuleEngine -> determine upstream proxy                            |
|  5. socket() -> WSAIoctl(SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS)          |
|  6. connect(upstream_proxy) -> tunnel client traffic                        |
+-----------------------------------------------------------------------------+
```

---

## 2. Specification Grounding & Distribution Requirements

The driver scaffold is written from public Microsoft specifications:
- Official Microsoft Windows Driver Kit (WDK) documentation for `fwpsk.h`, `fwpmk.h`, and `wdf.h`.
- Microsoft Windows Filtering Platform ALE Connect Redirection architecture documentation.
- Microsoft Winsock WFP IOCTL definitions in `mstcpip.h` (`SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT`, `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`, `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS`).

### Production Signing & HVCI Compatibility
- **Test builds:** Local development builds use test certificates and require Windows Test Signing inside an isolated VM.
- **Production distribution:** Requires an EV code-signing certificate and submission through the Microsoft Hardware Dev Center (attestation signing or WHQL).
- **HVCI / Memory Integrity:** Production builds must avoid executable pool allocations (`NonPagedPoolNx` only), pass `/analyze` and Static Driver Verifier cleanly, and be tested with HVCI enabled.

---

## 3. ABI Specification & Memory Layout

The driver and user-mode components share a binary ABI struct defined in `driver/ProxlynDrv/shared_abi.h` and mirrored in `crates/proxlyn-windows/src/redirect_context.rs`.

### 3.1. 40-Byte Layout Table

| Offset | Size (Bytes) | Field Name | Type | Description |
| :--- | :--- | :--- | :--- | :--- |
| `0` | `4` | `ProcessId` | `UINT32` | Originating client process ID from metadata |
| `4` | `2` | `DestinationPort` | `UINT16` | Original destination port (host byte order) |
| `6` | `2` | `AddressFamily` | `UINT16` | `AF_INET` (`2`) or `AF_INET6` (`23`) |
| `8` | `16` | `DestinationIp` | `UINT8[16]` | Original destination IP address (IPv4: [0..3]; IPv6: [0..15]) |
| `24` | `8` | `RedirectFlags` | `UINT64` | Redirection flags (`PROXLYN_REDIRECT_FLAG_*`) |
| `32` | `8` | `FlowId` | `UINT64` | WFP classify flow identifier or flow handle |

- **Total Size:** Exactly **40 bytes** (`sizeof(PROXLYN_REDIRECT_CONTEXT) == 40`).
- **Natural Alignment:** **8 bytes** (governed by the `UINT64` fields at offsets 24 and 32).
- **Compile-Time Static Assertion:**
  ```c
  C_ASSERT(sizeof(PROXLYN_REDIRECT_CONTEXT) == 40);
  C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, ProcessId) == 0);
  C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, DestinationPort) == 4);
  C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, AddressFamily) == 6);
  C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, DestinationIp) == 8);
  C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, RedirectFlags) == 24);
  C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, FlowId) == 32);
  ```

### 3.2. WFP Winsock IOCTL Codes

Defined in `mstcpip.h` and utilized by user-mode `crates/proxlyn-windows`:

| Constant | Value | Purpose |
| :--- | :--- | :--- |
| `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS` | `0x980000DC` | Queries opaque redirection tracking record from accepted socket |
| `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT` | `0x980000DD` | Queries 40-byte `PROXLYN_REDIRECT_CONTEXT` attached by driver |
| `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` | `0x980000DE` | Sets tracking record on outbound socket for loop prevention |

---

## 4. Memory Ownership Rules (WFP Lifetime)

A foundational architectural requirement of WFP ALE redirection is the memory ownership contract established in ADR-0002:

1. **Allocation:** The driver allocates the context from `NonPagedPoolNx` with tag `'NlxP'` via `ProxlynAllocateRedirectContext()` in `callout.c`, using `ExAllocatePool2(POOL_FLAG_NON_PAGED, ...)` when targeting Windows 10 2004+ (`NTDDI_VERSION >= NTDDI_WIN10_VB`) and falling back to `ExAllocatePoolWithTag(NonPagedPoolNx, ...)` on older targets:
   ```c
   pContext = ProxlynAllocateRedirectContext();
   ```
2. **Assignment:** The pointer is assigned to `connectRequest->localRedirectContext` with `connectRequest->localRedirectContextSize = sizeof(PROXLYN_REDIRECT_CONTEXT)`.
3. **Ownership Transfer:** When `FwpsApplyModifiedLayerData0` is called, **ownership of `pContext` transfers unconditionally to the Windows Filtering Platform subsystem**.
4. **Driver Invariant (No Double-Free):** The driver **MUST NOT** free `pContext` after `FwpsApplyModifiedLayerData0` succeeds. WFP retains the buffer in memory, serves user-mode queries via `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT`, and automatically frees the buffer when the TCP flow is terminated. Freeing this buffer in the driver triggers a fatal kernel bugcheck (`BAD_POOL_CALLER` or `CRITICAL_STRUCTURE_CORRUPTION`).
5. **Error Paths:** The driver frees `pContext` with `ExFreePoolWithTag` **only** if an error occurs *before* `FwpsApplyModifiedLayerData0` is invoked.

---

## 5. Source Module Layout

| File | Responsibility |
| :--- | :--- |
| `driver/ProxlynDrv/driver.h` | Callout GUIDs (`extern` declarations), `DEVICE_CONTEXT` (including `PROXLYN_WATCHDOG_STATE Watchdog`), and KMDF lifecycle/file-handle prototypes |
| `driver/ProxlynDrv/driver.c` | `DriverEntry`, `ProxlynEvtDeviceAdd`, `ProxlynEvtDriverUnload`, `ProxlynEvtIoDeviceControl` (heartbeat refresh on valid control IOCTLs), `ProxlynEvtDeviceFileCreate`, and `ProxlynEvtFileClose` |
| `driver/ProxlynDrv/callout.h` | Declarations for `ProxlynSetGlobalDeviceContext`, `ProxlynRegisterCallouts`, `ProxlynUnregisterCallouts`, `PROXLYN_TRACKED_FLOW_CONTEXT`, IPv4/IPv6 `ALE_CONNECT_REDIRECT` callbacks, and companion `ALE_FLOW_ESTABLISHED` tracking callbacks |
| `driver/ProxlynDrv/callout.c` | Single GUID storage definitions (`<initguid.h>`), WFP callout registration/teardown (all 4 callouts), `ALE_CONNECT_REDIRECT_V4/V6` classify handlers, fail-open `ProxlynWatchdogShouldBypass` guard, multi-tier loop prevention (`inMetaValues->redirectRecords`, PID, loopback), spinlock config snapshotting, `ExAllocatePool2`/`ExAllocatePoolWithTag` allocation, and zero-allocation `ALE_FLOW_ESTABLISHED_V4/V6` flow-closure tracking (`ProxlynWatchdogTryEnterRedirect`/`OnRedirectComplete` and `ActiveRedirects`) |
| `driver/ProxlynDrv/watchdog.h` | Lock-free `PROXLYN_WATCHDOG_STATE` layout, 8-byte alignment `C_ASSERT` checks, thresholds, and `_IRQL_requires_max_(DISPATCH_LEVEL)` / optional-pointer SAL prototypes |
| `driver/ProxlynDrv/watchdog.c` | Non-paged fail-safe watchdog implementation: unmasked 64-bit monotonic millisecond clock, `StateEpoch`-guarded heartbeat recovery, underflow-safe close/complete CAS loops, and `>= MaxPendingRedirects` CAS reservation |
| `driver/ProxlynDrv/shared_abi.h` | Shared 40-byte `PROXLYN_REDIRECT_CONTEXT` binary ABI and control IOCTLs |
| `driver/ProxlynDrv/ProxlynDrv.vcxproj` | MSBuild/WDK project compiling `callout.c`, `driver.c`, and `watchdog.c` at `/W4 /WX` |
| `driver/ProxlynDrv/packages.config` | Pinned Microsoft WDK and Windows SDK NuGet packages for reproducible CI builds |
| `driver/ProxlynDrv/Directory.Build.props` | Conditional MSBuild imports for restored WDK/SDK NuGet `.props` files (`x64`) |

---

## 6. Build Requirements

Building `ProxlynDrv.sys` requires the official Windows Driver Kit development environment:

- **Operating System:** Windows 10 (version 21H2 or later) or Windows 11 x64.
- **IDE:** Visual Studio 2022 (v17.x) with the "Desktop development with C++" workload.
- **WDK:** Windows Driver Kit (WDK) for Windows 10/11 (version 10.0.22621.0 or newer).
- **Target Platform:** `x64` (Universal / KMDF 1.x).

### Building via MSBuild Command Line

In a Developer Command Prompt for VS 2022 configured with WDK build tools:

```cmd
cd driver\ProxlynDrv
msbuild ProxlynDrv.vcxproj /p:Configuration=Release /p:Platform=x64
```

Build outputs are generated in `driver\ProxlynDrv\bin\x64\Release\`:
- `ProxlynDrv.sys` (Kernel driver binary)
- `ProxlynDrv.inf` (Callout driver installation script)
- `ProxlynDrv.cat` (Security catalog, generated during packaging)

---

## 7. Testing Procedures in Isolated VMs

Kernel drivers execute with full kernel-mode privileges (Ring 0). Therefore, **testing must always be conducted inside isolated Virtual Machines (Hyper-V, VMware, or VirtualBox)** and never on development or production host systems.

### 7.1. VM Provisioning & Test-Signing Setup

1. Configure an isolated Windows 10 or Windows 11 x64 VM.
2. Open an elevated Administrator Command Prompt inside the VM.
3. Enable test-signing mode to allow loading test-certificate signed drivers:
   ```cmd
   bcdedit /set testsigning on
   ```
4. Restart the virtual machine:
   ```cmd
   shutdown /r /t 0
   ```
5. Verify the "Test Mode" watermark appears on the bottom right corner of the VM desktop.

### 7.2. Driver Installation and Startup Test

1. Copy build outputs (`ProxlynDrv.sys`, `ProxlynDrv.inf`, `ProxlynDrv.cat`) into `C:\ProxlynDriverTest\` inside the VM.
2. Install the driver using `pnputil`:
   ```cmd
   pnputil /add-driver ProxlynDrv.inf /install
   ```
3. Verify service registration and dependency on the Base Filtering Engine (`BFE`):
   ```cmd
   sc qc ProxlynDrv
   ```
4. Start the driver service:
   ```cmd
   sc start ProxlynDrv
   ```
5. Confirm service status indicates `RUNNING`:
   ```cmd
   sc query ProxlynDrv
   ```
6. Stop and unload the driver:
   ```cmd
   sc stop ProxlynDrv
   ```

### 7.3. Kernel Debugging (KDNET / WinDbg)

For live tracing, attach WinDbg over KDNET or Virtual COM port:
- DbgPrint output: Filter `DPFLTR_IHVNETWORK_ID` (Level 3 or 4) to monitor `[ProxlynDrv]` log messages.
- Breakpoints:
  - `ProxlynDrv!DriverEntry`
  - `ProxlynDrv!ProxlynAleConnectRedirectClassifyV4`
  - `ProxlynDrv!ProxlynEvtDriverUnload`

---

## 8. Non-Install Safety Invariants for Development Hosts

To protect the stability, integrity, and network configuration of the developer's workstation and standard CI environments:

1. **NO HOST INSTALLATION:** Never execute `sc.exe create`, `pnputil.exe -i -a`, or `net start ProxlynDrv` on the host machine.
2. **NO TEST-SIGNING ON DEV HOST:** Never run `bcdedit /set testsigning on` or alter host driver signature enforcement.
3. **NO ADAPTER MODIFICATION:** The driver does not install virtual network adapters (NDIS miniports, TAP/TUN devices, or Wintun adapters) and makes zero modifications to physical network adapter bindings.
4. **CI BUILD-ONLY SAFETY:** `.github/workflows/driver-wdk.yml` compiles `ProxlynDrv.sys` (`Debug|x64` and `Release|x64`) with `/W4 /WX` and PREfast `/analyze` via official WDK NuGet packages on GitHub-hosted runners. Driver installation and test-signing remain strictly prohibited in CI.
