# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Reverse-engineering research suite utilizing REA MCP and GNU objdump to analyze Proxifier PE binaries, WFP callout driver, and XML profiles (#13).
- Architecture Decision Records `ADR-0002` (WFP interception, destination recovery, and loop prevention) and `ADR-0003` (CLI and config credential protection).
- Command-line diagnostic tool `proxlyn-cli test-proxy` for verifying upstream proxy connectivity and measuring handshake latency (#6).
- Deterministic in-process mock SOCKS5 integration test suite covering IPv4/domain connect, auth success/failure, and server error replies (#5).
- RFC 1928 SOCKS5 client with method negotiation, RFC 1929 username/password subnegotiation, and CONNECT request framing (`Socks5Client`) (#4).
- Core proxy protocol abstractions (`ProxyClient`, `ProxyConfig`, `ProxyAuth`), target address parsing (`TargetAddr`), and error types (`ProxyError`) (#3).
- Minimal Rust workspace containing `proxlyn-core` and `proxlyn-cli` with low-resource compilation profiles (#2).
- Repository governance, engineering strategy, and CI/CD quality gates.
- Persistent agent guidelines in `AGENTS.md`.
- Architecture Decision Record `ADR-0001` establishing the native Rust and Win32 architecture.
- GitHub issue templates, pull request template, and Dependabot configuration.

### Security
- Added secure proxy password fallback via `PROXLYN_PROXY_PASSWORD` environment variable and security warnings when credentials are provided as command-line arguments (#12).
