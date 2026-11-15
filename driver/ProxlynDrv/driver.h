/**
 * @file driver.h
 * @brief Proxlyn KMDF Callout Driver Header Definitions
 *
 * This header defines kernel-mode structures, KMDF event callbacks, and WFP callout
 * function signatures for ProxlynDrv.sys.
 *
 * Clean-Room Implementation adhering to Microsoft WDK KMDF and WFP specifications.
 */

#ifndef PROXLYN_DRIVER_H
#define PROXLYN_DRIVER_H

#pragma once

#include <ntddk.h>
#include <wdf.h>
#include <fwpsk.h>
#include <fwpmk.h>
#include <initguid.h>

#include "shared_abi.h"

#ifdef __cplusplus
extern "C" {
#endif

/* ========================================================================= */
/* Callout GUID Definitions                                                  */
/* ========================================================================= */

/**
 * Callout GUID for IPv4 ALE Connect Redirection
 * {B984A96B-FDBD-4FC2-92BB-34F71A1795C1}
 */
DEFINE_GUID(
    PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V4_GUID,
    0xb984a96b, 0xfdbd, 0x4fc2, 0x92, 0xbb, 0x34, 0xf7, 0x1a, 0x17, 0x95, 0xc1
);

/**
 * Callout GUID for IPv6 ALE Connect Redirection
 * {8B5FAE55-6677-4C40-B631-0CF879FA50E8}
 */
DEFINE_GUID(
    PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V6_GUID,
    0x8b5fae55, 0x6677, 0x4c40, 0xb6, 0x31, 0x0c, 0xf8, 0x79, 0xfa, 0x50, 0xe8
);

/* ========================================================================= */
/* Device Context Structure                                                  */
/* ========================================================================= */

/**
 * DEVICE_CONTEXT
 *
 * KMDF device context tracking driver state, WFP redirect handle, registered
 * callout IDs, and active proxy redirection settings.
 */
typedef struct _DEVICE_CONTEXT {
    WDFDEVICE       WdfDevice;
    HANDLE          RedirectHandle;
    UINT32          CalloutIdV4;
    UINT32          CalloutIdV6;
    UINT32          ProxyServicePid;
    UINT16          LocalProxyPortV4;
    UINT16          LocalProxyPortV6;
    volatile LONG   ActiveRedirects;
    volatile LONG64 TotalRedirects;
    volatile LONG64 TotalBypasses;
    WDFSPINLOCK     ConfigLock;
} DEVICE_CONTEXT, *PDEVICE_CONTEXT;

WDF_DECLARE_CONTEXT_TYPE_WITH_NAME(DEVICE_CONTEXT, ProxlynGetDeviceContext)

/* ========================================================================= */
/* Global / Default Configuration Values                                     */
/* ========================================================================= */

#define PROXLYN_DEFAULT_LOCAL_PROXY_PORT_V4  10808
#define PROXLYN_DEFAULT_LOCAL_PROXY_PORT_V6  10808

/* ========================================================================= */
/* Driver Lifecycle and KMDF Callbacks                                       */
/* ========================================================================= */

DRIVER_INITIALIZE DriverEntry;

EVT_WDF_DRIVER_DEVICE_ADD ProxlynEvtDeviceAdd;

EVT_WDF_DRIVER_UNLOAD ProxlynEvtDriverUnload;

EVT_WDF_IO_QUEUE_IO_DEVICE_CONTROL ProxlynEvtIoDeviceControl;

/* ========================================================================= */
/* WFP Callout Registration and Teardown                                     */
/* ========================================================================= */

NTSTATUS
ProxlynRegisterCallouts(
    _Inout_ PDEVICE_CONTEXT devContext
);

NTSTATUS
ProxlynUnregisterCallouts(
    _Inout_ PDEVICE_CONTEXT devContext
);

/* ========================================================================= */
/* WFP ALE Connect Redirect Callout Functions (IPv4 & IPv6)                  */
/* ========================================================================= */

void NTAPI
ProxlynAleConnectRedirectClassifyV4(
    _In_ const FWPS_INCOMING_VALUES0* inFixedValues,
    _In_ const FWPS_INCOMING_METADATA_VALUES0* inMetaValues,
    _Inout_opt_ void* layerData,
    _In_opt_ const void* classifyContext,
    _In_ const FWPS_FILTER1* filter,
    _In_ UINT64 flowContext,
    _Inout_ FWPS_CLASSIFY_OUT0* classifyOut
);

void NTAPI
ProxlynAleConnectRedirectClassifyV6(
    _In_ const FWPS_INCOMING_VALUES0* inFixedValues,
    _In_ const FWPS_INCOMING_METADATA_VALUES0* inMetaValues,
    _Inout_opt_ void* layerData,
    _In_opt_ const void* classifyContext,
    _In_ const FWPS_FILTER1* filter,
    _In_ UINT64 flowContext,
    _Inout_ FWPS_CLASSIFY_OUT0* classifyOut
);

NTSTATUS NTAPI
ProxlynAleConnectRedirectNotifyV4(
    _In_ FWPS_CALLOUT_NOTIFY_TYPE notifyType,
    _In_ const GUID* filterKey,
    _Inout_ FWPS_FILTER1* filter
);

NTSTATUS NTAPI
ProxlynAleConnectRedirectNotifyV6(
    _In_ FWPS_CALLOUT_NOTIFY_TYPE notifyType,
    _In_ const GUID* filterKey,
    _Inout_ FWPS_FILTER1* filter
);

void NTAPI
ProxlynAleConnectRedirectFlowDeleteV4(
    _In_ UINT16 layerId,
    _In_ UINT32 calloutId,
    _In_ UINT64 flowContext
);

void NTAPI
ProxlynAleConnectRedirectFlowDeleteV6(
    _In_ UINT16 layerId,
    _In_ UINT32 calloutId,
    _In_ UINT64 flowContext
);

#ifdef __cplusplus
}
#endif

#endif /* PROXLYN_DRIVER_H */
