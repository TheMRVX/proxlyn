/**
 * @file callout.c
 * @brief Proxlyn WFP ALE_CONNECT_REDIRECT Callout Implementation
 *
 * Implemented from Microsoft WDK Windows Filtering Platform (WFP) public
 * specifications (fwpsk.h / fwpmk.h) and ADR-0002.
 *
 * Transparently redirects outbound TCP connections at
 * FWPM_LAYER_ALE_CONNECT_REDIRECT_V4 and FWPM_LAYER_ALE_CONNECT_REDIRECT_V6
 * to Proxlyn's local loopback proxy listener with multi-tier loop prevention.
 *
 * MEMORY SAFETY, IRQL, AND OWNERSHIP INVARIANTS:
 * - classifyFn and flowDeleteFn may execute at up to DISPATCH_LEVEL.
 * - ConfigLock is a WDFSPINLOCK acquired ONLY to snapshot scalar config
 *   fields (ProxyServicePid, LocalProxyPortV4/V6, RedirectHandle). It is
 *   NEVER held across WFP acquire, pool allocation, or apply calls.
 * - PROXLYN_REDIRECT_CONTEXT (40 bytes, tag 'NlxP') is allocated from
 *   NonPagedPoolNx (ExAllocatePool2 with POOL_FLAG_NON_PAGED on Win10 2004+,
 *   or ExAllocatePoolWithTag fallback on older targets).
 * - Ownership transfers unconditionally to WFP upon calling
 *   FwpsApplyModifiedLayerData0 (void return). NEVER free pContext after
 *   apply; free with ExFreePoolWithTag ONLY on error paths before apply.
 */

#include <ntddk.h>
#include <wdf.h>
#include <fwpsk.h>
#include <fwpmk.h>

/* Emit storage for PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V4/V6_GUID once. */
#include <initguid.h>
#include "callout.h"

/* Global device context pointer published by DriverEntry and cleared on unload. */
static PDEVICE_CONTEXT volatile g_DeviceContext = NULL;

/* ========================================================================= */
/* Internal Helpers                                                          */
/* ========================================================================= */

/**
 * ProxlynAllocateRedirectContext
 *
 * Allocates a 40-byte PROXLYN_REDIRECT_CONTEXT from NonPagedPoolNx.
 *
 * IRQL: <= DISPATCH_LEVEL.
 * Pool: NonPagedPoolNx (non-executable, HVCI-compatible), tag PROXLYN_POOL_TAG.
 * Ownership: Returned buffer belongs to caller until transferred to WFP via
 *            FwpsApplyModifiedLayerData0, or freed on pre-apply error paths.
 */
static PPROXLYN_REDIRECT_CONTEXT
ProxlynAllocateRedirectContext(void)
{
#if defined(NTDDI_VERSION) && defined(NTDDI_WIN10_VB) && (NTDDI_VERSION >= NTDDI_WIN10_VB)
    /* ExAllocatePool2 zero-initializes non-paged, non-executable memory. */
    return (PPROXLYN_REDIRECT_CONTEXT)ExAllocatePool2(
        POOL_FLAG_NON_PAGED,
        sizeof(PROXLYN_REDIRECT_CONTEXT),
        PROXLYN_POOL_TAG
    );
#else
    /* Legacy WDK fallback: NonPagedPoolNx avoids executable pool allocations. */
    return (PPROXLYN_REDIRECT_CONTEXT)ExAllocatePoolWithTag(
        NonPagedPoolNx,
        sizeof(PROXLYN_REDIRECT_CONTEXT),
        PROXLYN_POOL_TAG
    );
#endif
}

/**
 * ProxlynDecrementActiveRedirectsSafe
 *
 * Atomically decrements *activeRedirects without allowing underflow below 0.
 *
 * IRQL: <= DISPATCH_LEVEL.
 */
static VOID
ProxlynDecrementActiveRedirectsSafe(
    _Inout_ volatile LONG* activeRedirects
)
{
    LONG current;
    LONG next;

    for (;;) {
        current = *activeRedirects;
        if (current <= 0) {
            return;
        }
        next = current - 1;
        if (InterlockedCompareExchange(activeRedirects, next, current) == current) {
            return;
        }
    }
}

/* ========================================================================= */
/* Global Device Context Publication                                         */
/* ========================================================================= */

VOID
ProxlynSetGlobalDeviceContext(
    _In_opt_ PDEVICE_CONTEXT devContext
)
{
    InterlockedExchangePointer((PVOID volatile*)&g_DeviceContext, devContext);
}

/* ========================================================================= */
/* WFP Callout Registration & Teardown                                       */
/* ========================================================================= */

/**
 * ProxlynRegisterCallouts
 *
 * Allocates the WFP redirect handle and registers ALE connect redirect
 * callouts for IPv4 and IPv6 layers.
 *
 * IRQL: PASSIVE_LEVEL.
 */
NTSTATUS
ProxlynRegisterCallouts(
    _Inout_ PDEVICE_CONTEXT devContext
)
{
    NTSTATUS status = STATUS_SUCCESS;
    PDEVICE_OBJECT wdmDevice = NULL;
    FWPS_CALLOUT1 calloutV4;
    FWPS_CALLOUT1 calloutV6;
    FWPS_CALLOUT1 flowCalloutV4;
    FWPS_CALLOUT1 flowCalloutV6;

    if (devContext == NULL || devContext->WdfDevice == NULL) {
        return STATUS_INVALID_PARAMETER;
    }

    wdmDevice = WdfDeviceWdmGetDeviceObject(devContext->WdfDevice);
    if (wdmDevice == NULL) {
        return STATUS_INVALID_DEVICE_STATE;
    }

    /* Allocate WFP redirection handle once during initialization. */
    status = FwpsRedirectHandleCreate0(
        &PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V4_GUID,
        0,
        &devContext->RedirectHandle
    );

    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] FwpsRedirectHandleCreate0 failed with status 0x%08X\n", status));
        return status;
    }

    /* Register IPv4 ALE Connect Redirect Callout. */
    /* FwpsFlowAssociateContext0 is unsupported at ALE_CONNECT_REDIRECT_V4, so leave flowDeleteFn NULL. */
    RtlZeroMemory(&calloutV4, sizeof(FWPS_CALLOUT1));
    calloutV4.calloutKey   = PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V4_GUID;
    calloutV4.classifyFn   = ProxlynAleConnectRedirectClassifyV4;
    calloutV4.notifyFn     = ProxlynAleConnectRedirectNotifyV4;
    calloutV4.flowDeleteFn = NULL;

    status = FwpsCalloutRegister1(wdmDevice, &calloutV4, &devContext->CalloutIdV4);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] FwpsCalloutRegister1 (V4) failed with status 0x%08X\n", status));
        FwpsRedirectHandleDestroy0(devContext->RedirectHandle);
        devContext->RedirectHandle = NULL;
        return status;
    }

    /* Register IPv6 ALE Connect Redirect Callout. */
    /* FwpsFlowAssociateContext0 is unsupported at ALE_CONNECT_REDIRECT_V6, so leave flowDeleteFn NULL. */
    RtlZeroMemory(&calloutV6, sizeof(FWPS_CALLOUT1));
    calloutV6.calloutKey   = PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V6_GUID;
    calloutV6.classifyFn   = ProxlynAleConnectRedirectClassifyV6;
    calloutV6.notifyFn     = ProxlynAleConnectRedirectNotifyV6;
    calloutV6.flowDeleteFn = NULL;

    status = FwpsCalloutRegister1(wdmDevice, &calloutV6, &devContext->CalloutIdV6);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] FwpsCalloutRegister1 (V6) failed with status 0x%08X\n", status));
        FwpsCalloutUnregisterById0(devContext->CalloutIdV4);
        devContext->CalloutIdV4 = 0;
        FwpsRedirectHandleDestroy0(devContext->RedirectHandle);
        devContext->RedirectHandle = NULL;
        return status;
    }

    /* Register IPv4 ALE Flow Established tracking callout (supports flowDeleteFn). */
    RtlZeroMemory(&flowCalloutV4, sizeof(FWPS_CALLOUT1));
    flowCalloutV4.calloutKey   = PROXLYN_ALE_FLOW_ESTABLISHED_CALLOUT_V4_GUID;
    flowCalloutV4.classifyFn   = ProxlynAleFlowEstablishedClassifyV4;
    flowCalloutV4.notifyFn     = ProxlynAleFlowEstablishedNotifyV4;
    flowCalloutV4.flowDeleteFn = ProxlynAleFlowEstablishedFlowDeleteV4;

    status = FwpsCalloutRegister1(wdmDevice, &flowCalloutV4, &devContext->FlowCalloutIdV4);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] FwpsCalloutRegister1 (Flow V4) failed with status 0x%08X\n", status));
        FwpsCalloutUnregisterById0(devContext->CalloutIdV6);
        devContext->CalloutIdV6 = 0;
        FwpsCalloutUnregisterById0(devContext->CalloutIdV4);
        devContext->CalloutIdV4 = 0;
        FwpsRedirectHandleDestroy0(devContext->RedirectHandle);
        devContext->RedirectHandle = NULL;
        return status;
    }

    /* Register IPv6 ALE Flow Established tracking callout (supports flowDeleteFn). */
    RtlZeroMemory(&flowCalloutV6, sizeof(FWPS_CALLOUT1));
    flowCalloutV6.calloutKey   = PROXLYN_ALE_FLOW_ESTABLISHED_CALLOUT_V6_GUID;
    flowCalloutV6.classifyFn   = ProxlynAleFlowEstablishedClassifyV6;
    flowCalloutV6.notifyFn     = ProxlynAleFlowEstablishedNotifyV6;
    flowCalloutV6.flowDeleteFn = ProxlynAleFlowEstablishedFlowDeleteV6;

    status = FwpsCalloutRegister1(wdmDevice, &flowCalloutV6, &devContext->FlowCalloutIdV6);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] FwpsCalloutRegister1 (Flow V6) failed with status 0x%08X\n", status));
        FwpsCalloutUnregisterById0(devContext->FlowCalloutIdV4);
        devContext->FlowCalloutIdV4 = 0;
        FwpsCalloutUnregisterById0(devContext->CalloutIdV6);
        devContext->CalloutIdV6 = 0;
        FwpsCalloutUnregisterById0(devContext->CalloutIdV4);
        devContext->CalloutIdV4 = 0;
        FwpsRedirectHandleDestroy0(devContext->RedirectHandle);
        devContext->RedirectHandle = NULL;
        return status;
    }

    KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_INFO_LEVEL,
        "[ProxlynDrv] Callouts registered (Redirect V4=%u V6=%u, Flow V4=%u V6=%u)\n",
        devContext->CalloutIdV4, devContext->CalloutIdV6,
        devContext->FlowCalloutIdV4, devContext->FlowCalloutIdV6));

    return STATUS_SUCCESS;
}

/**
 * ProxlynUnregisterCallouts
 *
 * Unregisters callouts by ID and destroys the redirect handle.
 *
 * IRQL: PASSIVE_LEVEL.
 */
NTSTATUS
ProxlynUnregisterCallouts(
    _Inout_ PDEVICE_CONTEXT devContext
)
{
    NTSTATUS status = STATUS_SUCCESS;
    NTSTATUS firstError = STATUS_SUCCESS;

    if (devContext == NULL) {
        return STATUS_SUCCESS;
    }

    if (devContext->CalloutIdV4 != 0) {
        status = FwpsCalloutUnregisterById0(devContext->CalloutIdV4);
        if (NT_SUCCESS(status)) {
            devContext->CalloutIdV4 = 0;
        } else {
            KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
                "[ProxlynDrv] FwpsCalloutUnregisterById0 (V4 ID: %u) failed with status 0x%08X\n",
                devContext->CalloutIdV4, status));
            if (NT_SUCCESS(firstError)) {
                firstError = status;
            }
        }
    }

    if (devContext->CalloutIdV6 != 0) {
        status = FwpsCalloutUnregisterById0(devContext->CalloutIdV6);
        if (NT_SUCCESS(status)) {
            devContext->CalloutIdV6 = 0;
        } else {
            KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
                "[ProxlynDrv] FwpsCalloutUnregisterById0 (V6 ID: %u) failed with status 0x%08X\n",
                devContext->CalloutIdV6, status));
            if (NT_SUCCESS(firstError)) {
                firstError = status;
            }
        }
    }

    if (devContext->FlowCalloutIdV4 != 0) {
        status = FwpsCalloutUnregisterById0(devContext->FlowCalloutIdV4);
        if (NT_SUCCESS(status)) {
            devContext->FlowCalloutIdV4 = 0;
        } else {
            KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
                "[ProxlynDrv] FwpsCalloutUnregisterById0 (Flow V4 ID: %u) failed with status 0x%08X\n",
                devContext->FlowCalloutIdV4, status));
            if (NT_SUCCESS(firstError)) {
                firstError = status;
            }
        }
    }

    if (devContext->FlowCalloutIdV6 != 0) {
        status = FwpsCalloutUnregisterById0(devContext->FlowCalloutIdV6);
        if (NT_SUCCESS(status)) {
            devContext->FlowCalloutIdV6 = 0;
        } else {
            KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
                "[ProxlynDrv] FwpsCalloutUnregisterById0 (Flow V6 ID: %u) failed with status 0x%08X\n",
                devContext->FlowCalloutIdV6, status));
            if (NT_SUCCESS(firstError)) {
                firstError = status;
            }
        }
    }

    /* Destroy redirect handle only after all four callouts have unregistered cleanly. */
    if (devContext->CalloutIdV4 == 0 && devContext->CalloutIdV6 == 0 &&
        devContext->FlowCalloutIdV4 == 0 && devContext->FlowCalloutIdV6 == 0 &&
        devContext->RedirectHandle != NULL) {
        FwpsRedirectHandleDestroy0(devContext->RedirectHandle);
        devContext->RedirectHandle = NULL;
    }

    return firstError;
}

/* ========================================================================= */
/* WFP Classify Callout Handler - IPv4                                       */
/* ========================================================================= */

/**
 * ProxlynAleConnectRedirectClassifyV4
 *
 * Intercepts outbound IPv4 TCP connections at
 * FWPM_LAYER_ALE_CONNECT_REDIRECT_V4. Rewrites remote destination to loopback
 * (127.0.0.1:LocalProxyPortV4) and attaches original destination metadata in
 * PROXLYN_REDIRECT_CONTEXT.
 *
 * IRQL: <= DISPATCH_LEVEL.
 */
void NTAPI
ProxlynAleConnectRedirectClassifyV4(
    _In_ const FWPS_INCOMING_VALUES0* inFixedValues,
    _In_ const FWPS_INCOMING_METADATA_VALUES0* inMetaValues,
    _Inout_opt_ void* layerData,
    _In_opt_ const void* classifyContext,
    _In_ const FWPS_FILTER1* filter,
    _In_ UINT64 flowContext,
    _Inout_ FWPS_CLASSIFY_OUT0* classifyOut
)
{
    PDEVICE_CONTEXT devContext = g_DeviceContext;
    FWPS_CONNECT_REQUEST0* connectRequest = NULL;
    SOCKADDR_IN* remoteAddr = NULL;
    PPROXLYN_REDIRECT_CONTEXT pContext = NULL;
    UINT64 classifyHandle = 0;
    NTSTATUS status = STATUS_SUCCESS;
    UINT32 originatingPid = 0;
    UINT32 proxyPid = 0;
    UINT16 localPort = 0;
    HANDLE redirectHandle = NULL;
    UINT16 originalPort = 0;
    ULONG originalIp = 0;
    FWPS_CONNECTION_REDIRECT_STATE redirectState;

    UNREFERENCED_PARAMETER(inFixedValues);

    if (classifyOut == NULL) {
        return;
    }

    /* Respect prior callout/filter decisions that revoked action write rights. */
    if ((classifyOut->rights & FWPS_RIGHT_ACTION_WRITE) == 0) {
        return;
    }

    /* Default action: fail-open permit without redirection. */
    classifyOut->actionType = FWP_ACTION_PERMIT;

    if (devContext == NULL || layerData == NULL) {
        return;
    }

    /*
     * SAFETY / IRQL INVARIANT:
     * WdfSpinLockAcquire raises to DISPATCH_LEVEL. Hold ConfigLock solely to
     * snapshot scalar configuration fields; never invoke WFP APIs or pool
     * allocations while holding the lock.
     */
    WdfSpinLockAcquire(devContext->ConfigLock);
    proxyPid       = devContext->ProxyServicePid;
    localPort      = devContext->LocalProxyPortV4;
    redirectHandle = devContext->RedirectHandle;
    WdfSpinLockRelease(devContext->ConfigLock);

    /* Fail-open when user-mode proxy service has not registered PID/port yet. */
    if (proxyPid == 0 || localPort == 0 || redirectHandle == NULL) {
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    /*
     * Fail-open when the watchdog latches bypass (no open service handle,
     * heartbeat timeout, or overload). TryEnterRedirect / OnRedirectComplete
     * must be paired with a companion flow-closure layer (e.g.,
     * FWPM_LAYER_ALE_ENDPOINT_CLOSURE_V4/V6) once added so PendingRedirects
     * never leaks monotonically without a matching completion callback.
     */
    if (ProxlynWatchdogShouldBypass(&devContext->Watchdog)) {
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    connectRequest = (FWPS_CONNECT_REQUEST0*)layerData;

    /* Multi-Tier Loop Prevention - Step 1: Query WFP Redirection State. */
    if (inMetaValues != NULL &&
        FWPS_IS_METADATA_FIELD_PRESENT(inMetaValues, FWPS_METADATA_FIELD_REDIRECT_RECORD_HANDLE) &&
        inMetaValues->redirectRecords != NULL) {
        redirectState = FwpsQueryConnectionRedirectState0(
            inMetaValues->redirectRecords,
            redirectHandle,
            NULL
        );

        if (redirectState == FWPS_CONNECTION_REDIRECTED_BY_SELF ||
            redirectState == FWPS_CONNECTION_PREVIOUSLY_REDIRECTED_BY_SELF) {
            InterlockedIncrement64(&devContext->TotalBypasses);
            return;
        }
    }

    /* Multi-Tier Loop Prevention - Step 2: Process ID Exemption. */
    if (inMetaValues == NULL ||
        !FWPS_IS_METADATA_FIELD_PRESENT(inMetaValues, FWPS_METADATA_FIELD_PROCESS_ID)) {
        /* Fail open when PID metadata is unavailable so proxyPid exemption cannot be bypassed. */
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    originatingPid = (UINT32)inMetaValues->processId;

    /* Exempt system idle/kernel processes (PID <= 4) and Proxlyn's proxy service. */
    if (originatingPid <= 4 || originatingPid == proxyPid) {
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    remoteAddr = (SOCKADDR_IN*)&connectRequest->remoteAddressAndPort;
    if (remoteAddr->sin_family != AF_INET) {
        return;
    }

    originalPort = remoteAddr->sin_port;
    originalIp   = remoteAddr->sin_addr.S_un.S_addr;

    /* Multi-Tier Loop Prevention - Step 3: Exempt IPv4 loopback (127.0.0.0/8). */
    if ((originalIp & 0x000000FFUL) == 0x7FUL) {
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    /* Guard pointers required for WFP writable layer modification. */
    if (classifyContext == NULL || filter == NULL) {
        return;
    }

    /*
     * Allocate 40-byte PROXLYN_REDIRECT_CONTEXT from NonPagedPoolNx BEFORE
     * acquiring the writable layer pointer so OOM cleanly fails open without
     * leaving FwpsAcquireWritableLayerDataPointer0 without a matching
     * FwpsApplyModifiedLayerData0 call.
     */
    pContext = ProxlynAllocateRedirectContext();
    if (pContext == NULL) {
        return;
    }

    status = FwpsAcquireClassifyHandle0((void*)classifyContext, 0, &classifyHandle);
    if (!NT_SUCCESS(status)) {
        ExFreePoolWithTag(pContext, PROXLYN_POOL_TAG);
        return;
    }

    status = FwpsAcquireWritableLayerDataPointer0(
        classifyHandle,
        filter->filterId,
        0,
        (PVOID*)&connectRequest,
        classifyOut
    );

    if (!NT_SUCCESS(status) || connectRequest == NULL) {
        ExFreePoolWithTag(pContext, PROXLYN_POOL_TAG);
        FwpsReleaseClassifyHandle0(classifyHandle);
        return;
    }

    /* Populate exact 40-byte ABI layout defined in shared_abi.h. */
    RtlZeroMemory(pContext, sizeof(PROXLYN_REDIRECT_CONTEXT));
    pContext->ProcessId       = originatingPid;
    pContext->DestinationPort = RtlUshortByteSwap(originalPort); /* Host byte order. */
    pContext->AddressFamily   = PROXLYN_AF_INET;
    /* IPv4 bytes [0..3]; bytes [4..15] remain zeroed by RtlZeroMemory. */
    RtlCopyMemory(pContext->DestinationIp, &originalIp, sizeof(originalIp));
    pContext->RedirectFlags   = PROXLYN_REDIRECT_FLAG_NONE;
    pContext->FlowId          = (inMetaValues != NULL &&
                                 FWPS_IS_METADATA_FIELD_PRESENT(inMetaValues, FWPS_METADATA_FIELD_FLOW_HANDLE))
                                    ? inMetaValues->flowHandle
                                    : flowContext;

    /* Rewrite remote destination to 127.0.0.1:localPort on the writable request. */
    remoteAddr = (SOCKADDR_IN*)&connectRequest->remoteAddressAndPort;
    RtlZeroMemory(remoteAddr, sizeof(SOCKADDR_IN));
    remoteAddr->sin_family           = AF_INET;
    remoteAddr->sin_port             = RtlUshortByteSwap(localPort);
    remoteAddr->sin_addr.S_un.S_addr = RtlUlongByteSwap(INADDR_LOOPBACK);

    /* Assign redirection targets and attach the context buffer. */
    connectRequest->localRedirectTargetPID   = proxyPid;
    connectRequest->localRedirectHandle      = redirectHandle;
    connectRequest->localRedirectContext     = pContext;
    connectRequest->localRedirectContextSize = sizeof(PROXLYN_REDIRECT_CONTEXT);

    /*
     * CRITICAL MEMORY OWNERSHIP INVARIANT (ADR-0002):
     * FwpsApplyModifiedLayerData0 returns void and transfers unconditional
     * ownership of pContext to WFP. WFP exposes it to user-mode via
     * SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT and frees it when the flow ends.
     * DO NOT call ExFreePoolWithTag(pContext, ...) after this call.
     */
    FwpsApplyModifiedLayerData0(classifyHandle, (PVOID)connectRequest, 0);
    FwpsReleaseClassifyHandle0(classifyHandle);

    classifyOut->actionType = FWP_ACTION_PERMIT;
    if ((filter->flags & FWPS_FILTER_FLAG_CLEAR_ACTION_RIGHT) != 0) {
        classifyOut->rights &= ~FWPS_RIGHT_ACTION_WRITE;
    }

    /*
     * ActiveRedirects is intentionally not incremented here because
     * FwpsFlowAssociateContext0 is unsupported at ALE_CONNECT_REDIRECT_V4;
     * flow-closure tracking requires a companion ALE_ENDPOINT_CLOSURE_V4/V6 layer.
     */
    InterlockedIncrement64(&devContext->TotalRedirects);
}

/* ========================================================================= */
/* WFP Classify Callout Handler - IPv6                                       */
/* ========================================================================= */

/**
 * ProxlynAleConnectRedirectClassifyV6
 *
 * Intercepts outbound IPv6 TCP connections at
 * FWPM_LAYER_ALE_CONNECT_REDIRECT_V6. Rewrites remote destination to loopback
 * ([::1]:LocalProxyPortV6) and attaches original destination metadata in
 * PROXLYN_REDIRECT_CONTEXT.
 *
 * IRQL: <= DISPATCH_LEVEL.
 */
void NTAPI
ProxlynAleConnectRedirectClassifyV6(
    _In_ const FWPS_INCOMING_VALUES0* inFixedValues,
    _In_ const FWPS_INCOMING_METADATA_VALUES0* inMetaValues,
    _Inout_opt_ void* layerData,
    _In_opt_ const void* classifyContext,
    _In_ const FWPS_FILTER1* filter,
    _In_ UINT64 flowContext,
    _Inout_ FWPS_CLASSIFY_OUT0* classifyOut
)
{
    PDEVICE_CONTEXT devContext = g_DeviceContext;
    FWPS_CONNECT_REQUEST0* connectRequest = NULL;
    SOCKADDR_IN6* remoteAddr6 = NULL;
    PPROXLYN_REDIRECT_CONTEXT pContext = NULL;
    UINT64 classifyHandle = 0;
    NTSTATUS status = STATUS_SUCCESS;
    UINT32 originatingPid = 0;
    UINT32 proxyPid = 0;
    UINT16 localPort = 0;
    HANDLE redirectHandle = NULL;
    UINT16 originalPort = 0;
    IN6_ADDR originalIp6;
    FWPS_CONNECTION_REDIRECT_STATE redirectState;

    UNREFERENCED_PARAMETER(inFixedValues);

    if (classifyOut == NULL) {
        return;
    }

    /* Respect prior callout/filter decisions that revoked action write rights. */
    if ((classifyOut->rights & FWPS_RIGHT_ACTION_WRITE) == 0) {
        return;
    }

    /* Default action: fail-open permit without redirection. */
    classifyOut->actionType = FWP_ACTION_PERMIT;

    if (devContext == NULL || layerData == NULL) {
        return;
    }

    /*
     * SAFETY / IRQL INVARIANT:
     * Snapshot scalar config fields under ConfigLock only. Release before
     * calling WFP APIs or allocating from NonPagedPoolNx.
     */
    WdfSpinLockAcquire(devContext->ConfigLock);
    proxyPid       = devContext->ProxyServicePid;
    localPort      = devContext->LocalProxyPortV6;
    redirectHandle = devContext->RedirectHandle;
    WdfSpinLockRelease(devContext->ConfigLock);

    /* Fail-open when user-mode proxy service has not registered PID/port yet. */
    if (proxyPid == 0 || localPort == 0 || redirectHandle == NULL) {
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    /*
     * Fail-open when the watchdog latches bypass (no open service handle,
     * heartbeat timeout, or overload). TryEnterRedirect / OnRedirectComplete
     * must be paired with a companion flow-closure layer (e.g.,
     * FWPM_LAYER_ALE_ENDPOINT_CLOSURE_V4/V6) once added so PendingRedirects
     * never leaks monotonically without a matching completion callback.
     */
    if (ProxlynWatchdogShouldBypass(&devContext->Watchdog)) {
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    connectRequest = (FWPS_CONNECT_REQUEST0*)layerData;

    /* Multi-Tier Loop Prevention - Step 1: Query WFP Redirection State. */
    if (inMetaValues != NULL &&
        FWPS_IS_METADATA_FIELD_PRESENT(inMetaValues, FWPS_METADATA_FIELD_REDIRECT_RECORD_HANDLE) &&
        inMetaValues->redirectRecords != NULL) {
        redirectState = FwpsQueryConnectionRedirectState0(
            inMetaValues->redirectRecords,
            redirectHandle,
            NULL
        );

        if (redirectState == FWPS_CONNECTION_REDIRECTED_BY_SELF ||
            redirectState == FWPS_CONNECTION_PREVIOUSLY_REDIRECTED_BY_SELF) {
            InterlockedIncrement64(&devContext->TotalBypasses);
            return;
        }
    }

    /* Multi-Tier Loop Prevention - Step 2: Process ID Exemption. */
    if (inMetaValues == NULL ||
        !FWPS_IS_METADATA_FIELD_PRESENT(inMetaValues, FWPS_METADATA_FIELD_PROCESS_ID)) {
        /* Fail open when PID metadata is unavailable so proxyPid exemption cannot be bypassed. */
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    originatingPid = (UINT32)inMetaValues->processId;

    if (originatingPid <= 4 || originatingPid == proxyPid) {
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    remoteAddr6 = (SOCKADDR_IN6*)&connectRequest->remoteAddressAndPort;
    if (remoteAddr6->sin6_family != AF_INET6) {
        return;
    }

    originalPort = remoteAddr6->sin6_port;
    RtlCopyMemory(&originalIp6, &remoteAddr6->sin6_addr, sizeof(IN6_ADDR));

    /* Multi-Tier Loop Prevention - Step 3: Exempt IPv6 loopback (::1) and v4-mapped 127.0.0.0/8. */
    if (IN6_IS_ADDR_LOOPBACK(&originalIp6) ||
        (IN6_IS_ADDR_V4MAPPED(&originalIp6) && originalIp6.u.Byte[12] == 0x7F)) {
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    /* Guard pointers required for WFP writable layer modification. */
    if (classifyContext == NULL || filter == NULL) {
        return;
    }

    /*
     * Allocate 40-byte PROXLYN_REDIRECT_CONTEXT from NonPagedPoolNx BEFORE
     * acquiring the writable layer pointer so OOM cleanly fails open without
     * leaving FwpsAcquireWritableLayerDataPointer0 without a matching
     * FwpsApplyModifiedLayerData0 call.
     */
    pContext = ProxlynAllocateRedirectContext();
    if (pContext == NULL) {
        return;
    }

    status = FwpsAcquireClassifyHandle0((void*)classifyContext, 0, &classifyHandle);
    if (!NT_SUCCESS(status)) {
        ExFreePoolWithTag(pContext, PROXLYN_POOL_TAG);
        return;
    }

    status = FwpsAcquireWritableLayerDataPointer0(
        classifyHandle,
        filter->filterId,
        0,
        (PVOID*)&connectRequest,
        classifyOut
    );

    if (!NT_SUCCESS(status) || connectRequest == NULL) {
        ExFreePoolWithTag(pContext, PROXLYN_POOL_TAG);
        FwpsReleaseClassifyHandle0(classifyHandle);
        return;
    }

    /* Populate exact 40-byte ABI layout defined in shared_abi.h. */
    RtlZeroMemory(pContext, sizeof(PROXLYN_REDIRECT_CONTEXT));
    pContext->ProcessId       = originatingPid;
    pContext->DestinationPort = RtlUshortByteSwap(originalPort); /* Host byte order. */
    pContext->AddressFamily   = PROXLYN_AF_INET6;
    RtlCopyMemory(pContext->DestinationIp, &originalIp6, sizeof(originalIp6));
    pContext->RedirectFlags   = PROXLYN_REDIRECT_FLAG_IPV6;
    pContext->FlowId          = (inMetaValues != NULL &&
                                 FWPS_IS_METADATA_FIELD_PRESENT(inMetaValues, FWPS_METADATA_FIELD_FLOW_HANDLE))
                                    ? inMetaValues->flowHandle
                                    : flowContext;

    /* Rewrite remote destination to [::1]:localPort on the writable request. */
    remoteAddr6 = (SOCKADDR_IN6*)&connectRequest->remoteAddressAndPort;
    RtlZeroMemory(remoteAddr6, sizeof(SOCKADDR_IN6));
    remoteAddr6->sin6_family         = AF_INET6;
    remoteAddr6->sin6_port           = RtlUshortByteSwap(localPort);
    remoteAddr6->sin6_addr.u.Byte[15] = 1; /* ::1 */

    connectRequest->localRedirectTargetPID   = proxyPid;
    connectRequest->localRedirectHandle      = redirectHandle;
    connectRequest->localRedirectContext     = pContext;
    connectRequest->localRedirectContextSize = sizeof(PROXLYN_REDIRECT_CONTEXT);

    /*
     * CRITICAL MEMORY OWNERSHIP INVARIANT (ADR-0002):
     * FwpsApplyModifiedLayerData0 transfers unconditional ownership of
     * pContext to WFP. DO NOT call ExFreePoolWithTag(pContext, ...) after
     * this call.
     */
    FwpsApplyModifiedLayerData0(classifyHandle, (PVOID)connectRequest, 0);
    FwpsReleaseClassifyHandle0(classifyHandle);

    classifyOut->actionType = FWP_ACTION_PERMIT;
    if ((filter->flags & FWPS_FILTER_FLAG_CLEAR_ACTION_RIGHT) != 0) {
        classifyOut->rights &= ~FWPS_RIGHT_ACTION_WRITE;
    }

    /*
     * ActiveRedirects is intentionally not incremented here because
     * FwpsFlowAssociateContext0 is unsupported at ALE_CONNECT_REDIRECT_V6;
     * flow-closure tracking requires a companion ALE_ENDPOINT_CLOSURE_V4/V6 layer.
     */
    InterlockedIncrement64(&devContext->TotalRedirects);
}

/* ========================================================================= */
/* WFP Notify and FlowDelete Callback Handlers                               */
/* ========================================================================= */

NTSTATUS NTAPI
ProxlynAleConnectRedirectNotifyV4(
    _In_ FWPS_CALLOUT_NOTIFY_TYPE notifyType,
    _In_ const GUID* filterKey,
    _Inout_ FWPS_FILTER1* filter
)
{
    UNREFERENCED_PARAMETER(notifyType);
    UNREFERENCED_PARAMETER(filterKey);
    UNREFERENCED_PARAMETER(filter);
    return STATUS_SUCCESS;
}

NTSTATUS NTAPI
ProxlynAleConnectRedirectNotifyV6(
    _In_ FWPS_CALLOUT_NOTIFY_TYPE notifyType,
    _In_ const GUID* filterKey,
    _Inout_ FWPS_FILTER1* filter
)
{
    UNREFERENCED_PARAMETER(notifyType);
    UNREFERENCED_PARAMETER(filterKey);
    UNREFERENCED_PARAMETER(filter);
    return STATUS_SUCCESS;
}

/* ========================================================================= */
/* WFP ALE Flow Established Tracking Callouts (Flow-Closure Accounting)      */
/* ========================================================================= */

/**
 * ProxlynTrackFlowEstablishedCommon
 *
 * Observational helper invoked at FWPM_LAYER_ALE_FLOW_ESTABLISHED_V4/V6.
 * Associates the non-zero sentinel PROXLYN_TRACKED_FLOW_CONTEXT with flows
 * previously redirected by Proxlyn so flowDeleteFn pairs
 * ProxlynWatchdogTryEnterRedirect / ProxlynWatchdogOnRedirectComplete and
 * ActiveRedirects with zero heap allocations.
 *
 * IRQL: <= DISPATCH_LEVEL.
 */
static VOID
ProxlynTrackFlowEstablishedCommon(
    _In_ const FWPS_INCOMING_VALUES0* inFixedValues,
    _In_ const FWPS_INCOMING_METADATA_VALUES0* inMetaValues,
    _In_ const FWPS_FILTER1* filter,
    _In_ UINT64 flowContext,
    _Inout_ FWPS_CLASSIFY_OUT0* classifyOut
)
{
    PDEVICE_CONTEXT devContext = g_DeviceContext;
    HANDLE redirectHandle = NULL;
    FWPS_CONNECTION_REDIRECT_STATE redirectState;
    NTSTATUS status;

    if (classifyOut == NULL) {
        return;
    }

    /* Always permit; this callout performs flow-lifecycle accounting only. */
    if ((classifyOut->rights & FWPS_RIGHT_ACTION_WRITE) != 0) {
        classifyOut->actionType = FWP_ACTION_PERMIT;
    }

    if (devContext == NULL || inFixedValues == NULL || inMetaValues == NULL || filter == NULL) {
        return;
    }

    if (flowContext != 0) {
        return;
    }

    if (!FWPS_IS_METADATA_FIELD_PRESENT(inMetaValues, FWPS_METADATA_FIELD_REDIRECT_RECORD_HANDLE) ||
        !FWPS_IS_METADATA_FIELD_PRESENT(inMetaValues, FWPS_METADATA_FIELD_FLOW_HANDLE)) {
        return;
    }

    WdfSpinLockAcquire(devContext->ConfigLock);
    redirectHandle = devContext->RedirectHandle;
    WdfSpinLockRelease(devContext->ConfigLock);

    if (redirectHandle == NULL) {
        return;
    }

    redirectState = FwpsQueryConnectionRedirectState0(
        inMetaValues->redirectRecords,
        redirectHandle,
        NULL
    );

    if (redirectState != FWPS_CONNECTION_REDIRECTED_BY_SELF) {
        return;
    }

    if (!ProxlynWatchdogTryEnterRedirect(&devContext->Watchdog)) {
        return;
    }

    status = FwpsFlowAssociateContext0(
        inMetaValues->flowHandle,
        inFixedValues->layerId,
        filter->action.calloutId,
        PROXLYN_TRACKED_FLOW_CONTEXT
    );

    if (!NT_SUCCESS(status)) {
        ProxlynWatchdogOnRedirectComplete(&devContext->Watchdog);
        return;
    }

    InterlockedIncrement(&devContext->ActiveRedirects);
}

void NTAPI
ProxlynAleFlowEstablishedClassifyV4(
    _In_ const FWPS_INCOMING_VALUES0* inFixedValues,
    _In_ const FWPS_INCOMING_METADATA_VALUES0* inMetaValues,
    _Inout_opt_ void* layerData,
    _In_opt_ const void* classifyContext,
    _In_ const FWPS_FILTER1* filter,
    _In_ UINT64 flowContext,
    _Inout_ FWPS_CLASSIFY_OUT0* classifyOut
)
{
    UNREFERENCED_PARAMETER(layerData);
    UNREFERENCED_PARAMETER(classifyContext);
    ProxlynTrackFlowEstablishedCommon(
        inFixedValues,
        inMetaValues,
        filter,
        flowContext,
        classifyOut
    );
}

void NTAPI
ProxlynAleFlowEstablishedClassifyV6(
    _In_ const FWPS_INCOMING_VALUES0* inFixedValues,
    _In_ const FWPS_INCOMING_METADATA_VALUES0* inMetaValues,
    _Inout_opt_ void* layerData,
    _In_opt_ const void* classifyContext,
    _In_ const FWPS_FILTER1* filter,
    _In_ UINT64 flowContext,
    _Inout_ FWPS_CLASSIFY_OUT0* classifyOut
)
{
    UNREFERENCED_PARAMETER(layerData);
    UNREFERENCED_PARAMETER(classifyContext);
    ProxlynTrackFlowEstablishedCommon(
        inFixedValues,
        inMetaValues,
        filter,
        flowContext,
        classifyOut
    );
}

NTSTATUS NTAPI
ProxlynAleFlowEstablishedNotifyV4(
    _In_ FWPS_CALLOUT_NOTIFY_TYPE notifyType,
    _In_ const GUID* filterKey,
    _Inout_ FWPS_FILTER1* filter
)
{
    UNREFERENCED_PARAMETER(notifyType);
    UNREFERENCED_PARAMETER(filterKey);
    UNREFERENCED_PARAMETER(filter);
    return STATUS_SUCCESS;
}

NTSTATUS NTAPI
ProxlynAleFlowEstablishedNotifyV6(
    _In_ FWPS_CALLOUT_NOTIFY_TYPE notifyType,
    _In_ const GUID* filterKey,
    _Inout_ FWPS_FILTER1* filter
)
{
    UNREFERENCED_PARAMETER(notifyType);
    UNREFERENCED_PARAMETER(filterKey);
    UNREFERENCED_PARAMETER(filter);
    return STATUS_SUCCESS;
}

void NTAPI
ProxlynAleFlowEstablishedFlowDeleteV4(
    _In_ UINT16 layerId,
    _In_ UINT32 calloutId,
    _In_ UINT64 flowContext
)
{
    PDEVICE_CONTEXT devContext = g_DeviceContext;
    UNREFERENCED_PARAMETER(layerId);
    UNREFERENCED_PARAMETER(calloutId);

    if (devContext != NULL && flowContext == PROXLYN_TRACKED_FLOW_CONTEXT) {
        ProxlynWatchdogOnRedirectComplete(&devContext->Watchdog);
        ProxlynDecrementActiveRedirectsSafe(&devContext->ActiveRedirects);
    }
}

void NTAPI
ProxlynAleFlowEstablishedFlowDeleteV6(
    _In_ UINT16 layerId,
    _In_ UINT32 calloutId,
    _In_ UINT64 flowContext
)
{
    PDEVICE_CONTEXT devContext = g_DeviceContext;
    UNREFERENCED_PARAMETER(layerId);
    UNREFERENCED_PARAMETER(calloutId);

    if (devContext != NULL && flowContext == PROXLYN_TRACKED_FLOW_CONTEXT) {
        ProxlynWatchdogOnRedirectComplete(&devContext->Watchdog);
        ProxlynDecrementActiveRedirectsSafe(&devContext->ActiveRedirects);
    }
}
