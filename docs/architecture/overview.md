# Proxlyn Architecture Overview

## 1. System Vision

Proxlyn is a native Windows application-level proxy router designed to intercept and route network traffic on a per-application and per-rule basis. It operates without heavy web runtimes or external network dependencies, ensuring low latency, minimal memory usage, and native system stability.

## 2. Logical Components

```text
┌────────────────────────────────────────────────────────┐
│               Windows Applications                     │
│         (Browsers, CLI tools, Game clients)            │
└──────────────────────────┬─────────────────────────────┘
                           │ TCP Connect
                           ▼
┌────────────────────────────────────────────────────────┐
│             Windows Interception Layer                 │
│      (Win32 LSP / Future WFP Connection Redirect)      │
└──────────────────────────┬─────────────────────────────┘
                           │ Redirected Local Connection
                           ▼
┌────────────────────────────────────────────────────────┐
│               Proxlyn Core (Rust)                      │
│  ┌──────────────────────────────────────────────────┐  │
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

### Windows Native Integration (Phase 2)
- C/C++ or Rust Win32 bindings interfacing with Windows network subsystem.
- Evaluates Windows Filtering Platform (WFP) `ALE_CONNECT_REDIRECT` layer for system-level transparent redirection in future milestones.

### Desktop Management Console (Phase 3)
- Native Windows UI (Win32 or lightweight WPF/C# decoupled via IPC) for configuration management, connection monitoring, and rule editing.
