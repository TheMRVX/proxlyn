/**
 * @file driver.c
 * @brief Proxlyn KMDF Callout Driver Lifecycle and IOCTL Dispatch
 *
 * Implemented from Microsoft WDK KMDF, Windows Filtering Platform (WFP),
 * and ADR-0002 specifications.
 *
 * WFP ALE_CONNECT_REDIRECT callout registration, classification, and loop
 * prevention live in callout.h / callout.c. Fail-safe watchdog state and
 * bypass logic live in watchdog.h / watchdog.c.
 */

#include "driver.h"
#include "callout.h"

/* Retains the control device context for orderly teardown in EvtDriverUnload. */
static PDEVICE_CONTEXT g_DriverDeviceContext = NULL;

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
    WDF_FILEOBJECT_CONFIG fileConfig;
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

    /* Register file create/close callbacks to track service handle liveness. */
    WDF_FILEOBJECT_CONFIG_INIT(
        &fileConfig,
        ProxlynEvtDeviceFileCreate,
        ProxlynEvtFileClose,
        WDF_NO_EVENT_CALLBACK
    );
    WdfDeviceInitSetFileObjectConfig(
        pDeviceInit,
        &fileConfig,
        WDF_NO_OBJECT_ATTRIBUTES
    );

    /* Initialize device context attributes */
    WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&deviceAttributes, DEVICE_CONTEXT);

    /* Create the KMDF control device object */
    status = WdfDeviceCreate(&pDeviceInit, &deviceAttributes, &controlDevice);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] DriverEntry: WdfDeviceCreate failed with status 0x%08X\n", status));
        if (pDeviceInit != NULL) {
            WdfDeviceInitFree(pDeviceInit);
        }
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

    /* Initialize fail-safe watchdog in bypass mode until service connects. */
    ProxlynWatchdogInit(
        &devContext->Watchdog,
        PROXLYN_WATCHDOG_DEFAULT_HEARTBEAT_TIMEOUT_MS,
        PROXLYN_WATCHDOG_DEFAULT_MAX_PENDING_REDIRECTS
    );

    /* Register WFP redirection callouts */
    status = ProxlynRegisterCallouts(devContext);
    if (!NT_SUCCESS(status)) {
        KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
            "[ProxlynDrv] DriverEntry: ProxlynRegisterCallouts failed with status 0x%08X\n", status));
        return status;
    }

    /* Finish control device initialization and publish context to callouts. */
    WdfControlDeviceFinishInitializing(controlDevice);
    g_DriverDeviceContext = devContext;
    ProxlynSetGlobalDeviceContext(devContext);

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

    if (g_DriverDeviceContext != NULL) {
        NTSTATUS status = ProxlynUnregisterCallouts(g_DriverDeviceContext);
        if (NT_SUCCESS(status)) {
            ProxlynSetGlobalDeviceContext(NULL);
            g_DriverDeviceContext = NULL;
        } else {
            KdPrintEx((DPFLTR_IHVNETWORK_ID, DPFLTR_ERROR_LEVEL,
                "[ProxlynDrv] ProxlynEvtDriverUnload: ProxlynUnregisterCallouts failed with status 0x%08X; retaining device context\n",
                status));
        }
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

            ProxlynWatchdogOnHeartbeat(&devContext->Watchdog);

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

            ProxlynWatchdogOnHeartbeat(&devContext->Watchdog);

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
            ProxlynWatchdogOnHeartbeat(&devContext->Watchdog);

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
/* Control Device Handle Liveness Callbacks                                  */
/* ========================================================================= */

/**
 * ProxlynEvtDeviceFileCreate
 *
 * Records that a user-mode control device handle has opened so the watchdog
 * begins accepting heartbeats from the management service.
 */
VOID
ProxlynEvtDeviceFileCreate(
    _In_ WDFDEVICE Device,
    _In_ WDFREQUEST Request,
    _In_ WDFFILEOBJECT FileObject
)
{
    PDEVICE_CONTEXT devContext = ProxlynGetDeviceContext(Device);

    UNREFERENCED_PARAMETER(FileObject);

    ProxlynWatchdogOnServiceOpen(&devContext->Watchdog);
    WdfRequestComplete(Request, STATUS_SUCCESS);
}

/**
 * ProxlynEvtFileClose
 *
 * Records that a user-mode control device handle has closed. When the last
 * handle closes, the watchdog latches into fail-safe bypass mode.
 */
VOID
ProxlynEvtFileClose(
    _In_ WDFFILEOBJECT FileObject
)
{
    WDFDEVICE device = WdfFileObjectGetDevice(FileObject);
    PDEVICE_CONTEXT devContext = NULL;

    if (device == NULL) {
        return;
    }

    devContext = ProxlynGetDeviceContext(device);
    ProxlynWatchdogOnServiceClose(&devContext->Watchdog);
}
