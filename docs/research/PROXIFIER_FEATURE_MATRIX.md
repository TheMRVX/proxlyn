# Proxifier vs. Proxlyn Feature and Behavioral Matrix

## 1. Overview

This matrix compares the observable features and behaviors of Proxifier (v4.14) against the current capabilities of Proxlyn.

## 2. Standardized Classification Schema

- **`STATIC_BINARY_OBSERVATION`**: Directly observed in target binaries via REA, GNU objdump, or PE inspection.
- **`CONTROLLED_RUNTIME_OBSERVATION`**: Directly measured during live runtime execution.
- **`VENDOR_DOCUMENTATION`**: Derived from official vendor user manuals or documentation.
- **`MICROSOFT_DOCUMENTATION`**: Derived from official Microsoft Windows networking / WFP documentation.
- **`INFERENCE`**: Logical engineering conclusion based on correlated observations.
- **`VERIFIED IN PROXLYN`**: Verified via passing automated test suites in CI.
- **`PARTIALLY IMPLEMENTED`**: Scaffolded or foundational code exists in Proxlyn, but full functionality is pending.
- **`NOT IMPLEMENTED`**: Capability is not yet present in Proxlyn.
- **`UNKNOWN`**: Behavior is unobserved or indeterminate.

## 3. Comparison Matrix

| Feature / Capability | Proxifier Behavior (Evidence Class) | Proxlyn Status | Status Classification | Technical Notes |
| :--- | :--- | :--- | :--- | :--- |
| **RFC 1928 SOCKS5 CONNECT** | Negotiates `0x05`, sends command `0x01`, parses REP codes (`STATIC_BINARY_OBSERVATION`). | Implemented via `Socks5Client::handshake`. | **VERIFIED IN PROXLYN** | Fully verified with mock server in CI. |
| **RFC 1929 Username/Password Auth** | Supported with optional profile encryption (`STATIC_BINARY_OBSERVATION`). | Implemented via RFC 1929 subnegotiation (`0x02`). | **VERIFIED IN PROXLYN** | Supports anonymous and auth configs. |
| **CLI Diagnostic Testing** | Via `ProxyChecker.exe` utility (`STATIC_BINARY_OBSERVATION`). | CLI subcommand `proxlyn-cli test-proxy`. | **VERIFIED IN PROXLYN** | Reports handshake latency and REP errors. |
| **Secure Credential Injection** | Stored in encrypted `.ppx` profiles (`STATIC_BINARY_OBSERVATION`). | Interactive no-echo prompt, `--password-stdin`, `PROXLYN_PROXY_PASSWORD`, `ProxySecret` zero-on-drop. | **PARTIALLY IMPLEMENTED** | CLI & in-memory protection verified (#12, #16); persistent WinCred / DPAPI daemon store tracked in #33 (Milestone 6). |
| **HTTP CONNECT (RFC 7231)** | Uses `CONNECT host:port HTTP/1.1` (`STATIC_BINARY_OBSERVATION`). | Not yet implemented. | **NOT IMPLEMENTED** | Targeted for Milestone 3. |
| **Rule Matching Engine** | Evaluates Application, Target, Port, Action (`STATIC_BINARY_OBSERVATION` + `VENDOR_DOCUMENTATION`). | Core abstractions exist (`TargetAddr`). | **PARTIALLY IMPLEMENTED** | Targeted for Milestone 2. |
| **Rule Precedence & Ordering** | Strict top-down first-match evaluation (`VENDOR_DOCUMENTATION` + `INFERENCE`). | Not yet implemented. | **NOT IMPLEMENTED** | Priority pipeline required in `proxlyn-core`. |
| **Direct Connections** | Bypasses proxying per rule (`Direct`) (`STATIC_BINARY_OBSERVATION`). | Not yet implemented. | **NOT IMPLEMENTED** | Target connections proceed unredirected. |
| **Blocked Connections** | Drops or resets socket connection (`Block`) (`STATIC_BINARY_OBSERVATION`). | Not yet implemented. | **NOT IMPLEMENTED** | Requires connection reset or abort action. |
| **Proxy Chains & Redundancy** | Sequential, load-balanced, and redundant chains (`STATIC_BINARY_OBSERVATION`). | Not yet implemented. | **NOT IMPLEMENTED** | Future milestone. |
| **DNS Remote Delegation (`ViaProxy`)** | Passes domain names to SOCKS5/HTTP upstream (`STATIC_BINARY_OBSERVATION`). | `TargetAddr::Domain` encapsulates domain names. | **PARTIALLY IMPLEMENTED** | `Socks5Client` frames domains using ATYP `0x03`. |
| **IPv4 Support** | Supported across all layers (`STATIC_BINARY_OBSERVATION`). | `TargetAddr::Ip(Ipv4Addr)` supported. | **VERIFIED IN PROXLYN** | ATYP `0x01` verified. |
| **IPv6 Support** | Supported across all layers (`STATIC_BINARY_OBSERVATION`). | `TargetAddr::Ip(Ipv6Addr)` supported. | **VERIFIED IN PROXLYN** | ATYP `0x04` verified. |
| **TCP Traffic Interception** | Intercepts via `ALE_CONNECT_REDIRECT` WFP kernel callout (`STATIC_BINARY_OBSERVATION`). | Socket connection is currently caller-driven. | **NOT IMPLEMENTED** | Requires dual-component architecture: KMDF Callout Driver (`ProxlynDrv.sys`) + local proxy listener. |
| **UDP Traffic Interception** | Intercepts via `DATAGRAM_DATA` WFP kernel callout (`STATIC_BINARY_OBSERVATION`). | Not yet implemented. | **NOT IMPLEMENTED** | Planned after TCP interception milestone. |
| **Process Identification** | Uses `FWPS_METADATA_FIELD_PROCESS_ID` (`STATIC_BINARY_OBSERVATION` + `MICROSOFT_DOCUMENTATION`). | Not yet implemented. | **NOT IMPLEMENTED** | Callout driver provides PID in redirect context. |
| **Original Destination Recovery** | Passed via driver context, retrieved in user mode (`MICROSOFT_DOCUMENTATION`). | Not yet implemented. | **NOT IMPLEMENTED** | Handled via `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT`. |
| **Redirect Loop Prevention** | Uses `FwpsQueryConnectionRedirectState0` & redirect records (`MICROSOFT_DOCUMENTATION`). | Not yet implemented. | **NOT IMPLEMENTED** | Outbound proxy sockets tagged via `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` & PID filter. |
| **Failure Recovery & Timeouts** | Redundancy failover and emergency watchdog (`STATIC_BINARY_OBSERVATION`). | Tokio async timeout wrapped around handshake. | **PARTIALLY IMPLEMENTED** | Timeout configurable; retry/failover absent. |
| **Headless Windows Service** | Managed via `ServiceManager.exe` / `StartServiceCtrlDispatcher` (`STATIC_BINARY_OBSERVATION`). | Standalone CLI binary currently. | **NOT IMPLEMENTED** | Milestone 6 daemon milestone. |
