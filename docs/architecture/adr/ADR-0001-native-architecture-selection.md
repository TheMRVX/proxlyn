# ADR-0001: Native Rust Core and Windows System Integration

## Status
Accepted

## Date
2026-10-28

## Context
Proxlyn requires a high-performance, low-latency, and memory-efficient networking and routing engine capable of handling concurrent application traffic on Windows 10/11. The target environment includes resource-constrained development machines (limited local RAM and CPU) and production enterprise/desktop environments. Key requirements:
- Memory safety without garbage collection pauses.
- First-class asynchronous I/O and low-overhead socket forwarding.
- Clean separation between core proxy routing logic and Windows operating system APIs.
- Independent architectural design grounded in public network RFCs and Microsoft WDK/WFP specifications.
- Avoidance of heavyweight UI runtimes (Electron, CEF, WebView2) for background processing.

## Decision
1. **Primary Language:** Use **Rust** for `proxlyn-core`, implementing the protocol parsers (SOCKS5, HTTP CONNECT), routing rules engine, DNS resolution, and connection pooling.
2. **Windows OS Layer:** Use safe Rust Win32 bindings (`windows` or `windows-sys` crates) where possible, reserving minimal C/C++ FFI strictly for deep Windows Filtering Platform (WFP) callout drivers or low-level kernel interaction when necessary.
3. **Frontend Strategy:** Decouple the UI completely from the core engine via IPC. The desktop console will be native Windows (C# WPF or Win32), keeping the background proxy service purely headless.
4. **Phased Milestone Approach:** Deliver an MVP supporting SOCKS5 CONNECT negotiation and explicit proxy routing before attempting privileged kernel-level transparent redirection.

## Alternatives Considered

### Full C++ Implementation
- **Pros:** Native ABI with Windows SDK and WFP headers, zero FFI overhead.
- **Cons:** Higher probability of memory safety bugs (buffer overflows, use-after-free in high-throughput network parsing), complex modern concurrency handling compared to Rust's async ecosystem.
- **Rejected:** Rust provides equivalent native performance with guaranteed memory safety and modern package management.

### Go Implementation
- **Pros:** Fast development speed, rich standard networking library.
- **Cons:** Garbage collection runtime induces memory overhead and unpredictable latency spikes; challenging FFI boundary with Windows kernel drivers and WFP APIs.
- **Rejected:** Unsuitable for low-resource footprint targets and deep Windows kernel-level integration.

### Electron / Web Runtimes
- **Pros:** Fast cross-platform UI development.
- **Cons:** Consumes hundreds of megabytes of RAM and significant CPU, violating the fundamental requirement for a lightweight native utility.
- **Rejected:** Unacceptable memory footprint.

## Consequences
- The core engine compiles to lean native binaries without runtime VM overhead.
- Memory usage is tightly bounded, ensuring stability on resource-constrained hardware.
- Development machines must have a working Rust MSVC toolchain matching `[workspace.package].rust-version` in `Cargo.toml`.
- System-level redirection requires careful FFI boundary isolation and strict verification tests.
