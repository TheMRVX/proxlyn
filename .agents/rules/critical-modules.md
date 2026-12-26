---
trigger: glob
globs: "driver/**,crates/proxlyn-windows/**,crates/proxlyn-secrets/**,crates/proxlyn-core/src/socks5.rs,crates/proxlyn-core/src/http_connect.rs,crates/proxlyn-core/src/protocol.rs,crates/proxlyn-core/src/identity.rs,crates/proxlyn-core/src/rule.rs"
description: Mandatory AC-ID coverage, unsafe/FFI safety invariants, and public-spec contract guardrails for Proxlyn's driver, Win32 FFI, credential storage, and protocol/routing boundaries.
---

# Critical Module Guardrails

When modifying files matched by this rule:

1. **Mandatory `AC-ID` Table:** Before writing implementation code for non-trivial changes, define a formal `AC-ID` table (`P0`/`P1`) covering **Happy Path**, **Boundary/Error**, and **Negative** conditions.
2. **Test Parity:** Every `P0` row must map to a named automated test (Tier 1 unit test or Tier 2 deterministic loopback mock test per `docs/engineering/TESTING.md`); happy-path-only tests are rejected.
3. **`unsafe`, FFI, and ABI Invariants:**
   - `crates/proxlyn-core` MUST retain `#![deny(unsafe_code)]`.
   - Every `unsafe` block in `proxlyn-windows`, `proxlyn-secrets`, or C code in `driver/ProxlynDrv/` must include an explicit safety invariant comment (pointer non-nullness via `NonNull`, length/null checks before `slice::from_raw_parts`, RAII cleanup guards, IRQL/pool constraints).
   - Any change to `driver/ProxlynDrv/shared_abi.h` or `#[repr(C)]` layouts requires synchronized updates across both C and Rust definitions and layout assertion tests.
4. **Public-Specification & ADR Alignment:** Protocol, interception, and credential-handling changes must cite official public specifications (RFC 1928/1929, RFC 9110/9112, Microsoft WDK/WFP docs) and update `docs/architecture/overview.md` and `docs/architecture/adr/ADR-NNNN-*.md` in the same PR.
