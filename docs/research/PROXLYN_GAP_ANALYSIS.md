# Proxlyn Architectural Gap Analysis and Technical Roadmap

## 1. Executive Summary

Reverse-engineering research conducted with REA on Proxifier has revealed four critical architectural gaps between the current Proxlyn MVP and a fully functional application-level Windows proxy router:
1. **Network Interception & Redirect Architecture**
2. **Original Destination Recovery (`SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`)**
3. **Sequential Rule Matching Engine**
4. **Recursive Connection Loop Prevention**

## 2. Detailed Gap Analysis

### 2.1. Network Interception: Kernel Driver vs. User-Mode WFP
- **Proxifier Architecture:** Employs a custom WHQL-signed kernel callout driver (`ProxifierDrv.sys`) registered under the `BFE` service, hooking `ALE_CONNECT_REDIRECT` and `DATAGRAM_DATA`.
- **Proxlyn Strategy & Trade-off:**
  - Modern Windows (Windows 10 1809+, Windows 11, Windows Server 2019+) supports **User-Mode WFP Connection Redirection** (`FWP_ACTION_REDIRECT`) directly via the user-mode Base Filtering Engine API (`FwpmEngineOpen0`, `FwpmFilterAdd0`).
  - Developing and running a custom kernel-mode callout driver requires kernel code signing (EV certificate + Microsoft WHQL attestation), poses bug-check / BSOD stability risks, and requires elevated administrative execution.
  - **Decision:** Proxlyn will prioritize a user-mode WFP redirection architecture using standard Windows filtering APIs for TCP/UDP interception, avoiding premature kernel driver development while achieving application-level interception.

### 2.2. Original Destination Recovery
- **Problem:** When an outbound TCP connection from an application (e.g., `browser.exe -> 93.184.216.34:443`) is intercepted and redirected by WFP to Proxlyn's local routing listener (e.g., `127.0.0.1:19800`), the accepted TCP stream socket on Proxlyn sees a local peer address (`127.0.0.1`), losing the target IP.
- **Solution Identified via Windows Network Architecture:**
  - In Windows WFP, when a connection is redirected at the ALE layer, Windows attaches a redirect record to the socket.
  - The local proxy server retrieves the original target address by invoking `WSAIoctl` with the control code:
    `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS`
  - This allows Proxlyn to extract the real target (`93.184.216.34:443`), evaluate matching rules, and establish the upstream SOCKS5 tunnel.

### 2.3. Sequential Rule Matching Engine
- **Observed Proxifier Model:** Rules evaluate top-down with conditions:
  - `Applications`: Executable binary names or paths (e.g. `slack.exe`, `curl.exe`).
  - `Targets`: IP wildcards (`10.0.*`), CIDR notations (`192.168.1.0/24`), FQDN wildcards (`*.internal`), or special tokens (`%ComputerName%`, `localhost`).
  - `Ports`: Comma/semicolon-separated lists or ranges (`80, 443, 8000-8080`).
  - `Action`: `Direct`, `Block`, `Proxy(<id>)`, or `Chain(<id>)`.
- **Proxlyn Current Status:** Only `TargetAddr` exists.
- **Action Required:** Design and implement a dedicated `proxlyn-rules` module in `proxlyn-core` featuring compiled pattern matchers and deterministic priority resolution.

### 2.4. Recursive Connection Loop Prevention
- **Observed Proxifier Model:** Proxifier checks `FwpsQueryConnectionRedirectState0` in the driver and automatically exempts upstream proxy client process IDs.
- **Proxlyn Requirement:**
  - When Proxlyn opens an outbound TCP socket to an upstream proxy server (e.g., `127.0.0.1:1080`), that socket must **NOT** be intercepted and redirected by WFP.
  - Proxlyn must exempt its own PID (`std::process::id()`) and any designated upstream proxy processes from WFP filtering conditions (`FWPM_CONDITION_ALE_APP_ID` or PID filtering).

## 3. Corrected Project Implementation Roadmap

Based on verified research findings, the project roadmap is updated:

```mermaid
flowchart TD
    M1["Milestone 1: SOCKS5 Client MVP (Completed)"]
    M2["Milestone 2: Rule Matching & Priority Engine"]
    M3["Milestone 3: HTTP CONNECT Protocol Client (RFC 7231)"]
    M4["Milestone 4: Local Routing Server & Original Destination Recovery"]
    M5["Milestone 5: User-Mode WFP ALE Interception & Loop Prevention"]
    M6["Milestone 6: System Service & Management CLI"]

    M1 --> M2
    M2 --> M3
    M3 --> M4
    M4 --> M5
    M5 --> M6
```

1. **Milestone 2: Rule Matching & Priority Engine:**
   - In-memory rule evaluation engine supporting application names, IP/CIDR ranges, domain wildcards, and port ranges.
   - Deterministic sequential evaluation with `Direct`, `Block`, and `Proxy` actions.
2. **Milestone 3: HTTP CONNECT Client (RFC 7231):**
   - Clean-room HTTP tunneling client implementing `CONNECT` method, basic authentication, and response code handling.
3. **Milestone 4: Local Routing Server & Original Destination Recovery:**
   - Async TCP listener accepting redirected socket connections.
   - Querying `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS` to recover original destinations and dispatching through the rule engine.
4. **Milestone 5: User-Mode WFP ALE Interception & Loop Prevention:**
   - Establishing WFP ALE connection redirect filters on Windows without kernel drivers.
   - Rigid PID exclusion to guarantee loop prevention.
5. **Milestone 6: System Service & Management CLI:**
   - Background Windows service runner, named pipe IPC, and configuration file persistence.
