# Proxlyn Architecture Overview

## 1. System Vision

Proxlyn is a native Windows application-level proxy router designed to intercept and route network traffic on a per-application and per-rule basis. It operates without heavy web runtimes or external network dependencies, ensuring low latency, minimal memory usage, and native system stability.

## 2. Logical Components

```text
┌────────────────────────────────────────────────────────┐
│               Windows Applications                     │
│         (Browsers, CLI tools, Game clients)            │
└──────────────────────────┬─────────────────────────────┘
                           │ TCP Connect (SYN)
                           ▼
┌────────────────────────────────────────────────────────┐
│      Windows Filtering Platform (Kernel Callout)       │
│      ProxlynDrv.sys (ALE_CONNECT_REDIRECT_V4/V6)       │
│  - Redirects socket target to 127.0.0.1:local_port     │
│  - Attaches localRedirectContext (orig IP/Port/PID)    │
└──────────────────────────┬─────────────────────────────┘
                           │ Redirected Local Connection
                           ▼
┌────────────────────────────────────────────────────────┐
│               Proxlyn Core / Service (Rust)            │
│  ┌──────────────────────────────────────────────────┐  │
│  │ Destination Recovery: SIO_QUERY_WFP_CONTEXT      │  │
│  ├──────────────────────────────────────────────────┤  │
│  │ Loop Prevention: SIO_SET_WFP_RECORDS             │  │
│  ├──────────────────────────────────────────────────┤  │
│  │ Rule Engine: Process Path, Dest IP/CIDR, Port    │  │
│  ├──────────────────────────────────────────────────┤  │
│  │ Proxy Protocols: SOCKS5 (RFC 1928), HTTP CONNECT │  │
│  ├──────────────────────────────────────────────────┤  │
│  │ DNS Resolver & Anti-Leak Routing                 │  │
│  └──────────────────────────────────────────────────┘  │
└──────────────┬──────────────────────────┬──────────────┘
               │ Direct                   │ Proxy
               ▼                          ▼
┌────────────────────────┐   ┌───────────────────────────┐
│   Destination Host     │   │      Upstream Proxy       │
│                        │   │     (SOCKS5 / HTTP)       │
└────────────────────────┘   └─────────────┬─────────────┘
                                           │
                                           ▼
                             ┌───────────────────────────┐
                             │     Destination Host      │
                             └───────────────────────────┘
```

## 3. Component Boundaries

### Proxlyn Core (`crates/proxlyn-core`)
- Implemented purely in safe Rust where possible.
- Manages upstream proxy connections, protocol handshakes, credential handling, and socket forwarding.
- Houses the deterministic rule evaluation engine matching against:
  - Process executable name / path.
  - Target destination IP address or CIDR range.
  - Target destination port or port ranges.
  - Action types: `Direct`, `Proxy`, or `Block`.

### Proxlyn CLI (`crates/proxlyn-cli`)
- Lightweight command-line utility for manual verification, proxy diagnostics, and automated testing fixtures.
- Interacts with `proxlyn-core` directly to validate proxy handshakes without requiring a GUI.

### Windows Native Integration (`ProxlynDrv.sys` & Service)
- Adopts a dual-component architecture per [ADR-0002](adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md):
  - **Kernel Callout Driver (`ProxlynDrv.sys`):** Hooks `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4` and `_V6` to redirect matching flows to loopback and attaches destination metadata to `localRedirectContext`.
  - **User-Mode Proxy Service (`proxlyn-service`):** Recovers original destinations using `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT` and tags outbound sockets using `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` to prevent redirection loops.
- Programmatically exempts Proxlyn's PID and upstream proxy clients to guarantee recursive loop avoidance.
- For research evidence and reverse-engineering findings on Windows WFP architecture, refer to [`docs/research/`](../research/).

### Architectural Decision Records
- [ADR-0001: Native Rust and Win32 Architecture Selection](adr/ADR-0001-native-architecture-selection.md)
- [ADR-0002: Dual-Component WFP Interception, Original Destination Recovery, and Loop Prevention](adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md)
- [ADR-0003: Command-Line and Configuration Credential Protection](adr/ADR-0003-cli-and-configuration-credential-protection.md)

### Desktop Management Console (Phase 3)
- Native Windows UI (Win32 or lightweight WPF/C# decoupled via IPC) for configuration management, connection monitoring, and rule editing.
