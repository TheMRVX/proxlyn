# Proxifier Native Windows Analysis and Binary Evidence

## 1. Scope and Target Artifacts

A clean-room static inspection was performed on the official Windows installation binaries of Proxifier (v4.14.0.1 / v4.12.0.1) located in `C:\Program Files (x86)\Proxifier`.

| File | Size (Bytes) | SHA-256 | Architecture | File / Product Version | Authenticode Signer | Signature Status | Evidence Type |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `Proxifier.exe` | 6,687,992 | `8c06f7cbd971405ff269b42aeafa09a79881818e723397fb531728b36e033f79` | x86_64 (PE32+) | `4.14.0.1` | `VENTOBYTE SL` (EV) | Valid | `STATIC_BINARY_OBSERVATION` |
| `ServiceManager.exe` | 743,528 | `71262762ce771d8f4b39880f886961327b80bf340d6f867444872e3c0534d250` | x86 (PE32) | `1.2.0.2` / `4.12.0.1` | `VENTOBYTE SL` | Valid | `STATIC_BINARY_OBSERVATION` |
| `ProxyChecker.exe` | 814,184 | `bbc86a816f4f01a49cb4fd2b7139ca6696e068c08a83b361f8c6bafb6eee78ad` | x86 (PE32) | `1.57.0.2` / `4.12.0.1` | `VENTOBYTE SL` | Valid | `STATIC_BINARY_OBSERVATION` |
| `Driver\ProxifierDrv.sys` | 58,440 | `02f14c3496acd37d6087496d2da49394ada4a6ab60f2f6bf92b7b8a3a08bb20b` | x86_64 (PE32+) | `1.0.120.2` / `4.12.0.1` | `Microsoft Windows Hardware Compatibility Publisher` | Valid (WHQL) | `STATIC_BINARY_OBSERVATION` |
| `Driver\ProxifierDrv.cat` | 10,958 | `322da924d5ea34ef49a377042a9bbf6f0b4d4fb3cb2b7fef1cce3b97b1a2082b` | Security Catalog | Date: `08/29/2023` | `Microsoft Windows Hardware Compatibility Publisher` | Valid (WHQL) | `STATIC_BINARY_OBSERVATION` |
| `Driver\ProxifierDrv.inf` | 2,823 | `1e68164546422f3a98411e90c47d77a248f6f4dd6d32b943dc90ff69021b4acb` | Text / INF | Date: `08/28/2023` | N/A (Catalog referenced) | Valid | `STATIC_BINARY_OBSERVATION` |

*Note: Signatures were validated using Windows `Get-AuthenticodeSignature` against official root certificate stores.*

## 2. Kernel Driver Architecture (`ProxifierDrv.sys`)

### 2.1. INF Installation Registration (`STATIC_BINARY_OBSERVATION`)
Inspection of `Driver\ProxifierDrv.inf` confirms the driver registration parameters:
- **Class:** `WFPCALLOUTS`
- **Class GUID:** `{57465043-616C-6C6F-7574-5F636C617373}`
- **Catalog File:** `ProxifierDrv.cat`
- **Service Name:** `ProxifierDrv`
- **Display Description:** `ProxifierDrv Callout Driver`
- **Service Type:** `SERVICE_KERNEL_DRIVER` (`0x00000001`)
- **Start Type:** `SERVICE_DEMAND_START` (`0x00000003`)
- **Error Control:** `SERVICE_ERROR_NORMAL` (`0x00000001`)
- **Dependencies:** `BFE` (Windows Base Filtering Engine)

### 2.2. Verified Complete PE Import Tables (`STATIC_BINARY_OBSERVATION`)
Static extraction via GNU `objdump -p` and Python `pefile` directly against `ProxifierDrv.sys` confirms the exact set of imported dynamically bound kernel libraries and APIs (every imported function is enumerated below):

#### 1. `fwpkclnt.sys` (Windows Filtering Platform Kernel Client — Exactly 26 APIs)
1. `FwpsInjectTransportSendAsync0`
2. `FwpsInjectTransportReceiveAsync0`
3. `FwpsQueryPacketInjectionState0`
4. `FwpsFlowAssociateContext0`
5. `FwpsFlowRemoveContext0`
6. `FwpsFreeNetBufferList0`
7. `FwpsReleaseClassifyHandle0`
8. `FwpsPendClassify0`
9. `FwpsCompleteClassify0`
10. `FwpsAcquireWritableLayerDataPointer0`
11. `FwpsApplyModifiedLayerData0`
12. `FwpsAllocateNetBufferAndNetBufferList0`
13. `FwpsCalloutRegister1`
14. `FwpsCalloutUnregisterByKey0`
15. `FwpsInjectionHandleCreate0`
16. `FwpsInjectionHandleDestroy0`
17. `FwpsRedirectHandleCreate0`
18. `FwpsRedirectHandleDestroy0`
19. `FwpmEngineOpen0`
20. `FwpmEngineClose0`
21. `FwpmProviderAdd0`
22. `FwpmSubLayerAdd0`
23. `FwpmCalloutAdd0`
24. `FwpmFilterAdd0`
25. `FwpsQueryConnectionRedirectState0`
26. `FwpsAcquireClassifyHandle0`

#### 2. `ntoskrnl.exe` (Windows Kernel Executive — Exactly 15 APIs)
1. `KeAcquireInStackQueuedSpinLock`
2. `IoWMIRegistrationControl`
3. `RtlGetVersion`
4. `MmGetSystemRoutineAddress`
5. `RtlInitUnicodeString`
6. `PsGetCurrentThreadId`
7. `IoFreeMdl`
8. `IoAllocateMdl`
9. `MmBuildMdlForNonPagedPool`
10. `ExFreePoolWithTag`
11. `RtlCopyUnicodeString`
12. `ExAllocatePoolWithTag`
13. `KeQueryUnbiasedInterruptTime`
14. `KeReleaseInStackQueuedSpinLock`
15. `KeInitializeSpinLock`

#### 3. `NDIS.SYS` (Network Driver Interface Specification — Exactly 7 APIs)
1. `NdisRetreatNetBufferDataStart`
2. `NdisAllocateNetBufferListPool`
3. `NdisFreeNetBufferListPool`
4. `NdisAllocateGenericObject`
5. `NdisGetDataBuffer`
6. `NdisAdvanceNetBufferDataStart`
7. `NdisFreeGenericObject`

#### 4. `WppRecorder.sys` (Software Tracing — Exactly 3 APIs)
1. `WppAutoLogStart`
2. `WppAutoLogStop`
3. `WppAutoLogTrace`

#### 5. `WDFLDR.SYS` (KMDF Framework Loader — Exactly 4 APIs)
1. `WdfVersionUnbind`
2. `WdfVersionBindClass`
3. `WdfVersionUnbindClass`
4. `WdfVersionBind`

### 2.3. WFP Layers and Filtering Callouts (`STATIC_BINARY_OBSERVATION` + `MICROSOFT_DOCUMENTATION`)
String tables extracted from `ProxifierDrv.sys` confirm the exact WFP filtering layers:
- `FWPS_LAYER_ALE_CONNECT_REDIRECT_V4` and `FWPS_LAYER_ALE_CONNECT_REDIRECT_V6`: Intercepts initial TCP and UDP socket connection requests prior to packet transmission.
- `FWPS_LAYER_DATAGRAM_DATA_V4` and `FWPS_LAYER_DATAGRAM_DATA_V6`: Intercepts raw datagrams for UDP tunneling and DNS capture.
- `FWPS_METADATA_FIELD_PROCESS_ID`: Extracted at the ALE layer to attribute the connection to the originating client process.

## 3. User-Mode Application Architecture (`Proxifier.exe`)

### 3.1. Kernel Driver Communication (`STATIC_BINARY_OBSERVATION` + `INFERENCE`)
- **Device Symlink:** `\\.\ProxifierDrv`
- **APIs:** `KERNEL32.dll!DeviceIoControl`, `CreateFileW`, `CloseHandle` (from 224 total imports in `KERNEL32.dll`).
- **Inferred Role:** The user-mode engine opens a handle to `\\.\ProxifierDrv` to exchange control messages, retrieve redirected flow events, and monitor active connections (`Driver statistics: activeFlowCount=`).

### 3.2. Inter-Process Communication (IPC) (`STATIC_BINARY_OBSERVATION` + `INFERENCE`)
- **Named Pipe:** `\\.\pipe\proxifier`
- **APIs:** `CreateNamedPipeW`, `ConnectNamedPipe` (from `KERNEL32.dll`).
- **Inferred Role:** Synchronizes settings, event telemetry, and control signals between the graphical user interface, the command line interface, and the background service worker.

### 3.3. Windows Service Integration (`STATIC_BINARY_OBSERVATION`)
- `ServiceManager.exe` imports `ADVAPI32.dll` (`CreateServiceW`, `OpenServiceW`, `StartServiceW`) to register `Proxifier.exe` as a persistent background service.
- `Proxifier.exe` imports service control routines from `ADVAPI32.dll` (out of 26 total imports):
  - `StartServiceCtrlDispatcherW`
  - `RegisterServiceCtrlHandlerExW`
  - `SetServiceStatus`
  This allows the binary to operate either as an interactive desktop GUI application or as a headless Windows Service (`ServiceProfile.ppx`).

### 3.4. Winsock and Networking Stack (`STATIC_BINARY_OBSERVATION` + `MICROSOFT_DOCUMENTATION`)
`Proxifier.exe` imports 39 APIs from `WS2_32.dll`. Key representative functions include:
- `WSASocketW`, `WSAIoctl`, `WSAAccept`, `connect`, `WSASend`, `WSARecv`, `WSAStartup`, `WSAGetLastError`, `__WSAFDIsSet`.
- Local redirection targets loopback listeners (`127.0.0.1` / `::1`), which then negotiate upstream SOCKS5 or HTTP CONNECT tunnels.
