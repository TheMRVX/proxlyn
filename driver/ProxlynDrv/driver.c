/**
 * @file driver.c
 * @brief Proxlyn KMDF Callout Driver Implementation
 *
 * Clean-Room Implementation adhering strictly to Microsoft WDK KMDF,
 * Windows Filtering Platform (WFP), and ADR-0002 specifications.
 *
 * Provides transparent TCP/UDP connection redirection at FWPM_LAYER_ALE_CONNECT_REDIRECT_V4
 * and FWPM_LAYER_ALE_CONNECT_REDIRECT_V6 to Proxlyn's local proxy service.
 *
 * MEMORY SAFETY & INVARIANTS:
 * - Redirect context memory allocated with ExAllocatePoolWithTag(NonPagedPoolNx, ..., 'NlxP')
 * - Ownership transfers to WFP upon FwpsApplyModifiedLayerData0 (NO double-free).
 * - Multi-tier loop prevention via FwpsQueryConnectionRedirectState0 and PID exemption.
 */

#include "driver.h"

/* Global device context pointer for fast access during high-throughput classification */
static PDEVICE_CONTEXT g_DeviceContext = NULL;

/* ========================================================================= */
/* DriverEntry & Unload Lifecycle Handlers                                   */
/* ========================================================================= */

/**
 * DriverEntry
 *
 * Initializes the KMDF driver object, creates the non-PnP control device,
 * sets up the default I/O request queue, and registers WFP redirection callouts.
 */
NTSTATUS
DriverEntry(
    _In_ PDRIVER_OBJECT DriverObject,
    _In_ PUNICODE_STRING RegistryPath
)
{
    NTSTATUS status = STATUS_SUCCESS;
    WDF_DRIVER_CONFIG driverConfig;
    WDFDRIVER driver = NULL;
    PWDFDEVICE_INIT pDeviceInit = NULL;
    WDF_OBJECT_ATTRIBUTES deviceAttributes;
    WDFDEVICE controlDevice = NULL;
    WDF_IO_QUEUE_CONFIG queueConfig;
    PDEVICE_CONTEXT devContext = NULL;
    DECLARE_CONST_UNICODE_STRING(ntDeviceName, PROXLYN_DEVICE_NAME);
    DECLARE_CONST_UNICODE_STRING(symbolicLinkName, PROXLYN_SYMBOLIC_LINK);

    KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_INFO_LEVEL,
        "[ProxlynDrv] DriverEntry: initializing KMDF driver\n"));

    /* Initialize KMDF driver configuration */
    WDF_DRIVER_CONFIG_INIT(&driverConfig, ProxlynEvtDeviceAdd);
    driverConfig.DriverInitFlags = WdfDriverInitNonPnpDriver;
    driverConfig.EvtDriverUnload = ProxlynEvtDriverUnload;

    status = WdfDriverCreate(
        DriverObject,
        RegistryPath,
        WDF_NO_OBJECT_ATTRIBUTES,
        &driverConfig,
        &driver
    );

    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] DriverEntry: WdfDriverCreate failed with status 0x%08X\n", status));
        return status;
    }

    /* Allocate control device init structure (accessible to SYSTEM and Administrators) */
    pDeviceInit = WdfControlDeviceInitAllocate(driver, &SDDL_DEVOBJ_SYS_ALL_ADM_ALL);
    if (pDeviceInit == NULL) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] DriverEntry: WdfControlDeviceInitAllocate failed\n"));
        return STATUS_INSUFFICIENT_RESOURCES;
    }

    /* Assign NT device name: \Device\ProxlynDrv */
    status = WdfDeviceInitAssignName(pDeviceInit, &ntDeviceName);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] DriverEntry: WdfDeviceInitAssignName failed with status 0x%08X\n", status));
        WdfDeviceInitFree(pDeviceInit);
        return status;
    }

    /* Initialize device context attributes */
    WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&deviceAttributes, DEVICE_CONTEXT);

    /* Create the KMDF control device object */
    status = WdfDeviceCreate(&pDeviceInit, &deviceAttributes, &controlDevice);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] DriverEntry: WdfDeviceCreate failed with status 0x%08X\n", status));
        WdfDeviceInitFree(pDeviceInit);
        return status;
    }

    /* Create user-mode accessible symbolic link: \DosDevices\ProxlynDrv */
    status = WdfDeviceCreateSymbolicLink(controlDevice, &symbolicLinkName);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] DriverEntry: WdfDeviceCreateSymbolicLink failed with status 0x%08X\n", status));
        return status;
    }

    /* Initialize default sequential I/O queue for IOCTL processing */
    WDF_IO_QUEUE_CONFIG_INIT_DEFAULT_QUEUE(&queueConfig, WdfIoQueueDispatchSequential);
    queueConfig.EvtIoDeviceControl = ProxlynEvtIoDeviceControl;

    status = WdfIoQueueCreate(
        controlDevice,
        &queueConfig,
        WDF_NO_OBJECT_ATTRIBUTES,
        WDF_NO_HANDLE
    );

    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] DriverEntry: WdfIoQueueCreate failed with status 0x%08X\n", status));
        return status;
    }

    /* Retrieve and initialize device context */
    devContext = ProxlynGetDeviceContext(controlDevice);
    RtlZeroMemory(devContext, sizeof(DEVICE_CONTEXT));

    devContext->WdfDevice = controlDevice;
    devContext->LocalProxyPortV4 = PROXLYN_DEFAULT_LOCAL_PROXY_PORT_V4;
    devContext->LocalProxyPortV6 = PROXLYN_DEFAULT_LOCAL_PROXY_PORT_V6;
    devContext->ProxyServicePid = 0;
    devContext->ActiveRedirects = 0;
    devContext->TotalRedirects = 0;
    devContext->TotalBypasses = 0;

    status = WdfSpinLockCreate(WDF_NO_OBJECT_ATTRIBUTES, &devContext->ConfigLock);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] DriverEntry: WdfSpinLockCreate failed with status 0x%08X\n", status));
        return status;
    }

    /* Register WFP redirection callouts */
    status = ProxlynRegisterCallouts(devContext);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] DriverEntry: ProxlynRegisterCallouts failed with status 0x%08X\n", status));
        return status;
    }

    /* Finish control device initialization and publish global pointer */
    WdfControlDeviceFinishInitializing(controlDevice);
    g_DeviceContext = devContext;

    KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_INFO_LEVEL,
        "[ProxlynDrv] DriverEntry: successfully initialized ProxlynDrv.sys\n"));

    return STATUS_SUCCESS;
}

/**
 * ProxlynEvtDeviceAdd
 *
 * KMDF DeviceAdd callback. For non-PnP software drivers, this is not typically
 * called by PnP manager, but provided for framework conformance.
 */
NTSTATUS
ProxlynEvtDeviceAdd(
    _In_ WDFDRIVER Driver,
    _Inout_ PWDFDEVICE_INIT DeviceInit
)
{
    UNREFERENCED_PARAMETER(Driver);
    UNREFERENCED_PARAMETER(DeviceInit);
    return STATUS_SUCCESS;
}

/**
 * ProxlynEvtDriverUnload
 *
 * KMDF driver unload callback. Teardown WFP callouts and destroy redirect handle.
 */
VOID
ProxlynEvtDriverUnload(
    _In_ WDFDRIVER Driver
)
{
    UNREFERENCED_PARAMETER(Driver);

    KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_INFO_LEVEL,
        "[ProxlynDrv] ProxlynEvtDriverUnload: unloading driver\n"));

    if (g_DeviceContext != NULL) {
        ProxlynUnregisterCallouts(g_DeviceContext);
        g_DeviceContext = NULL;
    }

    KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_INFO_LEVEL,
        "[ProxlynDrv] ProxlynEvtDriverUnload: teardown complete\n"));
}

/* ========================================================================= */
/* I/O Control Dispatch Handler                                              */
/* ========================================================================= */

/**
 * ProxlynEvtIoDeviceControl
 *
 * Processes IOCTL requests from the user-mode Proxlyn service.
 */
VOID
ProxlynEvtIoDeviceControl(
    _In_ WDFQUEUE Queue,
    _In_ WDFREQUEST Request,
    _In_ size_t OutputBufferLength,
    _In_ size_t InputBufferLength,
    _In_ ULONG IoControlCode
)
{
    NTSTATUS status = STATUS_SUCCESS;
    size_t bytesReturned = 0;
    WDFDEVICE device = WdfIoQueueGetDevice(Queue);
    PDEVICE_CONTEXT devContext = ProxlynGetDeviceContext(device);

    UNREFERENCED_PARAMETER(OutputBufferLength);
    UNREFERENCED_PARAMETER(InputBufferLength);

    switch (IoControlCode) {

    case IOCTL_PROXLYN_REGISTER_PROXY_PID: {
        UINT32* pPid = NULL;
        status = WdfRequestRetrieveInputBuffer(
            Request,
            sizeof(UINT32),
            (PVOID*)&pPid,
            NULL
        );

        if (NT_SUCCESS(status) && pPid != NULL) {
            WdfSpinLockAcquire(devContext->ConfigLock);
            devContext->ProxyServicePid = *pPid;
            WdfSpinLockRelease(devContext->ConfigLock);

            KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_INFO_LEVEL,
                "[ProxlynDrv] Registered proxy service PID: %u\n", *pPid));
        }
        break;
    }

    case IOCTL_PROXLYN_SET_PROXY_PORT: {
        UINT16* pPort = NULL;
        status = WdfRequestRetrieveInputBuffer(
            Request,
            sizeof(UINT16),
            (PVOID*)&pPort,
            NULL
        );

        if (NT_SUCCESS(status) && pPort != NULL && *pPort > 0) {
            WdfSpinLockAcquire(devContext->ConfigLock);
            devContext->LocalProxyPortV4 = *pPort;
            devContext->LocalProxyPortV6 = *pPort;
            WdfSpinLockRelease(devContext->ConfigLock);

            KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_INFO_LEVEL,
                "[ProxlynDrv] Set local proxy port: %u\n", (UINT32)*pPort));
        } else {
            status = STATUS_INVALID_PARAMETER;
        }
        break;
    }

    case IOCTL_PROXLYN_GET_STATISTICS: {
        PROXLYN_DRIVER_STATS* pStats = NULL;
        status = WdfRequestRetrieveOutputBuffer(
            Request,
            sizeof(PROXLYN_DRIVER_STATS),
            (PVOID*)&pStats,
            NULL
        );

        if (NT_SUCCESS(status) && pStats != NULL) {
            RtlZeroMemory(pStats, sizeof(PROXLYN_DRIVER_STATS));
            pStats->TotalConnectionsRedirected = (UINT64)devContext->TotalRedirects;
            pStats->TotalConnectionsBypassed   = (UINT64)devContext->TotalBypasses;
            pStats->ActiveRedirectedFlows       = (UINT32)devContext->ActiveRedirects;
            pStats->RegisteredProxyPid          = devContext->ProxyServicePid;
            pStats->LocalProxyPortV4            = devContext->LocalProxyPortV4;
            pStats->LocalProxyPortV6            = devContext->LocalProxyPortV6;
            bytesReturned = sizeof(PROXLYN_DRIVER_STATS);
        }
        break;
    }

    default:
        status = STATUS_INVALID_DEVICE_REQUEST;
        break;
    }

    WdfRequestCompleteWithInformation(Request, status, bytesReturned);
}

/* ========================================================================= */
/* WFP Callout Registration & Teardown                                       */
/* ========================================================================= */

/**
 * ProxlynRegisterCallouts
 *
 * Allocates redirect handle and registers ALE connect redirect callouts for
 * IPv4 and IPv6 layers with the Windows Filtering Platform.
 */
NTSTATUS
ProxlynRegisterCallouts(
    _Inout_ PDEVICE_CONTEXT devContext
)
{
    NTSTATUS status = STATUS_SUCCESS;
    PDEVICE_OBJECT wdmDevice = WdfDeviceWdmGetDeviceObject(devContext->WdfDevice);
    FWPS_CALLOUT1 calloutV4;
    FWPS_CALLOUT1 calloutV6;

    /* Allocate WFP redirection handle once during initialization */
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

    /* Register IPv4 ALE Connect Redirect Callout */
    RtlZeroMemory(&calloutV4, sizeof(FWPS_CALLOUT1));
    calloutV4.calloutKey = PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V4_GUID;
    calloutV4.classifyFn = ProxlynAleConnectRedirectClassifyV4;
    calloutV4.notifyFn   = ProxlynAleConnectRedirectNotifyV4;
    calloutV4.flowDeleteFn = ProxlynAleConnectRedirectFlowDeleteV4;

    status = FwpsCalloutRegister1(wdmDevice, &calloutV4, &devContext->CalloutIdV4);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] FwpsCalloutRegister1 (V4) failed with status 0x%08X\n", status));
        FwpsRedirectHandleDestroy0(devContext->RedirectHandle);
        devContext->RedirectHandle = NULL;
        return status;
    }

    /* Register IPv6 ALE Connect Redirect Callout */
    RtlZeroMemory(&calloutV6, sizeof(FWPS_CALLOUT1));
    calloutV6.calloutKey = PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V6_GUID;
    calloutV6.classifyFn = ProxlynAleConnectRedirectClassifyV6;
    calloutV6.notifyFn   = ProxlynAleConnectRedirectNotifyV6;
    calloutV6.flowDeleteFn = ProxlynAleConnectRedirectFlowDeleteV6;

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

    KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_INFO_LEVEL,
        "[ProxlynDrv] Callouts registered successfully (V4 ID: %u, V6 ID: %u)\n",
        devContext->CalloutIdV4, devContext->CalloutIdV6));

    return STATUS_SUCCESS;
}

/**
 * ProxlynUnregisterCallouts
 *
 * Unregisters callouts by ID and destroys the redirect handle.
 */
NTSTATUS
ProxlynUnregisterCallouts(
    _Inout_ PDEVICE_CONTEXT devContext
)
{
    if (devContext->CalloutIdV4 != 0) {
        FwpsCalloutUnregisterById0(devContext->CalloutIdV4);
        devContext->CalloutIdV4 = 0;
    }

    if (devContext->CalloutIdV6 != 0) {
        FwpsCalloutUnregisterById0(devContext->CalloutIdV6);
        devContext->CalloutIdV6 = 0;
    }

    if (devContext->RedirectHandle != NULL) {
        FwpsRedirectHandleDestroy0(devContext->RedirectHandle);
        devContext->RedirectHandle = NULL;
    }

    return STATUS_SUCCESS;
}

/* ========================================================================= */
/* WFP Classify Callout Handler - IPv4                                       */
/* ========================================================================= */

/**
 * ProxlynAleConnectRedirectClassifyV4
 *
 * Intercepts outbound IPv4 connections at FWPM_LAYER_ALE_CONNECT_REDIRECT_V4.
 * Rewrites remote destination to loopback (127.0.0.1:local_proxy_port) and attaches
 * original destination parameters in PROXLYN_REDIRECT_CONTEXT.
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
    UINT16 originalPort = 0;
    ULONG originalIp = 0;
    FWPS_CONNECTION_REDIRECT_STATE redirectState;

    UNREFERENCED_PARAMETER(inFixedValues);

    /* Default action: permit the connection */
    classifyOut->actionType = FWP_ACTION_PERMIT;

    if (devContext == NULL || layerData == NULL) {
        return;
    }

    /* Multi-Tier Loop Prevention - Step 1: Query WFP Redirection State */
    if (flowContext != 0 && devContext->RedirectHandle != NULL) {
        redirectState = FwpsQueryConnectionRedirectState0(
            flowContext,
            devContext->RedirectHandle,
            NULL
        );

        if (redirectState == FWPS_CONNECTION_REDIRECTED_BY_SELF ||
            redirectState == FWPS_CONNECTION_PREVIOUSLY_REDIRECTED_BY_SELF) {
            /* Outbound socket from our proxy service is already redirected by us: permit immediately */
            InterlockedIncrement64(&devContext->TotalBypasses);
            return;
        }
    }

    /* Multi-Tier Loop Prevention - Step 2: Process ID Exemption */
    if (inMetaValues != NULL && (inMetaValues->currentMetadataValues & FWPS_METADATA_FIELD_PROCESS_ID)) {
        originatingPid = (UINT32)inMetaValues->processId;

        /* Exempt system idle/kernel processes (PID <= 4) and Proxlyn's user-mode service */
        if (originatingPid <= 4 ||
            (devContext->ProxyServicePid != 0 && originatingPid == devContext->ProxyServicePid)) {
            InterlockedIncrement64(&devContext->TotalBypasses);
            return;
        }
    }

    connectRequest = (FWPS_CONNECT_REQUEST0*)layerData;
    remoteAddr = (SOCKADDR_IN*)&connectRequest->remoteAddressAndPort;

    if (remoteAddr->sin_family != AF_INET) {
        return;
    }

    originalPort = remoteAddr->sin_port;
    originalIp   = remoteAddr->sin_addr.S_un.S_addr;

    /* Do not redirect traffic already targeting IPv4 loopback (127.0.0.0/8) */
    if ((originalIp & 0x000000FF) == 0x7F) {
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    /* Acquire classify handle to safely modify layer data */
    status = FwpsAcquireClassifyHandle0((void*)classifyContext, 0, &classifyHandle);
    if (!NT_SUCCESS(status)) {
        return;
    }

    /* Acquire writable layer data pointer */
    status = FwpsAcquireWritableLayerDataPointer0(
        classifyHandle,
        filter->filterId,
        0,
        (PVOID*)&connectRequest,
        classifyOut
    );

    if (!NT_SUCCESS(status)) {
        FwpsReleaseClassifyHandle0(classifyHandle);
        return;
    }

    /* Allocate PROXLYN_REDIRECT_CONTEXT from Non-Paged Pool NX */
    pContext = (PPROXLYN_REDIRECT_CONTEXT)ExAllocatePoolWithTag(
        NonPagedPoolNx,
        sizeof(PROXLYN_REDIRECT_CONTEXT),
        PROXLYN_POOL_TAG
    );

    if (pContext == NULL) {
        /* Failed to allocate context: release classify handle and permit without redirection */
        FwpsReleaseClassifyHandle0(classifyHandle);
        return;
    }

    /* Populate the 40-byte binary redirect context */
    RtlZeroMemory(pContext, sizeof(PROXLYN_REDIRECT_CONTEXT));
    pContext->ProcessId       = originatingPid;
    pContext->DestinationPort = RtlUshortByteSwap(originalPort); /* Store in host byte order */
    pContext->AddressFamily   = PROXLYN_AF_INET;
    RtlCopyMemory(pContext->DestinationIp, &originalIp, sizeof(originalIp));
    pContext->RedirectFlags   = PROXLYN_REDIRECT_FLAG_NONE;
    pContext->FlowId          = (inMetaValues != NULL && (inMetaValues->currentMetadataValues & FWPS_METADATA_FIELD_FLOW_HANDLE))
                                ? inMetaValues->flowHandle
                                : flowContext;

    /* Rewrite remote destination to loopback (127.0.0.1) and local proxy port */
    remoteAddr = (SOCKADDR_IN*)&connectRequest->remoteAddressAndPort;
    remoteAddr->sin_family = AF_INET;
    remoteAddr->sin_port   = RtlUshortByteSwap(devContext->LocalProxyPortV4);
    remoteAddr->sin_addr.S_un.S_addr = RtlUlongByteSwap(INADDR_LOOPBACK);

    /* Assign redirection targets and attach context */
    connectRequest->localRedirectTargetPID = devContext->ProxyServicePid;
    connectRequest->localRedirectHandle    = devContext->RedirectHandle;
    connectRequest->localRedirectContext   = pContext;
    connectRequest->localRedirectContextSize = sizeof(PROXLYN_REDIRECT_CONTEXT);

    /*
     * Apply modified layer data.
     *
     * CRITICAL MEMORY SAFETY INVARIANT (ADR-0002):
     * Once FwpsApplyModifiedLayerData0 is called, ownership of the allocated
     * buffer (pContext) transfers unconditionally to the Windows Filtering Platform.
     * WFP retains and manages this buffer, making it available to user-mode via
     * SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT, and automatically frees it from the
     * non-paged pool when the connection flow is deleted or terminated.
     *
     * DO NOT FREE pContext HERE OR AFTER FwpsApplyModifiedLayerData0!
     * Attempting to free this buffer will trigger an immediate kernel double-free bugcheck
     * (CRITICAL_STRUCTURE_CORRUPTION or BAD_POOL_CALLER).
     * The driver must only free pContext if an error occurs BEFORE calling FwpsApplyModifiedLayerData0.
     */
    FwpsApplyModifiedLayerData0(classifyHandle, (PVOID)connectRequest, 0);

    /* Release classify handle */
    FwpsReleaseClassifyHandle0(classifyHandle);

    /* Permit the modified connection request */
    classifyOut->actionType = FWP_ACTION_PERMIT;
    if (filter->flags & FWPS_FILTER_FLAG_CLEAR_ACTION_RIGHT) {
        classifyOut->rights &= ~FWPS_RIGHT_ACTION_WRITE;
    }

    InterlockedIncrement64(&devContext->TotalRedirects);
    InterlockedIncrement(&devContext->ActiveRedirects);
}

/* ========================================================================= */
/* WFP Classify Callout Handler - IPv6                                       */
/* ========================================================================= */

/**
 * ProxlynAleConnectRedirectClassifyV6
 *
 * Intercepts outbound IPv6 connections at FWPM_LAYER_ALE_CONNECT_REDIRECT_V6.
 * Rewrites remote destination to loopback ([::1]:local_proxy_port) and attaches
 * original destination parameters in PROXLYN_REDIRECT_CONTEXT.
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
    UINT16 originalPort = 0;
    IN6_ADDR originalIp6;
    FWPS_CONNECTION_REDIRECT_STATE redirectState;

    UNREFERENCED_PARAMETER(inFixedValues);

    classifyOut->actionType = FWP_ACTION_PERMIT;

    if (devContext == NULL || layerData == NULL) {
        return;
    }

    /* Multi-Tier Loop Prevention - Step 1: Query WFP Redirection State */
    if (flowContext != 0 && devContext->RedirectHandle != NULL) {
        redirectState = FwpsQueryConnectionRedirectState0(
            flowContext,
            devContext->RedirectHandle,
            NULL
        );

        if (redirectState == FWPS_CONNECTION_REDIRECTED_BY_SELF ||
            redirectState == FWPS_CONNECTION_PREVIOUSLY_REDIRECTED_BY_SELF) {
            InterlockedIncrement64(&devContext->TotalBypasses);
            return;
        }
    }

    /* Multi-Tier Loop Prevention - Step 2: Process ID Exemption */
    if (inMetaValues != NULL && (inMetaValues->currentMetadataValues & FWPS_METADATA_FIELD_PROCESS_ID)) {
        originatingPid = (UINT32)inMetaValues->processId;

        if (originatingPid <= 4 ||
            (devContext->ProxyServicePid != 0 && originatingPid == devContext->ProxyServicePid)) {
            InterlockedIncrement64(&devContext->TotalBypasses);
            return;
        }
    }

    connectRequest = (FWPS_CONNECT_REQUEST0*)layerData;
    remoteAddr6 = (SOCKADDR_IN6*)&connectRequest->remoteAddressAndPort;

    if (remoteAddr6->sin6_family != AF_INET6) {
        return;
    }

    originalPort = remoteAddr6->sin6_port;
    RtlCopyMemory(&originalIp6, &remoteAddr6->sin6_addr, sizeof(IN6_ADDR));

    /* Do not redirect traffic already targeting IPv6 loopback (::1) */
    if (IN6_IS_ADDR_LOOPBACK(&originalIp6)) {
        InterlockedIncrement64(&devContext->TotalBypasses);
        return;
    }

    /* Acquire classify handle to safely modify layer data */
    status = FwpsAcquireClassifyHandle0((void*)classifyContext, 0, &classifyHandle);
    if (!NT_SUCCESS(status)) {
        return;
    }

    status = FwpsAcquireWritableLayerDataPointer0(
        classifyHandle,
        filter->filterId,
        0,
        (PVOID*)&connectRequest,
        classifyOut
    );

    if (!NT_SUCCESS(status)) {
        FwpsReleaseClassifyHandle0(classifyHandle);
        return;
    }

    /* Allocate PROXLYN_REDIRECT_CONTEXT from Non-Paged Pool NX */
    pContext = (PPROXLYN_REDIRECT_CONTEXT)ExAllocatePoolWithTag(
        NonPagedPoolNx,
        sizeof(PROXLYN_REDIRECT_CONTEXT),
        PROXLYN_POOL_TAG
    );

    if (pContext == NULL) {
        FwpsReleaseClassifyHandle0(classifyHandle);
        return;
    }

    /* Populate the 40-byte binary redirect context */
    RtlZeroMemory(pContext, sizeof(PROXLYN_REDIRECT_CONTEXT));
    pContext->ProcessId       = originatingPid;
    pContext->DestinationPort = RtlUshortByteSwap(originalPort);
    pContext->AddressFamily   = PROXLYN_AF_INET6;
    RtlCopyMemory(pContext->DestinationIp, &originalIp6, sizeof(originalIp6));
    pContext->RedirectFlags   = PROXLYN_REDIRECT_FLAG_IPV6;
    pContext->FlowId          = (inMetaValues != NULL && (inMetaValues->currentMetadataValues & FWPS_METADATA_FIELD_FLOW_HANDLE))
                                ? inMetaValues->flowHandle
                                : flowContext;

    /* Rewrite remote destination to loopback ([::1]) and local proxy port */
    remoteAddr6 = (SOCKADDR_IN6*)&connectRequest->remoteAddressAndPort;
    remoteAddr6->sin6_family = AF_INET6;
    remoteAddr6->sin6_port   = RtlUshortByteSwap(devContext->LocalProxyPortV6);
    RtlZeroMemory(&remoteAddr6->sin6_addr, sizeof(IN6_ADDR));
    remoteAddr6->sin6_addr.s6_bytes[15] = 1; /* ::1 */

    connectRequest->localRedirectTargetPID = devContext->ProxyServicePid;
    connectRequest->localRedirectHandle    = devContext->RedirectHandle;
    connectRequest->localRedirectContext   = pContext;
    connectRequest->localRedirectContextSize = sizeof(PROXLYN_REDIRECT_CONTEXT);

    /*
     * Apply modified layer data (transfers context ownership to WFP).
     * DO NOT FREE pContext!
     */
    FwpsApplyModifiedLayerData0(classifyHandle, (PVOID)connectRequest, 0);
    FwpsReleaseClassifyHandle0(classifyHandle);

    classifyOut->actionType = FWP_ACTION_PERMIT;
    if (filter->flags & FWPS_FILTER_FLAG_CLEAR_ACTION_RIGHT) {
        classifyOut->rights &= ~FWPS_RIGHT_ACTION_WRITE;
    }

    InterlockedIncrement64(&devContext->TotalRedirects);
    InterlockedIncrement(&devContext->ActiveRedirects);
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

void NTAPI
ProxlynAleConnectRedirectFlowDeleteV4(
    _In_ UINT16 layerId,
    _In_ UINT32 calloutId,
    _In_ UINT64 flowContext
)
{
    PDEVICE_CONTEXT devContext = g_DeviceContext;
    UNREFERENCED_PARAMETER(layerId);
    UNREFERENCED_PARAMETER(calloutId);
    UNREFERENCED_PARAMETER(flowContext);

    if (devContext != NULL) {
        InterlockedDecrement(&devContext->ActiveRedirects);
    }
}

void NTAPI
ProxlynAleConnectRedirectFlowDeleteV6(
    _In_ UINT16 layerId,
    _In_ UINT32 calloutId,
    _In_ UINT64 flowContext
)
{
    PDEVICE_CONTEXT devContext = g_DeviceContext;
    UNREFERENCED_PARAMETER(layerId);
    UNREFERENCED_PARAMETER(calloutId);
    UNREFERENCED_PARAMETER(flowContext);

    if (devContext != NULL) {
        InterlockedDecrement(&devContext->ActiveRedirects);
    }
}
