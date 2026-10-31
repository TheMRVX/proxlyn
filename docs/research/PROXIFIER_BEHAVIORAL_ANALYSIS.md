# Proxifier Behavioral Analysis and Profile Specification

## 1. Overview

This document details the observed behavioral models, configuration schemas, rule processing pipelines, and connection lifecycle mechanics of Proxifier based on clean-room static inspection of its installation files, configuration profiles (`.ppx`), binary string tables, and Microsoft platform specifications.

All findings are categorized according to the project's evidence taxonomy:
- `STATIC_BINARY_OBSERVATION`
- `CONTROLLED_RUNTIME_OBSERVATION`
- `VENDOR_DOCUMENTATION`
- `MICROSOFT_DOCUMENTATION`
- `INFERENCE`
- `UNKNOWN`

## 2. Profile Configuration Schema (`.ppx`) (`STATIC_BINARY_OBSERVATION`)

Proxifier stores configurations as structured XML profiles. The schema root observed in installation files is:

```xml
<ProxifierProfile version="102" platform="Windows" product_id="0" product_minver="400">
```

### 2.1. `<Options>` Section (`STATIC_BINARY_OBSERVATION`)
Defines global network handling and interception parameters:
- `<Resolve>`:
  - `AutoModeDetection` (`enabled="true"`): Automatically determines whether destination hostnames should be resolved locally or delegated to the upstream proxy.
  - `ViaProxy` (`enabled="true|false"`): Instructs Proxifier to pass unresolved FQDN domains directly to SOCKS5/HTTP CONNECT proxies, preventing local DNS leakage.
  - `ExclusionList`: Semicolon-delimited list of hostnames excluded from proxy resolution (e.g., `%ComputerName%; localhost; *.local`).
  - `BlockNonATypes` (`enabled="true|false"`): Drops non-A DNS record queries when proxying.
- `<ConnectionLoopDetection enabled="true" resolve="true" />`: Actively detects recursive connection loops (e.g., an application proxy trying to proxy its own outbound tunnel).
- `<HandleDirectConnections enabled="true|false" />`: Intercepts and logs connections even when routed directly to physical adapters.
- `<ProcessServices enabled="true|false" />`: Routes connections originating from background Windows services.
- `<ProcessOtherUsers enabled="true|false" />`: Intercepts network flows originating from other user sessions.

### 2.2. `<ProxyList>` Section (`STATIC_BINARY_OBSERVATION`)
Defines upstream proxy servers:
- `<Proxy id="<int>" type="SOCKS5|HTTPS|SOCKS4">`
  - `<Address>`: IPv4, IPv6, or domain name.
  - `<Port>`: Integer port (e.g., `10808`).
  - `<Label>`: User-defined mnemonic alias.
  - `<Authentication enabled="true">`: Optional username and password container (with `<Encryption mode="basic|aes" />`).

### 2.3. `<ChainList>` Section (`STATIC_BINARY_OBSERVATION`)
Defines composite proxy combinations:
- Types observed: `redundancy`, `load_balancing`, and sequential proxy chains.
- Redundancy attributes:
  - `<RedundancyTimeout>`: Handshake timeout in seconds before failing over to the next candidate.
  - `<RedundancyRecheckTime>`: Interval for testing healthy restoration of dead proxies.
  - `<RedundancyTryDirect>`: Fallback to direct network interface if all configured proxies fail.

### 2.4. `<RuleList>` Section and Routing Evaluation (`STATIC_BINARY_OBSERVATION` + `VENDOR_DOCUMENTATION`)
Rules are listed sequentially in XML. Vendor documentation and profile ordering indicate strict top-down, first-match evaluation:

```xml
<Rule enabled="true">
    <Name>Example App Rule</Name>
    <Applications>telegram.exe; browser.exe</Applications>
    <Targets>*.internal; 10.0.0.0/8; 192.168.*</Targets>
    <Ports>80; 443; 8000-8080</Ports>
    <Action type="Proxy">105</Action>
</Rule>
```

Supported rule actions:
- `Direct`: Bypass proxying; route through the default network interface.
- `Block`: Reject or reset the socket connection.
- `Proxy`: Forward traffic to the designated proxy ID.
- `Chain`: Route through a defined proxy chain.

A mandatory catch-all `Default` rule terminates the list.

## 3. Connection Redirection and Loop Prevention (`STATIC_BINARY_OBSERVATION` + `MICROSOFT_DOCUMENTATION`)

### 3.1. Kernel-Level Loop Prevention
Proxifier avoids recursive redirection loops through two kernel mechanisms evidenced by import tables:
1. **Redirect State Verification:** Calls `FwpsQueryConnectionRedirectState0` at the `ALE_CONNECT_REDIRECT` layer. If a flow has already been redirected by the driver or another filter, it is ignored (`FWPS_CONNECTION_REDIRECTED_BY_SELF`).
2. **Packet Injection State Tracking:** Queries `FwpsQueryPacketInjectionState0` to verify whether packets were previously injected by self (`FWPS_PACKET_PREVIOUSLY_INJECTED_BY_SELF`).

*Note: These mechanisms are inferred from verified import symbols in `fwpkclnt.sys` and Microsoft WFP API specifications; they have not been traced under a live kernel debugger.*

### 3.2. User-Mode Process Identification (`STATIC_BINARY_OBSERVATION` + `INFERENCE`)
- Proxifier extracts originating process information via WFP metadata (`FWPS_METADATA_FIELD_PROCESS_ID`).
- It exempts the proxy server process itself to avoid redirecting outbound proxy traffic back into the local listener.

### 3.3. Emergency Stop Watchdog (`STATIC_BINARY_OBSERVATION`)
The driver binary contains the error string:
`"Too many abandoned redirection requests detected. Engine emergency stop"`
This indicates a kernel watchdog monitoring pending redirection requests, tripping a fail-safe state if the user-mode service crashes or fails to service redirected flows.
