# ADR-0002: Windows Filtering Platform Interception, Original Destination Recovery, and Loop Prevention

## Status
Accepted

## Date
2026-10-28

## Context
Proxlyn requires an application-level network interception mechanism on Windows to route outbound socket connections according to configured proxy rules.

Investigation of Proxifier via REA revealed that it relies on a WHQL-certified kernel callout driver (`ProxifierDrv.sys`) hooking `FWPS_LAYER_ALE_CONNECT_REDIRECT_V4` and `_V6` via `fwpkclnt.sys`.

However, developing and deploying a third-party kernel-mode driver introduces significant engineering overhead:
1. Requires Microsoft WHQL attestation signing and Extended Validation (EV) hardware code-signing certificates.
2. Kernel code bugs result in Windows Blue Screen of Death (BSOD) system crashes.
3. Local development and automated GitHub Actions testing cannot install unsigned kernel drivers without test-signing mode.

On modern Windows (Windows 10 version 1809+, Windows 11), the Base Filtering Engine (BFE) provides **User-Mode WFP Connection Redirection** (`FWP_ACTION_REDIRECT`), enabling user-mode services with administrative rights to redirect connections to a local proxy listener without custom kernel drivers.

Additionally, two core challenges must be resolved:
1. **Original Destination Recovery:** When WFP redirects a socket to a local proxy listener (e.g., `127.0.0.1:local_port`), the local listener sees the connection as originating from and destined to loopback. The original target address must be recovered to make routing decisions.
2. **Recursive Redirection Loops:** When the proxy router or an upstream proxy process makes an outbound connection, that connection must not be intercepted and redirected into itself.

## Decision
1. **User-Mode WFP Redirection:** Proxlyn will adopt user-mode WFP ALE redirection (`FWP_ACTION_REDIRECT`) on the `FWPM_LAYER_ALE_CONNECT_REDIRECT_V4` and `FWPM_LAYER_ALE_CONNECT_REDIRECT_V6` layers, avoiding premature kernel-mode driver development.
2. **Original Destination Recovery via Winsock IOCTL:** The Proxlyn local routing listener will query the accepted socket using `WSAIoctl` with `SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS` to retrieve the original destination address and port.
3. **Loop Prevention via PID Exemption:** Proxlyn will programmatically exclude its own process ID (`std::process::id()`) and configured upstream proxy process IDs from WFP redirect filter conditions using `FWPM_CONDITION_ALE_APP_ID` and process identifier filters.

## Consequences
### Positive
- Zero kernel driver installation or WHQL driver signing hurdles.
- Development and CI testing can run safely in standard user environments without BSOD risk.
- Native, high-performance packet interception built into Windows networking.
- Original destination IP and port are reliably recovered per Microsoft specification.

### Negative / Trade-offs
- Setting up WFP filters requires administrative privileges (`Run as Administrator` or a background Windows Service).
- Raw packet-level tampering (outside TCP/UDP flow redirection) is restricted compared to kernel callout drivers.
