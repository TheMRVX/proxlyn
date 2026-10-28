# Proxifier Native Windows Analysis and Binary Evidence

## 1. Scope and Target Artifacts

A clean-room inspection was performed on the official Windows installation of Proxifier (v4.14.0.1 / v4.12.0.1) located in `C:\Program Files (x86)\Proxifier`.

| File | Size (Bytes) | SHA-256 | Architecture | File / Product Version | Authenticode Signer | Status |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `Proxifier.exe` | 6,687,992 | `8c06f7cbd971405ff269b42aeafa09a79881818e723397fb531728b36e033f79` | x86_64 (PE32+) | `4.14.0.1` | `VENTOBYTE SL` (EV) | Valid |
| `ServiceManager.exe` | 743,528 | `71262762ce771d8f4b39880f886961327b80bf340d6f867444872e3c0534d250` | x86 (PE32) | `1.2.0.2` / `4.12.0.1` | `VENTOBYTE SL` | Valid |
| `ProxyChecker.exe` | 814,184 | `bbc86a816f4f01a49cb4fd2b7139ca6696e068c08a83b361f8c6bafb6eee78ad` | x86 (PE32) | `1.57.0.2` / `4.12.0.1` | `VENTOBYTE SL` | Valid |
| `Driver\ProxifierDrv.sys` | 58,440 | `02f14c3496acd37d6087496d2da49394ada4a6ab60f2f6bf92b7b8a3a08bb20b` | x86_64 (PE32+) | `1.0.120.2` / `4.12.0.1` | `Microsoft Windows Hardware Compatibility Publisher` (WHQL) | Valid |
| `Driver\ProxifierDrv.inf` | 2,823 | `1e68164546422f3a98411e90c47d77a248f6f4dd6d32b943dc90ff69021b4acb` | Text / INF | Date: `08/28/2023` | `Microsoft Windows Hardware Compatibility Publisher` | Valid |

## 2. Kernel Driver Architecture (`ProxifierDrv.sys`)

### 2.1. INF Installation Registration
Analysis of `Driver\ProxifierDrv.inf` establishes the driver's subsystem category and OS dependencies:
- **Class:** `WFPCALLOUTS`
- **Class GUID:** `{57465043-616C-6C6F-7574-5F636C617373}`
- **Service Name:** `ProxifierDrv`
- **Display Description:** `ProxifierDrv Callout Driver`
- **Service Type:** `SERVICE_KERNEL_DRIVER` (`0x00000001`)
- **Service Dependencies:** `BFE` (Windows Base Filtering Engine)

### 2.2. Imported WFP Kernel APIs (`fwpkclnt.sys`)
Inspection of the PE import table of `ProxifierDrv.sys` confirms that connection interception is executed entirely via the **Windows Filtering Platform (WFP)** callout framework:
- **Connection Redirection:**
  - `FwpsRedirectHandleCreate0` / `FwpsRedirectHandleDestroy0`: Allocates and destroys connection redirection handles used to alter target IP and port addresses.
  - `FwpsQueryConnectionRedirectState0`: Queries whether a flow has already been redirected by another filter or the driver itself, providing loop prevention in kernel space.
- **Asynchronous Classification:**
  - `FwpsAcquireClassifyHandle0` / `FwpsReleaseClassifyHandle0`
  - `FwpsPendClassify0` / `FwpsCompleteClassify0`: Allows the driver to pause classification while delegating routing decisions to user space without stalling the kernel network pipeline.
- **Flow and Context Management:**
  - `FwpsFlowAssociateContext0` / `FwpsFlowRemoveContext0`: Maps kernel context structures to active transport flows (`FWPS_METADATA_FIELD_FLOW_HANDLE`).
- **Packet Injection and State Tracking:**
  - `FwpsInjectionHandleCreate0` / `FwpsInjectionHandleDestroy0`
  - `FwpsInjectTransportSendAsync0` / `FwpsInjectTransportReceiveAsync0`
  - `FwpsQueryPacketInjectionState0`: Checks whether a packet was previously injected by self (`FWPS_PACKET_PREVIOUSLY_INJECTED_BY_SELF`) or by another driver (`FWPS_PACKET_INJECTED_BY_OTHER`).

### 2.3. WFP Layers and Filtering Callouts
String observations from `ProxifierDrv.sys` identify the exact WFP layers utilized:
- `FWPS_LAYER_ALE_CONNECT_REDIRECT_V4` and `FWPS_LAYER_ALE_CONNECT_REDIRECT_V6`: Intercepts initial TCP and UDP socket connection requests prior to packet transmission.
- `FWPS_LAYER_DATAGRAM_DATA_V4` and `FWPS_LAYER_DATAGRAM_DATA_V6`: Intercepts raw datagrams for UDP tunneling and DNS capture.
- `FWPS_METADATA_FIELD_PROCESS_ID`: Extracted at the ALE layer to attribute the connection to the originating client process.

## 3. User-Mode Application Architecture (`Proxifier.exe`)

### 3.1. Kernel Driver Communication
- **Device Symlink:** `\\.\ProxifierDrv`
- **Mechanism:** `KERNEL32.dll!DeviceIoControl`
- The user-mode engine opens a handle to `\\.\ProxifierDrv` to configure routing tables, retrieve redirected flow events, and monitor active connections (`Driver statistics: activeFlowCount=`).

### 3.2. Inter-Process Communication (IPC)
- **Named Pipe:** `\\.\pipe\proxifier`
- **APIs:** `CreateNamedPipeW`, `ConnectNamedPipe`
- Used for synchronizing settings, event telemetry, and control signals between the graphical user interface, the command line interface, and the background service worker.

### 3.3. Windows Service Integration
- `ServiceManager.exe` uses `ADVAPI32.dll` (`CreateServiceW`, `OpenServiceW`, `StartServiceW`) to register `Proxifier.exe` as a persistent background service.
- `Proxifier.exe` imports `StartServiceCtrlDispatcherW`, allowing the same binary to operate either as an interactive desktop GUI application or as a headless Windows Service (`ServiceProfile.ppx`).

### 3.4. Winsock and Networking Stack
`Proxifier.exe` routes intercepted traffic through standard Winsock APIs:
- `WS2_32.dll!WSASocketW`, `WSAIoctl`, `WSAAccept`, `connect`, `send`, `recv`, `select`.
- Local redirection targets loopback listeners (`127.0.0.1` / `::1`), which then negotiate upstream SOCKS5 or HTTP CONNECT tunnels.
