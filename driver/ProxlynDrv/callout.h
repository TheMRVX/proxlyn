/**
 * @file callout.h
 * @brief Proxlyn WFP ALE_CONNECT_REDIRECT Callout Declarations
 *
 * Declares WFP callout registration/teardown helpers and IPv4/IPv6
 * ALE_CONNECT_REDIRECT classify, notify, and flowDelete callbacks for
 * ProxlynDrv.sys.
 *
 * Clean-Room Implementation adhering to Microsoft WDK WFP documentation
 * (fwpsk.h, fwpmk.h) and ADR-0002.
 */

#ifndef PROXLYN_CALLOUT_H
#define PROXLYN_CALLOUT_H

#pragma once

#include "driver.h"

#ifdef __cplusplus
extern "C" {
#endif

/* ========================================================================= */
/* Global Device Context Accessor                                            */
/* ========================================================================= */

/**
 * ProxlynSetGlobalDeviceContext
 *
 * Publishes or clears the active KMDF device context pointer used by WFP
 * classify and flowDelete callbacks running at up to DISPATCH_LEVEL.
 *
 * IRQL: <= DISPATCH_LEVEL (typically called from DriverEntry / Unload at
 *       PASSIVE_LEVEL).
 */
VOID
ProxlynSetGlobalDeviceContext(
    _In_opt_ PDEVICE_CONTEXT devContext
);

/* ========================================================================= */
/* WFP Callout Registration and Teardown                                     */
/* ========================================================================= */

/**
 * ProxlynRegisterCallouts
 *
 * Creates the WFP redirection handle and registers IPv4/IPv6
 * ALE_CONNECT_REDIRECT callouts.
 *
 * IRQL: PASSIVE_LEVEL.
 */
NTSTATUS
ProxlynRegisterCallouts(
    _Inout_ PDEVICE_CONTEXT devContext
);

/**
 * ProxlynUnregisterCallouts
 *
 * Unregisters IPv4/IPv6 ALE_CONNECT_REDIRECT callouts and destroys the WFP
 * redirection handle.
 *
 * IRQL: PASSIVE_LEVEL.
 */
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

/**
 * Non-zero sentinel flow context associated with self-redirected flows at
 * FWPM_LAYER_ALE_FLOW_ESTABLISHED_V4/V6 (zero heap allocation).
 */
#define PROXLYN_TRACKED_FLOW_CONTEXT ((UINT64)0x50786C4E00000001ULL)

/* ========================================================================= */
/* WFP ALE Flow Established Tracking Callouts (IPv4 & IPv6)                  */
/* ========================================================================= */

void NTAPI
ProxlynAleFlowEstablishedClassifyV4(
    _In_ const FWPS_INCOMING_VALUES0* inFixedValues,
    _In_ const FWPS_INCOMING_METADATA_VALUES0* inMetaValues,
    _Inout_opt_ void* layerData,
    _In_opt_ const void* classifyContext,
    _In_ const FWPS_FILTER1* filter,
    _In_ UINT64 flowContext,
    _Inout_ FWPS_CLASSIFY_OUT0* classifyOut
);

void NTAPI
ProxlynAleFlowEstablishedClassifyV6(
    _In_ const FWPS_INCOMING_VALUES0* inFixedValues,
    _In_ const FWPS_INCOMING_METADATA_VALUES0* inMetaValues,
    _Inout_opt_ void* layerData,
    _In_opt_ const void* classifyContext,
    _In_ const FWPS_FILTER1* filter,
    _In_ UINT64 flowContext,
    _Inout_ FWPS_CLASSIFY_OUT0* classifyOut
);

NTSTATUS NTAPI
ProxlynAleFlowEstablishedNotifyV4(
    _In_ FWPS_CALLOUT_NOTIFY_TYPE notifyType,
    _In_ const GUID* filterKey,
    _Inout_ FWPS_FILTER1* filter
);

NTSTATUS NTAPI
ProxlynAleFlowEstablishedNotifyV6(
    _In_ FWPS_CALLOUT_NOTIFY_TYPE notifyType,
    _In_ const GUID* filterKey,
    _Inout_ FWPS_FILTER1* filter
);

void NTAPI
ProxlynAleFlowEstablishedFlowDeleteV4(
    _In_ UINT16 layerId,
    _In_ UINT32 calloutId,
    _In_ UINT64 flowContext
);

void NTAPI
ProxlynAleFlowEstablishedFlowDeleteV6(
    _In_ UINT16 layerId,
    _In_ UINT32 calloutId,
    _In_ UINT64 flowContext
);

#ifdef __cplusplus
}
#endif

#endif /* PROXLYN_CALLOUT_H */
