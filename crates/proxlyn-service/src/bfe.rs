//! Windows Base Filtering Engine (BFE) filter manager and `\\.\ProxlynDrv` IOCTL channel.
//!
//! Matches `driver/ProxlynDrv/shared_abi.h` and `driver/ProxlynDrv/driver.h` byte-for-byte.
//! Uses `FWPM_SESSION_FLAG_DYNAMIC` so BFE automatically cleans up filters if the service
//! terminates unexpectedly (`ADR-0002` fail-open requirement).

use std::io;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

/// User-mode symbolic link path to `ProxlynDrv.sys`.
pub const PROXLYN_USERMODE_DEVICE_PATH: &str = r"\\.\ProxlynDrv";

/// `CTL_CODE(FILE_DEVICE_NETWORK, 0x801, METHOD_BUFFERED, FILE_ANY_ACCESS)`
pub const IOCTL_PROXLYN_REGISTER_PROXY_PID: u32 = 0x0012_2004;

/// `CTL_CODE(FILE_DEVICE_NETWORK, 0x802, METHOD_BUFFERED, FILE_ANY_ACCESS)`
pub const IOCTL_PROXLYN_SET_PROXY_PORT: u32 = 0x0012_2008;

/// `CTL_CODE(FILE_DEVICE_NETWORK, 0x803, METHOD_BUFFERED, FILE_ANY_ACCESS)`
pub const IOCTL_PROXLYN_GET_STATISTICS: u32 = 0x0012_200C;

/// Callout GUID for IPv4 `ALE_CONNECT_REDIRECT` (`{B984A96B-FDBD-4FC2-92BB-34F71A1795C1}`).
pub const PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V4_GUID_BYTES: (u32, u16, u16, [u8; 8]) = (
    0xb984_a96b,
    0xfdbd,
    0x4fc2,
    [0x92, 0xbb, 0x34, 0xf7, 0x1a, 0x17, 0x95, 0xc1],
);

/// Callout GUID for IPv6 `ALE_CONNECT_REDIRECT` (`{8B5FAE55-6677-4C40-B631-0CF879FA50E8}`).
pub const PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V6_GUID_BYTES: (u32, u16, u16, [u8; 8]) = (
    0x8b5f_ae55,
    0x6677,
    0x4c40,
    [0xb6, 0x31, 0x0c, 0xf8, 0x79, 0xfa, 0x50, 0xe8],
);

/// Callout GUID for IPv4 `ALE_FLOW_ESTABLISHED` (`{C4F1A2D8-7E3B-4A91-B5C2-8D9E0F1A2B3C}`).
pub const PROXLYN_ALE_FLOW_ESTABLISHED_CALLOUT_V4_GUID_BYTES: (u32, u16, u16, [u8; 8]) = (
    0xc4f1_a2d8,
    0x7e3b,
    0x4a91,
    [0xb5, 0xc2, 0x8d, 0x9e, 0x0f, 0x1a, 0x2b, 0x3c],
);

/// Callout GUID for IPv6 `ALE_FLOW_ESTABLISHED` (`{D7E2B3C9-8F4A-4B02-C6D3-9E0F1A2B3C4D}`).
pub const PROXLYN_ALE_FLOW_ESTABLISHED_CALLOUT_V6_GUID_BYTES: (u32, u16, u16, [u8; 8]) = (
    0xd7e2_b3c9,
    0x8f4a,
    0x4b02,
    [0xc6, 0xd3, 0x9e, 0x0f, 0x1a, 0x2b, 0x3c, 0x4d],
);

/// Dedicated Proxlyn WFP sublayer GUID (`{A7D36C12-34E9-4B5F-9D21-6E8B41A7C201}`).
pub const PROXLYN_WFP_SUBLAYER_GUID_BYTES: (u32, u16, u16, [u8; 8]) = (
    0xa7d3_6c12,
    0x34e9,
    0x4b5f,
    [0x9d, 0x21, 0x6e, 0x8b, 0x41, 0xa7, 0xc2, 0x01],
);

/// Exact C ABI representation of `PROXLYN_DRIVER_STATS` in `driver/ProxlynDrv/shared_abi.h`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProxlynDriverStats {
    /// Total redirected TCP connect attempts.
    pub total_connections_redirected: u64,
    /// Total bypassed TCP connect attempts.
    pub total_connections_bypassed: u64,
    /// Currently active redirected flows.
    pub active_redirected_flows: u32,
    /// Registered user-mode proxy service PID.
    pub registered_proxy_pid: u32,
    /// Configured local IPv4 loopback proxy port.
    pub local_proxy_port_v4: u16,
    /// Configured local IPv6 loopback proxy port.
    pub local_proxy_port_v6: u16,
}

/// Serializable snapshot of driver statistics returned over Named Pipe IPC.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriverStatsSnapshot {
    /// Total redirected TCP connect attempts.
    pub total_connections_redirected: u64,
    /// Total bypassed TCP connect attempts.
    pub total_connections_bypassed: u64,
    /// Currently active redirected flows.
    pub active_redirected_flows: u32,
    /// Registered user-mode proxy service PID.
    pub registered_proxy_pid: u32,
    /// Configured local IPv4 loopback proxy port.
    pub local_proxy_port_v4: u16,
    /// Configured local IPv6 loopback proxy port.
    pub local_proxy_port_v6: u16,
}

impl From<ProxlynDriverStats> for DriverStatsSnapshot {
    fn from(raw: ProxlynDriverStats) -> Self {
        Self {
            total_connections_redirected: raw.total_connections_redirected,
            total_connections_bypassed: raw.total_connections_bypassed,
            active_redirected_flows: raw.active_redirected_flows,
            registered_proxy_pid: raw.registered_proxy_pid,
            local_proxy_port_v4: raw.local_proxy_port_v4,
            local_proxy_port_v6: raw.local_proxy_port_v6,
        }
    }
}

/// WFP filter IDs installed inside BFE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstalledFilters {
    /// Installed IPv4 `ALE_CONNECT_REDIRECT_V4` filter ID.
    pub filter_id_v4: u64,
    /// Installed IPv6 `ALE_CONNECT_REDIRECT_V6` filter ID, if enabled.
    pub filter_id_v6: Option<u64>,
    /// Installed IPv4 `ALE_FLOW_ESTABLISHED_V4` tracking filter ID.
    pub flow_filter_id_v4: Option<u64>,
    /// Installed IPv6 `ALE_FLOW_ESTABLISHED_V6` tracking filter ID, if enabled.
    pub flow_filter_id_v6: Option<u64>,
}

/// Errors produced by BFE filter management.
#[derive(Debug, thiserror::Error)]
pub enum BfeError {
    /// Win32 BFE API returned a non-zero error code.
    #[error("BFE API '{operation}' failed with status {code:#010x}")]
    Win32 {
        /// Name of the failing BFE operation.
        operation: &'static str,
        /// Win32/FWP status code.
        code: u32,
    },

    /// Operation failed in a mock or test BFE controller.
    #[error("BFE controller error: {0}")]
    Mock(String),
}

/// Errors produced while communicating with `\\.\ProxlynDrv`.
#[derive(Debug, thiserror::Error)]
pub enum DriverError {
    /// Failed to open `\\.\ProxlynDrv` or invoke `DeviceIoControl`.
    #[error("Driver control channel I/O error: {0}")]
    Io(#[from] io::Error),

    /// Driver returned fewer bytes than expected for `PROXLYN_DRIVER_STATS`.
    #[error("Truncated PROXLYN_DRIVER_STATS response: expected {expected} bytes, got {actual}")]
    TruncatedStats {
        /// Expected size in bytes.
        expected: usize,
        /// Returned byte count.
        actual: usize,
    },
}

/// Abstraction over Windows Base Filtering Engine (BFE) filter lifecycle management.
pub trait BfeController: Send + Sync {
    /// Installs `FWP_ACTION_CALLOUT_TERMINATING` redirection filters for V4 (and optionally V6).
    fn install_redirect_filters(&mut self, enable_v6: bool) -> Result<InstalledFilters, BfeError>;

    /// Removes previously installed redirection filters.
    fn remove_redirect_filters(&mut self) -> Result<(), BfeError>;

    /// Returns `true` when redirection filters are currently active.
    fn is_active(&self) -> bool;
}

/// Abstraction over the `\\.\ProxlynDrv` control device IOCTL channel.
pub trait DriverChannel: Send + Sync {
    /// Registers the service PID so the driver exempts Proxlyn's own outbound traffic.
    fn register_proxy_pid(&self, pid: u32) -> Result<(), DriverError>;

    /// Configures the local loopback proxy listener ports on the driver.
    fn set_proxy_port(&self, port_v4: u16, port_v6: Option<u16>) -> Result<(), DriverError>;

    /// Performs a watchdog heartbeat by querying `IOCTL_PROXLYN_GET_STATISTICS`.
    fn heartbeat_and_stats(&self) -> Result<DriverStatsSnapshot, DriverError>;
}

/// Shared state tracked by [`MockBfeController`].
#[derive(Debug, Default)]
struct MockBfeState {
    active: bool,
    fail_on_install: bool,
    installed: Option<InstalledFilters>,
    install_calls: usize,
    remove_calls: usize,
}

/// Deterministic in-memory [`BfeController`] for tests and `--mock-wfp` console runs.
#[derive(Debug, Clone, Default)]
pub struct MockBfeController {
    state: Arc<Mutex<MockBfeState>>,
}

impl MockBfeController {
    /// Creates a new mock BFE controller that succeeds on install/remove.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a mock BFE controller whose `install_redirect_filters` always fails.
    pub fn failing_on_install() -> Self {
        Self {
            state: Arc::new(Mutex::new(MockBfeState {
                fail_on_install: true,
                ..MockBfeState::default()
            })),
        }
    }

    /// Returns how many times `install_redirect_filters` was called.
    pub fn install_calls(&self) -> usize {
        self.state.lock().unwrap().install_calls
    }

    /// Returns how many times `remove_redirect_filters` was called.
    pub fn remove_calls(&self) -> usize {
        self.state.lock().unwrap().remove_calls
    }
}

impl BfeController for MockBfeController {
    fn install_redirect_filters(&mut self, enable_v6: bool) -> Result<InstalledFilters, BfeError> {
        let mut s = self.state.lock().unwrap();
        s.install_calls += 1;
        if s.fail_on_install {
            return Err(BfeError::Mock("injected BFE install failure".to_string()));
        }
        let filters = InstalledFilters {
            filter_id_v4: 1001,
            filter_id_v6: if enable_v6 { Some(1002) } else { None },
            flow_filter_id_v4: Some(1003),
            flow_filter_id_v6: if enable_v6 { Some(1004) } else { None },
        };
        s.active = true;
        s.installed = Some(filters);
        Ok(filters)
    }

    fn remove_redirect_filters(&mut self) -> Result<(), BfeError> {
        let mut s = self.state.lock().unwrap();
        s.remove_calls += 1;
        s.active = false;
        s.installed = None;
        Ok(())
    }

    fn is_active(&self) -> bool {
        self.state.lock().unwrap().active
    }
}

/// Shared state tracked by [`MockDriverChannel`].
#[derive(Debug, Default)]
struct MockDriverState {
    registered_pid: u32,
    port_v4: u16,
    port_v6: u16,
    heartbeat_calls: u64,
}

/// Deterministic in-memory [`DriverChannel`] for tests and `--mock-wfp` console runs.
#[derive(Debug, Clone, Default)]
pub struct MockDriverChannel {
    state: Arc<Mutex<MockDriverState>>,
}

impl MockDriverChannel {
    /// Creates a new empty mock driver channel.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the registered proxy service PID recorded by this mock.
    pub fn registered_pid(&self) -> u32 {
        self.state.lock().unwrap().registered_pid
    }

    /// Returns the registered IPv4 proxy port recorded by this mock.
    pub fn port_v4(&self) -> u16 {
        self.state.lock().unwrap().port_v4
    }

    /// Returns the number of heartbeat calls observed by this mock.
    pub fn heartbeat_calls(&self) -> u64 {
        self.state.lock().unwrap().heartbeat_calls
    }
}

impl DriverChannel for MockDriverChannel {
    fn register_proxy_pid(&self, pid: u32) -> Result<(), DriverError> {
        self.state.lock().unwrap().registered_pid = pid;
        Ok(())
    }

    fn set_proxy_port(&self, port_v4: u16, port_v6: Option<u16>) -> Result<(), DriverError> {
        let mut s = self.state.lock().unwrap();
        s.port_v4 = port_v4;
        s.port_v6 = port_v6.unwrap_or(0);
        Ok(())
    }

    fn heartbeat_and_stats(&self) -> Result<DriverStatsSnapshot, DriverError> {
        let mut s = self.state.lock().unwrap();
        s.heartbeat_calls += 1;
        Ok(DriverStatsSnapshot {
            total_connections_redirected: 0,
            total_connections_bypassed: 0,
            active_redirected_flows: 0,
            registered_proxy_pid: s.registered_pid,
            local_proxy_port_v4: s.port_v4,
            local_proxy_port_v6: s.port_v6,
        })
    }
}

#[cfg(windows)]
fn to_guid(parts: (u32, u16, u16, [u8; 8])) -> windows_sys::core::GUID {
    windows_sys::core::GUID {
        data1: parts.0,
        data2: parts.1,
        data3: parts.2,
        data4: parts.3,
    }
}

/// Live Windows BFE filter controller using a dynamic WFP session (`FWPM_SESSION_FLAG_DYNAMIC`).
#[cfg(windows)]
pub struct Win32BfeController {
    engine_handle: windows_sys::Win32::Foundation::HANDLE,
    installed: Option<InstalledFilters>,
}

// SAFETY: WFP engine handles returned by `FwpmEngineOpen0` are safe to move and share
// across threads when synchronized by `&mut self` for mutating filter operations.
#[cfg(windows)]
unsafe impl Send for Win32BfeController {}
#[cfg(windows)]
unsafe impl Sync for Win32BfeController {}

#[cfg(windows)]
impl Win32BfeController {
    /// Opens a dynamic BFE engine session (`FWPM_SESSION_FLAG_DYNAMIC`).
    pub fn open() -> Result<Self, BfeError> {
        use windows_sys::Win32::Foundation::HANDLE;
        use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::{
            FwpmEngineOpen0, FWPM_SESSION0, FWPM_SESSION_FLAG_DYNAMIC,
        };
        use windows_sys::Win32::System::Rpc::RPC_C_AUTHN_DEFAULT;

        let session = FWPM_SESSION0 {
            flags: FWPM_SESSION_FLAG_DYNAMIC,
            ..Default::default()
        };
        let mut engine_handle: HANDLE = core::ptr::null_mut();

        // SAFETY: `session` and `engine_handle` are valid stack variables; NULL serverName
        // connects to the local BFE engine.
        let status = unsafe {
            FwpmEngineOpen0(
                core::ptr::null(),
                RPC_C_AUTHN_DEFAULT as u32,
                core::ptr::null(),
                &session,
                &mut engine_handle,
            )
        };
        if status != 0 {
            return Err(BfeError::Win32 {
                operation: "FwpmEngineOpen0",
                code: status,
            });
        }
        if engine_handle.is_null() {
            return Err(BfeError::Win32 {
                operation: "FwpmEngineOpen0 (null handle)",
                code: 0,
            });
        }

        Ok(Self {
            engine_handle,
            installed: None,
        })
    }

    fn add_filter(
        &self,
        layer_key: windows_sys::core::GUID,
        callout_key: windows_sys::core::GUID,
        action_type: u32,
        name: &[u16],
    ) -> Result<u64, BfeError> {
        use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::{
            FwpmFilterAdd0, FWPM_ACTION0, FWPM_FILTER0, FWP_UINT8,
        };

        let mut filter = FWPM_FILTER0::default();
        filter.displayData.name = name.as_ptr() as *mut u16;
        filter.layerKey = layer_key;
        filter.subLayerKey = to_guid(PROXLYN_WFP_SUBLAYER_GUID_BYTES);
        filter.weight.r#type = FWP_UINT8;
        filter.weight.Anonymous.uint8 = 15;
        filter.action = FWPM_ACTION0 {
            r#type: action_type,
            Anonymous:
                windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::FWPM_ACTION0_0 {
                    calloutKey: callout_key,
                },
        };

        let mut filter_id: u64 = 0;
        // SAFETY: `self.engine_handle` is a valid BFE handle; `filter` and `name` remain valid
        // for the duration of the synchronous `FwpmFilterAdd0` call.
        let status = unsafe {
            FwpmFilterAdd0(
                self.engine_handle,
                &filter,
                core::ptr::null_mut(),
                &mut filter_id,
            )
        };
        if status != 0 {
            return Err(BfeError::Win32 {
                operation: "FwpmFilterAdd0",
                code: status,
            });
        }
        Ok(filter_id)
    }
}

#[cfg(windows)]
impl BfeController for Win32BfeController {
    fn install_redirect_filters(&mut self, enable_v6: bool) -> Result<InstalledFilters, BfeError> {
        use windows_sys::Win32::Foundation::FWP_E_ALREADY_EXISTS;
        use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::{
            FwpmSubLayerAdd0, FwpmTransactionAbort0, FwpmTransactionBegin0, FwpmTransactionCommit0,
            FWPM_LAYER_ALE_CONNECT_REDIRECT_V4, FWPM_LAYER_ALE_CONNECT_REDIRECT_V6,
            FWPM_LAYER_ALE_FLOW_ESTABLISHED_V4, FWPM_LAYER_ALE_FLOW_ESTABLISHED_V6, FWPM_SUBLAYER0,
            FWP_ACTION_CALLOUT_INSPECTION, FWP_ACTION_CALLOUT_TERMINATING,
        };

        // SAFETY: `self.engine_handle` is a valid BFE engine handle returned by `FwpmEngineOpen0`.
        let tx_status = unsafe { FwpmTransactionBegin0(self.engine_handle, 0) };
        if tx_status != 0 {
            return Err(BfeError::Win32 {
                operation: "FwpmTransactionBegin0",
                code: tx_status,
            });
        }

        let sublayer_name: Vec<u16> = "Proxlyn WFP Sublayer\0".encode_utf16().collect();
        let mut sublayer = FWPM_SUBLAYER0 {
            subLayerKey: to_guid(PROXLYN_WFP_SUBLAYER_GUID_BYTES),
            weight: 0x0100,
            ..Default::default()
        };
        sublayer.displayData.name = sublayer_name.as_ptr() as *mut u16;

        // SAFETY: `self.engine_handle` is valid and `sublayer` references stack memory valid during call.
        let sl_status =
            unsafe { FwpmSubLayerAdd0(self.engine_handle, &sublayer, core::ptr::null_mut()) };
        if sl_status != 0 && sl_status != FWP_E_ALREADY_EXISTS as u32 {
            // SAFETY: Aborting the transaction opened above on the valid engine handle.
            unsafe {
                let _ = FwpmTransactionAbort0(self.engine_handle);
            }
            return Err(BfeError::Win32 {
                operation: "FwpmSubLayerAdd0",
                code: sl_status,
            });
        }

        let v4_name: Vec<u16> = "Proxlyn ALE Redirect V4\0".encode_utf16().collect();
        let filter_id_v4 = match self.add_filter(
            FWPM_LAYER_ALE_CONNECT_REDIRECT_V4,
            to_guid(PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V4_GUID_BYTES),
            FWP_ACTION_CALLOUT_TERMINATING,
            &v4_name,
        ) {
            Ok(id) => id,
            Err(err) => {
                // SAFETY: Aborting the transaction opened above on the valid engine handle.
                unsafe {
                    let _ = FwpmTransactionAbort0(self.engine_handle);
                }
                return Err(err);
            }
        };

        let filter_id_v6 = if enable_v6 {
            let v6_name: Vec<u16> = "Proxlyn ALE Redirect V6\0".encode_utf16().collect();
            match self.add_filter(
                FWPM_LAYER_ALE_CONNECT_REDIRECT_V6,
                to_guid(PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V6_GUID_BYTES),
                FWP_ACTION_CALLOUT_TERMINATING,
                &v6_name,
            ) {
                Ok(id) => Some(id),
                Err(err) => {
                    // SAFETY: Aborting the transaction opened above on the valid engine handle.
                    unsafe {
                        let _ = FwpmTransactionAbort0(self.engine_handle);
                    }
                    return Err(err);
                }
            }
        } else {
            None
        };

        let flow_v4_name: Vec<u16> = "Proxlyn ALE Flow Track V4\0".encode_utf16().collect();
        let flow_filter_id_v4 = match self.add_filter(
            FWPM_LAYER_ALE_FLOW_ESTABLISHED_V4,
            to_guid(PROXLYN_ALE_FLOW_ESTABLISHED_CALLOUT_V4_GUID_BYTES),
            FWP_ACTION_CALLOUT_INSPECTION,
            &flow_v4_name,
        ) {
            Ok(id) => Some(id),
            Err(err) => {
                // SAFETY: Aborting the transaction opened above on the valid engine handle.
                unsafe {
                    let _ = FwpmTransactionAbort0(self.engine_handle);
                }
                return Err(err);
            }
        };

        let flow_filter_id_v6 = if enable_v6 {
            let flow_v6_name: Vec<u16> = "Proxlyn ALE Flow Track V6\0".encode_utf16().collect();
            match self.add_filter(
                FWPM_LAYER_ALE_FLOW_ESTABLISHED_V6,
                to_guid(PROXLYN_ALE_FLOW_ESTABLISHED_CALLOUT_V6_GUID_BYTES),
                FWP_ACTION_CALLOUT_INSPECTION,
                &flow_v6_name,
            ) {
                Ok(id) => Some(id),
                Err(err) => {
                    // SAFETY: Aborting the transaction opened above on the valid engine handle.
                    unsafe {
                        let _ = FwpmTransactionAbort0(self.engine_handle);
                    }
                    return Err(err);
                }
            }
        } else {
            None
        };

        // SAFETY: Committing the active transaction on the valid engine handle.
        let commit_status = unsafe { FwpmTransactionCommit0(self.engine_handle) };
        if commit_status != 0 {
            // SAFETY: Aborting the transaction after commit failure on the valid engine handle.
            unsafe {
                let _ = FwpmTransactionAbort0(self.engine_handle);
            }
            return Err(BfeError::Win32 {
                operation: "FwpmTransactionCommit0",
                code: commit_status,
            });
        }

        let installed = InstalledFilters {
            filter_id_v4,
            filter_id_v6,
            flow_filter_id_v4,
            flow_filter_id_v6,
        };
        self.installed = Some(installed);
        Ok(installed)
    }

    fn remove_redirect_filters(&mut self) -> Result<(), BfeError> {
        use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::FwpmFilterDeleteById0;

        if let Some(filters) = self.installed.take() {
            let mut first_err: Option<BfeError> = None;
            let entries = [
                (Some(filters.filter_id_v4), "FwpmFilterDeleteById0 (V4)"),
                (filters.filter_id_v6, "FwpmFilterDeleteById0 (V6)"),
                (filters.flow_filter_id_v4, "FwpmFilterDeleteById0 (Flow V4)"),
                (filters.flow_filter_id_v6, "FwpmFilterDeleteById0 (Flow V6)"),
            ];
            for (id_opt, operation) in entries {
                if let Some(id) = id_opt {
                    // SAFETY: `self.engine_handle` is valid; removing previously installed filter ID.
                    let status = unsafe { FwpmFilterDeleteById0(self.engine_handle, id) };
                    if status != 0 && first_err.is_none() {
                        first_err = Some(BfeError::Win32 {
                            operation,
                            code: status,
                        });
                    }
                }
            }
            if let Some(err) = first_err {
                return Err(err);
            }
        }
        Ok(())
    }

    fn is_active(&self) -> bool {
        self.installed.is_some()
    }
}

#[cfg(windows)]
impl Drop for Win32BfeController {
    fn drop(&mut self) {
        use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::FwpmEngineClose0;

        let _ = self.remove_redirect_filters();
        if !self.engine_handle.is_null() {
            // SAFETY: `self.engine_handle` is uniquely owned and closed once on drop.
            unsafe {
                let _ = FwpmEngineClose0(self.engine_handle);
            }
            self.engine_handle = core::ptr::null_mut();
        }
    }
}

/// Live Win32 control channel opening `\\.\ProxlynDrv` and issuing IOCTLs.
#[cfg(windows)]
pub struct Win32DriverChannel {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

// SAFETY: Device handles opened with `CreateFileW` support synchronous `DeviceIoControl` calls
// across threads when not using per-thread overlapped state.
#[cfg(windows)]
unsafe impl Send for Win32DriverChannel {}
#[cfg(windows)]
unsafe impl Sync for Win32DriverChannel {}

#[cfg(windows)]
impl Win32DriverChannel {
    /// Opens the `\\.\ProxlynDrv` control device symlink.
    pub fn open() -> Result<Self, DriverError> {
        use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, OPEN_EXISTING,
        };

        let path_w: Vec<u16> = PROXLYN_USERMODE_DEVICE_PATH
            .encode_utf16()
            .chain(core::iter::once(0))
            .collect();

        // SAFETY: `path_w` is NUL-terminated UTF-16 valid for the duration of `CreateFileW`.
        let handle = unsafe {
            CreateFileW(
                path_w.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                core::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                core::ptr::null_mut(),
            )
        };

        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return Err(DriverError::Io(io::Error::last_os_error()));
        }

        Ok(Self { handle })
    }
}

#[cfg(windows)]
impl DriverChannel for Win32DriverChannel {
    fn register_proxy_pid(&self, pid: u32) -> Result<(), DriverError> {
        use windows_sys::Win32::System::IO::DeviceIoControl;

        let mut bytes_returned: u32 = 0;
        // SAFETY: `self.handle` is valid; `pid` is a valid stack `u32` matching driver ABI.
        let ok = unsafe {
            DeviceIoControl(
                self.handle,
                IOCTL_PROXLYN_REGISTER_PROXY_PID,
                &pid as *const u32 as *const _,
                core::mem::size_of::<u32>() as u32,
                core::ptr::null_mut(),
                0,
                &mut bytes_returned,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(DriverError::Io(io::Error::last_os_error()));
        }
        Ok(())
    }

    fn set_proxy_port(&self, port_v4: u16, _port_v6: Option<u16>) -> Result<(), DriverError> {
        use windows_sys::Win32::System::IO::DeviceIoControl;

        let mut bytes_returned: u32 = 0;
        // SAFETY: `self.handle` is valid; `port_v4` is a valid stack `u16` matching driver ABI.
        let ok = unsafe {
            DeviceIoControl(
                self.handle,
                IOCTL_PROXLYN_SET_PROXY_PORT,
                &port_v4 as *const u16 as *const _,
                core::mem::size_of::<u16>() as u32,
                core::ptr::null_mut(),
                0,
                &mut bytes_returned,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(DriverError::Io(io::Error::last_os_error()));
        }
        Ok(())
    }

    fn heartbeat_and_stats(&self) -> Result<DriverStatsSnapshot, DriverError> {
        use windows_sys::Win32::System::IO::DeviceIoControl;

        let mut raw = ProxlynDriverStats::default();
        let mut bytes_returned: u32 = 0;
        let expected = core::mem::size_of::<ProxlynDriverStats>();

        // SAFETY: `self.handle` is valid; `raw` is a properly aligned `#[repr(C)]` output buffer.
        let ok = unsafe {
            DeviceIoControl(
                self.handle,
                IOCTL_PROXLYN_GET_STATISTICS,
                core::ptr::null(),
                0,
                &mut raw as *mut ProxlynDriverStats as *mut _,
                expected as u32,
                &mut bytes_returned,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(DriverError::Io(io::Error::last_os_error()));
        }
        if (bytes_returned as usize) < expected {
            return Err(DriverError::TruncatedStats {
                expected,
                actual: bytes_returned as usize,
            });
        }
        Ok(raw.into())
    }
}

#[cfg(windows)]
impl Drop for Win32DriverChannel {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;

        if !self.handle.is_null() {
            // SAFETY: `self.handle` is uniquely owned and closed once on drop.
            unsafe {
                let _ = CloseHandle(self.handle);
            }
            self.handle = core::ptr::null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{align_of, offset_of, size_of};

    // AC-SVC-001
    #[test]
    fn test_ioctl_codes_and_driver_stats_abi_match_shared_header() {
        let ctl = |dev: u32, func: u32, method: u32, access: u32| {
            (dev << 16) | (access << 14) | (func << 2) | method
        };
        const FILE_DEVICE_NETWORK: u32 = 0x12;
        assert_eq!(
            IOCTL_PROXLYN_REGISTER_PROXY_PID,
            ctl(FILE_DEVICE_NETWORK, 0x801, 0, 0)
        );
        assert_eq!(
            IOCTL_PROXLYN_SET_PROXY_PORT,
            ctl(FILE_DEVICE_NETWORK, 0x802, 0, 0)
        );
        assert_eq!(
            IOCTL_PROXLYN_GET_STATISTICS,
            ctl(FILE_DEVICE_NETWORK, 0x803, 0, 0)
        );

        assert_eq!(size_of::<ProxlynDriverStats>(), 32);
        assert_eq!(align_of::<ProxlynDriverStats>(), 8);
        assert_eq!(
            offset_of!(ProxlynDriverStats, total_connections_redirected),
            0
        );
        assert_eq!(
            offset_of!(ProxlynDriverStats, total_connections_bypassed),
            8
        );
        assert_eq!(offset_of!(ProxlynDriverStats, active_redirected_flows), 16);
        assert_eq!(offset_of!(ProxlynDriverStats, registered_proxy_pid), 20);
        assert_eq!(offset_of!(ProxlynDriverStats, local_proxy_port_v4), 24);
        assert_eq!(offset_of!(ProxlynDriverStats, local_proxy_port_v6), 26);
    }

    // AC-SVC-002
    #[test]
    fn test_wfp_callout_guids_match_driver_header() {
        assert_eq!(
            PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V4_GUID_BYTES,
            (
                0xb984_a96b,
                0xfdbd,
                0x4fc2,
                [0x92, 0xbb, 0x34, 0xf7, 0x1a, 0x17, 0x95, 0xc1],
            )
        );
        assert_eq!(
            PROXLYN_ALE_CONNECT_REDIRECT_CALLOUT_V6_GUID_BYTES,
            (
                0x8b5f_ae55,
                0x6677,
                0x4c40,
                [0xb6, 0x31, 0x0c, 0xf8, 0x79, 0xfa, 0x50, 0xe8],
            )
        );
        assert_eq!(
            PROXLYN_ALE_FLOW_ESTABLISHED_CALLOUT_V4_GUID_BYTES,
            (
                0xc4f1_a2d8,
                0x7e3b,
                0x4a91,
                [0xb5, 0xc2, 0x8d, 0x9e, 0x0f, 0x1a, 0x2b, 0x3c],
            )
        );
        assert_eq!(
            PROXLYN_ALE_FLOW_ESTABLISHED_CALLOUT_V6_GUID_BYTES,
            (
                0xd7e2_b3c9,
                0x8f4a,
                0x4b02,
                [0xc6, 0xd3, 0x9e, 0x0f, 0x1a, 0x2b, 0x3c, 0x4d],
            )
        );
    }
}
