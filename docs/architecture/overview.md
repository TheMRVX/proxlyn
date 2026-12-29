# Proxlyn Architecture Overview

## 1. System Vision

Proxlyn is a native Windows application-level proxy router designed to intercept and route network traffic on a per-application and per-rule basis. It operates without heavy web runtimes or external network dependencies, ensuring low latency, minimal memory usage, and native system stability.

## 2. Logical Components

```text
┌────────────────────────────────────────────────────────┐
│               Windows Applications                     │
│         (Browsers, CLI tools, Game clients)            │
└──────────────────────────┬─────────────────────────────┘
                           │ TCP connect request
                           ▼
┌────────────────────────────────────────────────────────┐
│      Windows Filtering Platform (Kernel Callout)       │
│      ProxlynDrv.sys (ALE_CONNECT_REDIRECT_V4/V6)       │
│  - Modifies remoteAddressAndPort to loopback proxy port│
│  - Sets localRedirectTargetPID and localRedirectHandle │
│  - Attaches localRedirectContext (orig IP/Port/PID)    │
└──────────────────────────┬─────────────────────────────┘
                           │ Redirected Local Connection
                           ▼
┌────────────────────────────────────────────────────────┐
│               Proxlyn Core / Service (Rust)            │
│  ┌──────────────────────────────────────────────────┐  │
│  │ SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT        │  │
│  │ (Recovers original destination context)          │  │
│  ├──────────────────────────────────────────────────┤  │
│  │ SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS          │  │
│  │ (Applies opaque record to prevent loops)         │  │
│  ├──────────────────────────────────────────────────┤  │
│  │ Rule Engine: DestinationIdentity, Path, Port     │  │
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
  - Target `DestinationIdentity` (trusted hostnames, IP/CIDR ranges, and ambiguous candidate hostnames).
  - Target destination port or port ranges.
  - Action types: `Direct`, `Proxy`, or `Block`.
- Provides the declarative TOML profile loader (`schema_version = 1`), recursive plaintext-password rejection (`ADR-0003`), OS-agnostic `CredentialResolver` trait returning `ProxySecret`, dry-run validation, and atomic `RuleEngine::apply_configuration` reloads ([profile config spec](../specs/toml-profile-config-spec.md)).

### Proxlyn Router (`crates/proxlyn-router`)
- `#![deny(unsafe_code)]` local loopback TCP router and bidirectional async relay bridging `proxlyn-core` and `proxlyn-windows` ([technical spec](../specs/loopback-router-technical-spec.md)).
- Supports optional dual-bind (`127.0.0.1` and `[::1]`), `Semaphore`-bounded concurrency, graceful shutdown, short-locked `std::sync::RwLock<RuleEngine>` atomic reloads, pre-connect `TcpSocket` WFP redirect-record tagging via `RedirectRuntime`, pluggable `DestinationResolver`, fixed 16 KiB per-direction relay buffers with activity-resetting idle timeout, and fail-closed rejection when redirect metadata is absent.
- Includes `DnsCorrelator` (RFC 2544 `198.18.0.0/15` synthetic carrier IP allocator with bounded LRU + TTL eviction implementing `DestinationResolver`) and `DnsProxyServer` (compact RFC 1035 loopback UDP responder) to correlate domain rules and forward `TargetAddr::Domain` upstream ([DNS spec](../specs/dns-synthetic-ip-spec.md)).

### Proxlyn Service (`crates/proxlyn-service`)
- Headless Windows Service runner (`proxlyn-service.exe`) supporting Windows SCM (`StartServiceCtrlDispatcherW`, `RegisterServiceCtrlHandlerExW`, `SetServiceStatus`) and foreground `--console` mode (with `--mock-wfp` for non-elevated/driverless testing) ([service spec](../specs/windows-service-spec.md)).
- Orchestrates `LoopbackRouter`, optional `DnsProxyServer` / `DnsCorrelator`, `ServiceCredentialResolver` (`proxlyn-secrets` Credential Manager backend), dynamic BFE filter lifecycle (`FWPM_SESSION_FLAG_DYNAMIC` fail-open session), `\\.\ProxlynDrv` IOCTL/watchdog heartbeat channel matching `driver/ProxlynDrv/shared_abi.h`, and rollback on startup failure.
- Exposes a DACL-hardened Named Pipe control IPC server (`\\.\pipe\proxlyn`, default SDDL `D:P(A;;GA;;;SY)(A;;GA;;;BA)`) with bounded 64 KiB length-prefixed TOML frames for `Ping`, `Status`, `Reload`, and `Telemetry`.

### Proxlyn CLI (`crates/proxlyn-cli`)
- Lightweight command-line utility for proxy diagnostics (`test-proxy`), dry-run TOML profile validation (`profile validate`), Windows Credential Manager management (`cred set|delete|status`), and Named Pipe IPC control of `proxlyn-service` (`service ping|status|reload|telemetry`) ([CLI spec](../specs/management-cli-spec.md)).
- Interacts with `proxlyn-core`, `proxlyn-secrets`, and `proxlyn-service` without requiring a GUI or exposing plaintext secrets on the command line (`ADR-0003`).

### Windows Native Integration (`ProxlynDrv.sys` & Service)
- Adopts a dual-component architecture per [ADR-0002](adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md):
  - **Kernel Callout Driver (`ProxlynDrv.sys`):** Hooks `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4` and `_V6` to redirect matching flows to loopback by modifying `remoteAddressAndPort` in `FWPS_CONNECT_REQUEST0`, assigning `localRedirectTargetPID` and `localRedirectHandle`, and attaching original destination metadata to `localRedirectContext`.
  - **User-Mode Proxy Service (`proxlyn-service`):** Recovers original destination context using `SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT` and applies the opaque tracking record to outbound sockets using `SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS` to prevent redirection loops.
- Programmatically exempts Proxlyn's PID and upstream proxy clients to guarantee recursive loop avoidance.
- All Windows Filtering Platform integration strictly follows official Microsoft WDK and Winsock specifications documented in [ADR-0002](adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md).

### Architectural Decision Records
- [ADR-0001: Native Rust and Win32 Architecture Selection](adr/ADR-0001-native-architecture-selection.md)
- [ADR-0002: Dual-Component WFP Interception, Original Destination Recovery, and Loop Prevention](adr/ADR-0002-windows-filtering-platform-interception-and-loop-prevention.md)
- [ADR-0003: Command-Line and Configuration Credential Protection](adr/ADR-0003-cli-and-configuration-credential-protection.md)
- [ADR-0004: Loopback Router Runtime, Pre-Connect Socket Tagging, and Single-Source Proxy Registry](adr/ADR-0004-loopback-router-runtime-and-socket-tagging.md)

### Desktop Management Console (Phase 3)
- Native Windows UI (Win32 or lightweight WPF/C# decoupled via IPC) for configuration management, connection monitoring, and rule editing.
