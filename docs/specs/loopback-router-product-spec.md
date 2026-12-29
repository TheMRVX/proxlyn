---
title: "Local Loopback Router — Product Specification"
status: implemented
owner: "TheMRVX"
last_updated: 2026-12-28
related_specs:
  - docs/specs/loopback-router-technical-spec.md
---

# Local Loopback Router — Product Specification

## Context and Problem Statement

Proxlyn currently provides upstream protocol clients (`Socks5Client` and `HttpConnectClient`), a deterministic ordered `RuleEngine`, and Windows Filtering Platform (WFP) Winsock IOCTL wrappers (`proxlyn-windows`) as independent libraries. It lacks the local user-mode data-plane server required to accept redirected TCP connections, recover original destinations, evaluate routing policies, and relay bidirectional traffic.

This specification defines `TASK-M4-02` from the [MVP Task Plan](../engineering/MVP_TASK_PLAN.md) (tracked in [Issue #78](https://github.com/TheMRVX/proxlyn/issues/78)) and unblocks both DNS synthetic IP correlation (`TASK-M4-03`) and the Windows Service runner (`TASK-M6-03`).

## Goals

- Accept redirected TCP connections on loopback addresses (`127.0.0.1:<port>` and optionally `[::1]:<port>`) with bounded concurrency and graceful shutdown.
- Recover original destination metadata (IP, port, originating process identity) and opaque loop-prevention tracking records for every accepted flow; immediately reject any connection lacking valid redirect metadata so the listener can never operate as an unauthenticated open local proxy.
- Evaluate ordered routing rules and enforce every policy outcome deterministically:
  - `Block`: terminate the client connection immediately with no outbound attempt.
  - `Direct`: connect directly to the original destination with loop-prevention records applied before connection establishment.
  - `Proxy`: connect to the designated upstream proxy (SOCKS5 or HTTP CONNECT) with loop-prevention records applied before connection establishment, perform the upstream handshake, and tunnel traffic.
  - Proxy failure: enforce the explicitly configured proxy-failure policy (`FailClosed`, `BypassDirect`, or single-hop `FallbackProxy`) without ever silently falling back to `Direct`.
- Relay full-duplex TCP traffic cleanly across TCP half-closes while enforcing bounded connect, handshake, and activity-based idle timeouts.
- Support atomic live replacement of routing rules and policies for future service reloads, and execute deterministic automated verification in CI without requiring a kernel driver.

## Non-Goals

- DNS observation and synthetic IP allocation (`198.18.0.0/15`) — deferred to `TASK-M4-03`.
- Windows Service lifecycle, BFE filter installation, and Named Pipe IPC — deferred to `TASK-M6-03`.
- Declarative TOML profile loading and credential reference resolution — deferred to `TASK-M6-02`.
- UDP or QUIC/HTTP3 interception, proxy chaining, and TLS-to-proxy (`https://`) upstream connections.
- Modifying, building, or installing the kernel callout driver (`driver/ProxlynDrv/`, `TASK-M5-02`).

## User and Operator Journeys

1. **Direct-routed connection:** A local application's TCP flow is redirected to the loopback listener. The router recovers the original IP/port and process identity, matches a `Direct` rule, opens an outbound TCP connection tagged with the flow's redirect records, and relays bytes in both directions until either or both sides close cleanly.
2. **Proxied connection (SOCKS5 or HTTP CONNECT):** A redirected flow matches a `Proxy` rule. The router reads the proxy definition (including protocol and credentials) from the rule engine's registry, tags the outbound proxy socket with the flow's redirect records, performs the matching RFC 1928/1929 or RFC 9110/9112 handshake, and relays traffic. When a trusted hostname is present, the hostname is sent to the upstream proxy to avoid leaking local DNS resolution.
3. **Blocked connection:** A redirected flow matches a `Block` rule or triggers a `FailClosed` unknown-destination policy. The router drops the accepted socket immediately without opening any outbound connection.
4. **Upstream proxy failure:** When connecting to or handshaking with an upstream proxy fails, the router consults the configured failure policy:
   - `FailClosed` (default): closes the client connection with no `Direct` attempt.
   - `BypassDirect`: opens a tagged direct connection to the original destination only because the operator explicitly configured it.
   - `FallbackProxy`: attempts a single retry through the designated secondary proxy, rejecting cycles or unregistered fallback IDs.
5. **Unauthenticated loopback probe:** Any local process connecting directly to the loopback listener port without WFP redirect metadata is rejected immediately before rule evaluation or outbound I/O.
6. **Atomic live policy reload:** An operator or future service swaps the active ruleset or policy at runtime. In-flight relays continue safely; subsequent accepted connections immediately observe the new validated ruleset without listener restart.

## Acceptance Criteria

All observable behaviors are verified through the formal `AC-001` through `AC-015` table in the [Local Loopback Router — Technical Specification](loopback-router-technical-spec.md#9-acceptance-criteria-ac-id-table), covering happy paths (`AC-001`–`AC-008`), boundary/error handling (`AC-009`–`AC-012`), negative security guarantees (`AC-013`–`AC-014`), and concurrency/shutdown bounds (`AC-015`).
