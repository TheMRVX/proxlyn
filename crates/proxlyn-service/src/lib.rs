//! Headless Windows Service runner, BFE filter manager, and Named Pipe IPC for Proxlyn.

#![deny(missing_docs)]

pub mod bfe;
pub mod ipc;
pub mod service;

pub use bfe::{
    BfeController, BfeError, DriverChannel, DriverError, DriverStatsSnapshot, InstalledFilters,
    MockBfeController, MockDriverChannel, ProxlynDriverStats, IOCTL_PROXLYN_GET_STATISTICS,
    IOCTL_PROXLYN_REGISTER_PROXY_PID, IOCTL_PROXLYN_SET_PROXY_PORT,
    PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V4_GUID_BYTES,
    PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V6_GUID_BYTES,
    PROXLYN_ALE_FLOW_ESTABLISHED_CALLOUT_V4_GUID_BYTES,
    PROXLYN_ALE_FLOW_ESTABLISHED_CALLOUT_V6_GUID_BYTES, PROXLYN_USERMODE_DEVICE_PATH,
    PROXLYN_WFP_SUBLAYER_GUID_BYTES,
};
pub use ipc::{
    decode_payload, encode_frame, read_frame, write_frame, IpcError, IpcHandler, IpcRequest,
    IpcResponse, IpcServerHandle, ServiceStatusPayload, TelemetryPayload, DEFAULT_PIPE_NAME,
    DEFAULT_PIPE_SDDL, MAX_IPC_FRAME_BYTES,
};
#[cfg(windows)]
pub use ipc::{send_ipc_request, IpcServer, SecurityDescriptorGuard};
#[cfg(windows)]
pub use service::run_windows_service;
pub use service::{
    run_console_service, RunningService, ServiceConfig, ServiceCredentialResolver, ServiceError,
    ServiceHost, DEFAULT_PROFILE_PATH, SERVICE_NAME,
};
