# Proxifier vs. Proxlyn Feature and Behavioral Matrix

## 1. Overview

This matrix compares the observable features and behaviors of Proxifier (v4.14) against the current capabilities of Proxlyn.

## 2. Classification Schema

- **VERIFIED IN PROXIFIER:** Confirmed through REA binary analysis, INF manifests, string tables, or configuration artifacts.
- **VERIFIED IN PROXLYN:** Verified via unit and mock integration test suites passing in CI.
- **PARTIALLY IMPLEMENTED:** Scaffolded or foundational code exists, but complete capability is not yet operational.
- **NOT IMPLEMENTED:** Capability is absent from the codebase.
- **NOT TESTED:** Implementation exists but has not been validated against target environments.
- **UNKNOWN:** Behavior is unobserved or indeterminate.

## 3. Comparison Matrix

| Feature / Capability | Proxifier Behavior | Proxlyn Status | Status Classification | Technical Notes |
| :--- | :--- | :--- | :--- | :--- |
| **RFC 1928 SOCKS5 CONNECT** | Negotiates `0x05`, sends command `0x01`, parses REP codes. | Implemented via `Socks5Client::handshake`. | **VERIFIED IN PROXLYN** | Fully verified with mock server in CI. |
| **RFC 1929 Username/Password Auth** | Supported with optional profile encryption. | Implemented via RFC 1929 subnegotiation (`0x02`). | **VERIFIED IN PROXLYN** | Supports anonymous and auth configs. |
| **CLI Diagnostic Testing** | Via `ProxyChecker.exe` GUI utility. | CLI subcommand `proxlyn-cli test-proxy`. | **VERIFIED IN PROXLYN** | Reports handshake latency and REP errors. |
| **Secure Credential Injection** | Stored in encrypted `.ppx` profiles. | `PROXLYN_PROXY_PASSWORD` env var support. | **VERIFIED IN PROXLYN** | Warns on plaintext CLI argument usage (#12). |
| **HTTP CONNECT (RFC 7231)** | Uses `CONNECT host:port HTTP/1.1`. | Not yet implemented. | **NOT IMPLEMENTED** | Targeted for Milestone 2. |
| **Rule Matching Engine** | Evaluates Application, Target, Port, Action. | Core abstractions exist (`TargetAddr`). | **PARTIALLY IMPLEMENTED** | Needs rule evaluator and precedence engine. |
| **Rule Precedence & Ordering** | Strict top-down first-match evaluation. | Not yet implemented. | **NOT IMPLEMENTED** | Priority pipeline required in `proxlyn-core`. |
| **Direct Connections** | Bypasses proxying per rule (`Direct`). | Not yet implemented. | **NOT IMPLEMENTED** | Target connections proceed unredirected. |
| **Blocked Connections** | Drops or rejects connection (`Block`). | Not yet implemented. | **NOT IMPLEMENTED** | Requires connection reset or abort action. |
| **Proxy Chains & Redundancy** | Sequential, load-balanced, and redundant chains. | Not yet implemented. | **NOT IMPLEMENTED** | Future milestone. |
| **DNS Remote Delegation (`ViaProxy`)** | Passes domain names to SOCKS5/HTTP upstream. | `TargetAddr::Domain` encapsulates domain names. | **PARTIALLY IMPLEMENTED** | `Socks5Client` frames domains using ATYP `0x03`. |
| **IPv4 Support** | Supported across all layers. | `TargetAddr::Ip(Ipv4Addr)` supported. | **VERIFIED IN PROXLYN** | ATYP `0x01` verified. |
| **IPv6 Support** | Supported across all layers. | `TargetAddr::Ip(Ipv6Addr)` supported. | **VERIFIED IN PROXLYN** | ATYP `0x04` verified. |
| **TCP Traffic Interception** | Intercepts via `ALE_CONNECT_REDIRECT` WFP callout. | Socket connection is currently caller-driven. | **NOT IMPLEMENTED** | Requires WFP kernel driver or user-mode hooks. |
| **UDP Traffic Interception** | Intercepts via `DATAGRAM_DATA` WFP callout. | Not yet implemented. | **NOT IMPLEMENTED** | Planned after TCP milestone. |
| **Process Identification** | Uses `FWPS_METADATA_FIELD_PROCESS_ID`. | Not yet implemented. | **NOT IMPLEMENTED** | Requires kernel metadata or user-mode process audit. |
| **Redirect Loop Prevention** | Uses `FwpsQueryConnectionRedirectState0` & PID filter. | Not yet implemented. | **NOT IMPLEMENTED** | Critical safety boundary for WFP integration. |
| **Failure Recovery & Timeouts** | Redundancy failover and emergency watchdog. | Tokio async timeout wrapped around handshake. | **PARTIALLY IMPLEMENTED** | Timeout configurable; retry/failover absent. |
| **Headless Windows Service** | Managed via `ServiceManager.exe` / `StartServiceCtrlDispatcher`.| Standalone CLI binary currently. | **NOT IMPLEMENTED** | Future daemon milestone. |
