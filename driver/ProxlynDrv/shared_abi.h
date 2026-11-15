/**
 * @file shared_abi.h
 * @brief Proxlyn Shared Kernel-User ABI Definitions and Redirect Context Structure
 *
 * This header defines the exact binary ABI contract between the Proxlyn KMDF
 * callout driver (ProxlynDrv.sys) and user-mode Proxlyn services (crates/proxlyn-windows).
 *
 * CLEAN-ROOM IMPLEMENTATION:
 * Derived solely from Microsoft Windows Filtering Platform (WFP) public documentation,
 * Winsock specification (mstcpip.h), and RFC standards.
 *
 * Total Size: Exactly 40 bytes.
 * Natural Alignment: 8 bytes.
 */

#ifndef PROXLYN_SHARED_ABI_H
#define PROXLYN_SHARED_ABI_H

#pragma once

#if defined(_KERNEL_MODE) || defined(_NTDDK_)
    /* Kernel-mode compilation: types are provided by ntdef.h / ntddk.h */
#else
    #ifndef _WINDOWS_
        #include <windows.h>
    #endif
#endif

#ifdef __cplusplus
extern "C" {
#endif

/* Ensure C_ASSERT is available for compile-time validation */
#ifndef C_ASSERT
    #define C_ASSERT(predicate) typedef char __C_ASSERT__[(predicate) ? 1 : -1]
#endif

/* Ensure FIELD_OFFSET is available */
#ifndef FIELD_OFFSET
    #define FIELD_OFFSET(type, field) ((LONG)(LONG_PTR)&(((type *)0)->field))
#endif

/* ========================================================================= */
/* Driver Device Identification & Symbolic Links                             */
/* ========================================================================= */

#define PROXLYN_DEVICE_NAME             L"\\Device\\ProxlynDrv"
#define PROXLYN_SYMBOLIC_LINK           L"\\DosDevices\\ProxlynDrv"
#define PROXLYN_USERMODE_DEVICE_PATH    L"\\\\.\\ProxlynDrv"

/**
 * Kernel Pool Tag for Proxlyn allocations: 'NlxP' (0x50786C4E)
 */
#define PROXLYN_POOL_TAG                ((ULONG)'NlxP')

/* ========================================================================= */
/* Address Family Constants                                                  */
/* ========================================================================= */

#define PROXLYN_AF_INET                 ((UINT16)2)   /* IPv4 */
#define PROXLYN_AF_INET6                ((UINT16)23)  /* IPv6 */

/* ========================================================================= */
/* Redirect Context Flags                                                    */
/* ========================================================================= */

#define PROXLYN_REDIRECT_FLAG_NONE       0x0000000000000000ULL
#define PROXLYN_REDIRECT_FLAG_IPV6       0x0000000000000001ULL
#define PROXLYN_REDIRECT_FLAG_UDP        0x0000000000000002ULL
#define PROXLYN_REDIRECT_FLAG_LOOPBACK   0x0000000000000004ULL

/* ========================================================================= */
/* Windows Winsock WFP Redirection IOCTL Codes                               */
/* Defined in Microsoft mstcpip.h (Windows SDK 8.0+)                         */
/* ========================================================================= */

#ifndef SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS
    #define SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS   0x980000DC
#endif

#ifndef SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT
    #define SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT   0x980000DD
#endif

#ifndef SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS
    #define SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS     0x980000DE
#endif

/* ========================================================================= */
/* Proxlyn Control Device IOCTLs (User-Mode <-> Driver Control)              */
/* ========================================================================= */

#ifndef FILE_DEVICE_NETWORK
    #define FILE_DEVICE_NETWORK 0x00000012
#endif

#ifndef METHOD_BUFFERED
    #define METHOD_BUFFERED     0
#endif

#ifndef FILE_ANY_ACCESS
    #define FILE_ANY_ACCESS     0
#endif

#ifndef CTL_CODE
    #define CTL_CODE(DeviceType, Function, Method, Access) ( \
        ((DeviceType) << 16) | ((Access) << 14) | ((Function) << 2) | (Method) \
    )
#endif

/**
 * IOCTL to register the user-mode proxy daemon process ID for redirection exemption.
 * Input: UINT32 (Process ID)
 */
#define IOCTL_PROXLYN_REGISTER_PROXY_PID \
    CTL_CODE(FILE_DEVICE_NETWORK, 0x801, METHOD_BUFFERED, FILE_ANY_ACCESS)

/**
 * IOCTL to configure the local loopback proxy listener port.
 * Input: UINT16 (Local proxy port in host byte order)
 */
#define IOCTL_PROXLYN_SET_PROXY_PORT \
    CTL_CODE(FILE_DEVICE_NETWORK, 0x802, METHOD_BUFFERED, FILE_ANY_ACCESS)

/**
 * IOCTL to retrieve driver statistics.
 * Output: PROXLYN_DRIVER_STATS structure
 */
#define IOCTL_PROXLYN_GET_STATISTICS \
    CTL_CODE(FILE_DEVICE_NETWORK, 0x803, METHOD_BUFFERED, FILE_ANY_ACCESS)

/**
 * Driver runtime statistics returned to user-mode management services.
 */
typedef struct _PROXLYN_DRIVER_STATS {
    UINT64 TotalConnectionsRedirected;
    UINT64 TotalConnectionsBypassed;
    UINT32 ActiveRedirectedFlows;
    UINT32 RegisteredProxyPid;
    UINT16 LocalProxyPortV4;
    UINT16 LocalProxyPortV6;
} PROXLYN_DRIVER_STATS, *PPROXLYN_DRIVER_STATS;

/* ========================================================================= */
/* Shared Redirect Context ABI Layout (40 Bytes, Natural 8-Byte Alignment)   */
/* ========================================================================= */

/**
 * PROXLYN_REDIRECT_CONTEXT
 *
 * Attached by ProxlynDrv to FWPS_CONNECT_REQUEST0::localRedirectContext at
 * FWPM_LAYER_ALE_CONNECT_REDIRECT_V4 and V6.
 * Retrieved by proxlyn-service using SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT.
 *
 * Binary Layout:
 * +---------+-------+--------------------+---------------------------------------+
 * | Offset  | Size  | Field              | Description                           |
 * +---------+-------+--------------------+---------------------------------------+
 * | 0       | 4     | ProcessId          | Originating client Process ID         |
 * | 4       | 2     | DestinationPort    | Original destination port (host order)|
 * | 6       | 2     | AddressFamily      | AF_INET (2) or AF_INET6 (23)          |
 * | 8       | 16    | DestinationIp      | Original destination IP address       |
 * |         |       |                    | IPv4: bytes [0..3], bytes [4..15] = 0 |
 * |         |       |                    | IPv6: network byte order bytes [0..15]|
 * | 24      | 8     | RedirectFlags      | Bitmask of PROXLYN_REDIRECT_FLAG_*    |
 * | 32      | 8     | FlowId             | WFP flow handle / classify flow ID    |
 * +---------+-------+--------------------+---------------------------------------+
 * Total Size: 40 bytes.
 * Alignment: 8 bytes.
 */
typedef struct _PROXLYN_REDIRECT_CONTEXT {
    UINT32 ProcessId;           /* Offset 0,  Size 4: Originating client PID */
    UINT16 DestinationPort;     /* Offset 4,  Size 2: Original destination port */
    UINT16 AddressFamily;       /* Offset 6,  Size 2: AF_INET (2) or AF_INET6 (23) */
    UINT8  DestinationIp[16];   /* Offset 8,  Size 16: IPv4 (4 bytes) or IPv6 (16 bytes) */
    UINT64 RedirectFlags;       /* Offset 24, Size 8: Bitmask of PROXLYN_REDIRECT_FLAG_* */
    UINT64 FlowId;              /* Offset 32, Size 8: WFP flow handle / flow identifier */
} PROXLYN_REDIRECT_CONTEXT, *PPROXLYN_REDIRECT_CONTEXT;

/* ========================================================================= */
/* Compile-Time Static Assertions for Strict ABI Invariance                 */
/* ========================================================================= */

C_ASSERT(sizeof(PROXLYN_REDIRECT_CONTEXT) == 40);
C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, ProcessId) == 0);
C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, DestinationPort) == 4);
C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, AddressFamily) == 6);
C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, DestinationIp) == 8);
C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, RedirectFlags) == 24);
C_ASSERT(FIELD_OFFSET(PROXLYN_REDIRECT_CONTEXT, FlowId) == 32);

#ifdef __cplusplus
}
#endif

#endif /* PROXLYN_SHARED_ABI_H */
