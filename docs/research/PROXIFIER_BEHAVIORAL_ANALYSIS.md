# Proxifier Behavioral Analysis and Profile Specification

## 1. Overview

This document details the observed behavioral models, configuration schemas, rule processing pipelines, and connection lifecycle mechanics of Proxifier based on clean-room inspection of its installation files, configuration profiles (`.ppx`), and string tables.

## 2. Profile Configuration Schema (`.ppx`)

Proxifier stores configurations as structured XML profiles. The schema root is:

```xml
<ProxifierProfile version="102" platform="Windows" product_id="0" product_minver="400">
```

### 2.1. `<Options>` Section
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

### 2.2. `<ProxyList>` Section
Defines upstream proxy servers:
- `<Proxy id="<int>" type="SOCKS5|HTTPS|SOCKS4">`
  - `<Address>`: IPv4, IPv6, or domain name.
  - `<Port>`: Integer port (e.g., `10808`).
  - `<Label>`: User-defined mnemonic alias.
  - `<Authentication enabled="true">`: Optional username and password container (with `<Encryption mode="basic|aes" />`).

### 2.3. `<ChainList>` Section
Defines composite proxy combinations:
- Types observed: `redundancy`, `load_balancing`, and sequential proxy chains.
- Redundancy attributes:
  - `<RedundancyTimeout>`: Handshake timeout in seconds before failing over to the next candidate.
  - `<RedundancyRecheckTime>`: Interval for testing healthy restoration of dead proxies.
  - `<RedundancyTryDirect>`: Fallback to direct network interface if all configured proxies fail.

### 2.4. `<RuleList>` Section and Routing Evaluation
Rules are evaluated in strict sequential, top-down order. The first rule whose criteria match the connection parameters determines the routing action.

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

A mandatory catch-all `Default` rule sits at the end of the list.

## 3. Connection Redirection and Loop Prevention

### 3.1. Kernel-Level Loop Prevention
Proxifier avoids recursive redirection loops through two kernel mechanisms:
1. **Redirect State Verification:** Calls `FwpsQueryConnectionRedirectState0` at the `ALE_CONNECT_REDIRECT` layer. If a flow has already been redirected by the driver or another filter, it is ignored.
2. **Packet Injection State Tracking:** Queries `FwpsQueryPacketInjectionState0` to verify whether packets were previously injected by self (`FWPS_PACKET_PREVIOUSLY_INJECTED_BY_SELF`).

### 3.2. User-Mode Process Identification
- Proxifier obtains the originating process ID (`FWPS_METADATA_FIELD_PROCESS_ID`) from the driver.
- It automatically exempts the proxy server process itself (e.g., if a local proxy daemon like `xray.exe` or `v2ray.exe` is running, outbound traffic from that PID must connect directly to the internet to prevent an immediate dead loop).

### 3.3. Emergency Stop Watchdog
The driver maintains watchdog counters for pending redirection requests. If user space terminates abnormally or fails to handle redirected flows, the driver trips an emergency stop:
`"Too many abandoned redirection requests detected. Engine emergency stop"`.
