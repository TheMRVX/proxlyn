//! Headless Windows Service host orchestrating `LoopbackRouter`, `DnsProxyServer`,
//! `BfeController`, `DriverChannel`, watchdog heartbeats, and Named Pipe IPC.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use proxlyn_core::{
    load_rule_engine_from_file, reload_rule_engine_from_file, ConfigError, CredentialResolver,
    ProxySecret, RuleEngine,
};
use proxlyn_router::{
    DnsCorrelator, DnsCorrelatorError, DnsProxyHandle, DnsProxyServer, LoopbackRouter,
    RedirectRuntime, RouterConfig, RouterError, RouterHandle,
};
use proxlyn_secrets::CredentialManagerStore;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::bfe::{BfeController, BfeError, DriverChannel, DriverError, DriverStatsSnapshot};
use crate::ipc::{
    IpcError, IpcHandler, IpcRequest, IpcResponse, IpcServer, IpcServerHandle,
    ServiceStatusPayload, TelemetryPayload, DEFAULT_PIPE_NAME, DEFAULT_PIPE_SDDL,
};

/// Canonical Windows Service name registered with SCM.
pub const SERVICE_NAME: &str = "ProxlynService";

/// Default TOML profile path for the Windows Service.
pub const DEFAULT_PROFILE_PATH: &str = r"C:\ProgramData\Proxlyn\profile.toml";

/// Configuration for [`ServiceHost`].
#[derive(Debug, Clone)]
pub struct ServiceConfig {
    /// Path to the declarative TOML routing profile.
    pub profile_path: PathBuf,
    /// IPv4 loopback address for `LoopbackRouter`.
    pub bind_v4: SocketAddr,
    /// Optional IPv6 loopback address for `LoopbackRouter`.
    pub bind_v6: Option<SocketAddr>,
    /// Optional UDP loopback address for `DnsProxyServer`.
    pub dns_bind: Option<SocketAddr>,
    /// Named Pipe endpoint path.
    pub pipe_name: String,
    /// Optional SDDL security descriptor applied to the Named Pipe (`DEFAULT_PIPE_SDDL` in production).
    pub pipe_sddl: Option<String>,
    /// Whether to install IPv6 `ALE_CONNECT_REDIRECT_V6` BFE filters.
    pub enable_v6_filters: bool,
    /// Watchdog heartbeat polling interval for `IOCTL_PROXLYN_GET_STATISTICS`.
    pub heartbeat_interval: Duration,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            profile_path: PathBuf::from(DEFAULT_PROFILE_PATH),
            bind_v4: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 10808),
            bind_v6: None,
            dns_bind: None,
            pipe_name: DEFAULT_PIPE_NAME.to_string(),
            pipe_sddl: Some(DEFAULT_PIPE_SDDL.to_string()),
            enable_v6_filters: false,
            heartbeat_interval: Duration::from_secs(5),
        }
    }
}

/// Errors produced during service startup, orchestration, or shutdown.
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    /// Failed to load or validate the TOML profile configuration.
    #[error("Profile configuration error: {0}")]
    Config(#[from] ConfigError),

    /// Failed to bind or run `LoopbackRouter`.
    #[error("Loopback router error: {0}")]
    Router(#[from] RouterError),

    /// Failed to bind or run `DnsProxyServer`.
    #[error("DNS proxy error: {0}")]
    Dns(#[from] DnsCorrelatorError),

    /// Failed to install or remove BFE filters.
    #[error("BFE filter error: {0}")]
    Bfe(#[from] BfeError),

    /// Failed to communicate with `\\.\ProxlynDrv`.
    #[error("Driver channel error: {0}")]
    Driver(#[from] DriverError),

    /// Failed to start or run Named Pipe IPC.
    #[error("IPC error: {0}")]
    Ipc(#[from] IpcError),

    /// Windows SCM registration or dispatcher error.
    #[error("Windows SCM error: {0}")]
    Scm(String),
}

/// Credential resolver backed by `proxlyn-secrets` Windows Credential Manager.
#[derive(Debug, Clone, Default)]
pub struct ServiceCredentialResolver {
    credman: CredentialManagerStore,
}

impl ServiceCredentialResolver {
    /// Creates a new resolver using the default `Proxlyn/proxy` Credential Manager prefix.
    pub fn new() -> Self {
        Self {
            credman: CredentialManagerStore::new(),
        }
    }
}

impl CredentialResolver for ServiceCredentialResolver {
    fn resolve(&self, credential_ref: &str) -> Result<ProxySecret, String> {
        match self.credman.get_proxy_password(credential_ref) {
            Ok(Some((_username, secret))) => Ok(secret),
            Ok(None) => Err(format!(
                "credential '{credential_ref}' not found in Windows Credential Manager"
            )),
            Err(err) => Err(err.to_string()),
        }
    }
}

struct SharedServiceState {
    started_at: Instant,
    running: AtomicBool,
    profile_path: Mutex<PathBuf>,
    bind_v4: SocketAddr,
    bind_v6: Option<SocketAddr>,
    dns_bind: Option<SocketAddr>,
    engine: Arc<RwLock<RuleEngine>>,
    correlator: DnsCorrelator,
    bfe_active: AtomicBool,
    heartbeat_count: AtomicU64,
    last_stats: Mutex<DriverStatsSnapshot>,
    cred_resolver: Arc<dyn CredentialResolver + Send + Sync>,
}

struct ServiceIpcHandler {
    state: Arc<SharedServiceState>,
}

impl IpcHandler for ServiceIpcHandler {
    fn handle(&self, req: IpcRequest) -> IpcResponse {
        match req {
            IpcRequest::Ping => IpcResponse::Pong,
            IpcRequest::Status => {
                let (rule_count, proxy_count) = self
                    .state
                    .engine
                    .read()
                    .map(|e| (e.rules().len(), e.proxy_registry().count()))
                    .unwrap_or((0, 0));
                let profile_path = self
                    .state
                    .profile_path
                    .lock()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();

                IpcResponse::Status(ServiceStatusPayload {
                    version: env!("CARGO_PKG_VERSION").to_string(),
                    running: self.state.running.load(Ordering::Acquire),
                    bind_v4: self.state.bind_v4.to_string(),
                    bind_v6: self.state.bind_v6.map(|a| a.to_string()),
                    dns_bind: self.state.dns_bind.map(|a| a.to_string()),
                    rule_count,
                    proxy_count,
                    bfe_active: self.state.bfe_active.load(Ordering::Acquire),
                    uptime_secs: self.state.started_at.elapsed().as_secs(),
                    profile_path,
                })
            }
            IpcRequest::Reload { profile_path } => {
                let target_path = match profile_path {
                    Some(p) => PathBuf::from(p),
                    None => self.state.profile_path.lock().unwrap().clone(),
                };

                let reload_res = {
                    match self.state.engine.write() {
                        Ok(mut guard) => reload_rule_engine_from_file(
                            &mut guard,
                            &target_path,
                            self.state.cred_resolver.as_ref(),
                        )
                        .map(|()| (guard.rules().len(), guard.proxy_registry().count()))
                        .map_err(|e| e.to_string()),
                        Err(_) => Err("RuleEngine lock poisoned".to_string()),
                    }
                };

                match reload_res {
                    Ok((rule_count, proxy_count)) => {
                        if let Ok(mut p) = self.state.profile_path.lock() {
                            *p = target_path;
                        }
                        IpcResponse::Reloaded {
                            rule_count,
                            proxy_count,
                        }
                    }
                    Err(message) => IpcResponse::Error { message },
                }
            }
            IpcRequest::Telemetry => {
                let driver_stats = self.state.last_stats.lock().map(|s| *s).unwrap_or_default();
                IpcResponse::Telemetry(TelemetryPayload {
                    driver_stats,
                    heartbeat_count: self.state.heartbeat_count.load(Ordering::Acquire),
                    dns_cache_entries: self.state.correlator.len(),
                })
            }
        }
    }
}

/// Running handle for an active [`ServiceHost`].
pub struct RunningService {
    local_addr_v4: SocketAddr,
    local_addr_v6: Option<SocketAddr>,
    dns_addr: Option<SocketAddr>,
    pipe_name: String,
    state: Arc<SharedServiceState>,
    router: RouterHandle,
    dns: Option<DnsProxyHandle>,
    ipc: IpcServerHandle,
    bfe: Arc<Mutex<Box<dyn BfeController>>>,
    heartbeat_shutdown_tx: watch::Sender<bool>,
    heartbeat_task: JoinHandle<()>,
}

impl RunningService {
    /// Returns the bound IPv4 loopback address of `LoopbackRouter`.
    pub fn local_addr_v4(&self) -> SocketAddr {
        self.local_addr_v4
    }

    /// Returns the bound IPv6 loopback address of `LoopbackRouter`, if enabled.
    pub fn local_addr_v6(&self) -> Option<SocketAddr> {
        self.local_addr_v6
    }

    /// Returns the bound UDP DNS responder address, if enabled.
    pub fn dns_addr(&self) -> Option<SocketAddr> {
        self.dns_addr
    }

    /// Returns the Named Pipe path serving control IPC.
    pub fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    /// Signals all service subsystems to begin graceful shutdown.
    pub fn shutdown(&self) {
        self.state.running.store(false, Ordering::Release);
        let _ = self.heartbeat_shutdown_tx.send(true);
        self.ipc.shutdown();
        self.router.shutdown();
        if let Some(dns) = &self.dns {
            dns.shutdown();
        }
    }

    /// Performs ordered teardown: IPC -> heartbeat -> BFE filter removal -> router -> DNS.
    pub async fn join(self) -> Result<(), ServiceError> {
        self.ipc.shutdown();
        let _ = self.ipc.join().await;

        let _ = self.heartbeat_shutdown_tx.send(true);
        let _ = self.heartbeat_task.await;

        if let Ok(mut bfe) = self.bfe.lock() {
            if let Err(err) = bfe.remove_redirect_filters() {
                tracing::warn!(error = %err, "Failed to remove BFE filters during shutdown");
            }
            self.state
                .bfe_active
                .store(bfe.is_active(), Ordering::Release);
        }

        let router_res = self.router.join().await;
        if let Some(dns) = self.dns {
            let _ = dns.join().await;
        }
        router_res?;
        Ok(())
    }
}

/// Orchestrates startup, watchdog heartbeat, Named Pipe IPC, and ordered teardown.
pub struct ServiceHost;

impl ServiceHost {
    /// Starts all service subsystems, rolling back cleanly if BFE installation fails.
    pub async fn start<R, B, D, C>(
        config: ServiceConfig,
        runtime: R,
        mut bfe: B,
        driver: D,
        cred_resolver: C,
    ) -> Result<RunningService, ServiceError>
    where
        R: RedirectRuntime,
        B: BfeController + 'static,
        D: DriverChannel + 'static,
        C: CredentialResolver + Send + Sync + 'static,
    {
        let cred_resolver: Arc<dyn CredentialResolver + Send + Sync> = Arc::new(cred_resolver);
        let engine = load_rule_engine_from_file(&config.profile_path, cred_resolver.as_ref())?;

        let correlator = DnsCorrelator::with_defaults();
        let dns = match config.dns_bind {
            Some(addr) => Some(
                DnsProxyServer::bind(addr, correlator.clone())
                    .await?
                    .spawn(),
            ),
            None => None,
        };
        let dns_addr = dns.as_ref().map(|d| d.local_addr());

        let router_cfg = RouterConfig {
            bind_v4: config.bind_v4,
            bind_v6: config.bind_v6,
            ..RouterConfig::default()
        };
        let router =
            match LoopbackRouter::bind(router_cfg, engine, runtime, correlator.clone()).await {
                Ok(r) => r.spawn(),
                Err(err) => {
                    if let Some(d) = dns {
                        d.shutdown();
                        let _ = d.join().await;
                    }
                    return Err(ServiceError::Router(err));
                }
            };

        let local_addr_v4 = router.local_addr_v4();
        let local_addr_v6 = router.local_addr_v6();

        if let Err(err) = driver.register_proxy_pid(std::process::id()) {
            tracing::warn!(error = %err, "Failed to register proxy PID with driver");
        }
        if let Err(err) =
            driver.set_proxy_port(local_addr_v4.port(), local_addr_v6.map(|a| a.port()))
        {
            tracing::warn!(error = %err, "Failed to configure proxy port on driver");
        }

        if let Err(err) = bfe.install_redirect_filters(config.enable_v6_filters) {
            router.shutdown();
            let _ = router.join().await;
            if let Some(d) = dns {
                d.shutdown();
                let _ = d.join().await;
            }
            return Err(ServiceError::Bfe(err));
        }

        let bfe_active = bfe.is_active();
        let bfe_arc: Arc<Mutex<Box<dyn BfeController>>> = Arc::new(Mutex::new(Box::new(bfe)));

        let state = Arc::new(SharedServiceState {
            started_at: Instant::now(),
            running: AtomicBool::new(true),
            profile_path: Mutex::new(config.profile_path.clone()),
            bind_v4: local_addr_v4,
            bind_v6: local_addr_v6,
            dns_bind: dns_addr,
            engine: router.rule_engine_handle(),
            correlator,
            bfe_active: AtomicBool::new(bfe_active),
            heartbeat_count: AtomicU64::new(0),
            last_stats: Mutex::new(DriverStatsSnapshot::default()),
            cred_resolver,
        });

        let (hb_tx, mut hb_rx) = watch::channel(false);
        let hb_state = Arc::clone(&state);
        let hb_interval = config.heartbeat_interval;
        let driver = Arc::new(driver);
        let heartbeat_task = tokio::spawn(async move {
            loop {
                match driver.heartbeat_and_stats() {
                    Ok(stats) => {
                        if let Ok(mut s) = hb_state.last_stats.lock() {
                            *s = stats;
                        }
                        hb_state.heartbeat_count.fetch_add(1, Ordering::Release);
                    }
                    Err(err) => {
                        tracing::debug!(error = %err, "Watchdog heartbeat skipped/failed");
                    }
                }

                tokio::select! {
                    changed = hb_rx.changed() => {
                        if changed.is_err() || *hb_rx.borrow() {
                            break;
                        }
                    }
                    () = tokio::time::sleep(hb_interval) => {}
                }
            }
        });

        let ipc = match IpcServer::spawn(
            config.pipe_name.clone(),
            config.pipe_sddl.clone(),
            ServiceIpcHandler {
                state: Arc::clone(&state),
            },
        ) {
            Ok(srv) => srv,
            Err(err) => {
                let _ = hb_tx.send(true);
                let _ = heartbeat_task.await;
                if let Ok(mut b) = bfe_arc.lock() {
                    let _ = b.remove_redirect_filters();
                }
                router.shutdown();
                let _ = router.join().await;
                if let Some(d) = dns {
                    d.shutdown();
                    let _ = d.join().await;
                }
                return Err(ServiceError::Ipc(err));
            }
        };

        Ok(RunningService {
            local_addr_v4,
            local_addr_v6,
            dns_addr,
            pipe_name: config.pipe_name,
            state,
            router,
            dns,
            ipc,
            bfe: bfe_arc,
            heartbeat_shutdown_tx: hb_tx,
            heartbeat_task,
        })
    }
}

/// Runs the service in foreground console mode until Ctrl+C is received.
pub async fn run_console_service(
    config: ServiceConfig,
    mock_wfp: bool,
) -> Result<(), ServiceError> {
    use crate::bfe::{MockBfeController, MockDriverChannel};
    use proxlyn_router::{RedirectMetadata, RedirectRuntime};

    struct RejectingMockRuntime;
    impl RedirectRuntime for RejectingMockRuntime {
        fn extract_redirect(
            &self,
            _inbound: &tokio::net::TcpStream,
        ) -> std::io::Result<RedirectMetadata> {
            Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "mock WFP runtime active; no driver redirect context available",
            ))
        }

        async fn connect_outbound(
            &self,
            addr: SocketAddr,
            _redirect_records: &[u8],
        ) -> std::io::Result<tokio::net::TcpStream> {
            tokio::net::TcpStream::connect(addr).await
        }
    }

    let running = if mock_wfp {
        ServiceHost::start(
            config,
            RejectingMockRuntime,
            MockBfeController::new(),
            MockDriverChannel::new(),
            ServiceCredentialResolver::new(),
        )
        .await?
    } else {
        #[cfg(windows)]
        {
            let bfe = crate::bfe::Win32BfeController::open()?;
            let driver = crate::bfe::Win32DriverChannel::open()?;
            ServiceHost::start(
                config,
                proxlyn_router::WfpRedirectRuntime,
                bfe,
                driver,
                ServiceCredentialResolver::new(),
            )
            .await?
        }
        #[cfg(not(windows))]
        {
            return Err(ServiceError::Scm(
                "live WFP mode is supported on Windows only".to_string(),
            ));
        }
    };

    tracing::info!(
        bind_v4 = %running.local_addr_v4(),
        pipe = %running.pipe_name(),
        "Proxlyn service running in console mode (press Ctrl+C to stop)"
    );

    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Shutdown signal received; stopping service");
    running.shutdown();
    running.join().await
}

#[cfg(windows)]
struct ScmGlobalState {
    config: Option<ServiceConfig>,
    status_handle: windows_sys::Win32::System::Services::SERVICE_STATUS_HANDLE,
    stop_tx: Option<watch::Sender<bool>>,
}

#[cfg(windows)]
// SAFETY: Accessed strictly under `SCM_STATE` mutex.
unsafe impl Send for ScmGlobalState {}

#[cfg(windows)]
static SCM_STATE: Mutex<ScmGlobalState> = Mutex::new(ScmGlobalState {
    config: None,
    status_handle: core::ptr::null_mut(),
    stop_tx: None,
});

#[cfg(windows)]
fn set_scm_status(state: u32, controls_accepted: u32, win32_exit_code: u32) {
    use windows_sys::Win32::System::Services::{
        SetServiceStatus, SERVICE_STATUS, SERVICE_WIN32_OWN_PROCESS,
    };

    let handle = SCM_STATE
        .lock()
        .map(|s| s.status_handle)
        .unwrap_or(core::ptr::null_mut());
    if handle.is_null() {
        return;
    }

    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: controls_accepted,
        dwWin32ExitCode: win32_exit_code,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        dwWaitHint: 0,
    };
    // SAFETY: `handle` is registered by `RegisterServiceCtrlHandlerExW`; `status` is valid stack data.
    unsafe {
        let _ = SetServiceStatus(handle, &status);
    }
}

#[cfg(windows)]
unsafe extern "system" fn scm_control_handler(
    control: u32,
    _event_type: u32,
    _event_data: *mut core::ffi::c_void,
    _context: *mut core::ffi::c_void,
) -> u32 {
    use windows_sys::Win32::Foundation::NO_ERROR;
    use windows_sys::Win32::System::Services::{
        SERVICE_CONTROL_INTERROGATE, SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP,
        SERVICE_STOP_PENDING,
    };

    match control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            set_scm_status(SERVICE_STOP_PENDING, 0, 0);
            if let Ok(state) = SCM_STATE.lock() {
                if let Some(tx) = &state.stop_tx {
                    let _ = tx.send(true);
                }
            }
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR,
        _ => NO_ERROR,
    }
}

#[cfg(windows)]
unsafe extern "system" fn scm_service_main(_arg_count: u32, _arg_vectors: *mut *mut u16) {
    use windows_sys::Win32::System::Services::{
        RegisterServiceCtrlHandlerExW, SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP,
        SERVICE_RUNNING, SERVICE_START_PENDING, SERVICE_STOPPED,
    };

    let name_w: Vec<u16> = SERVICE_NAME
        .encode_utf16()
        .chain(core::iter::once(0))
        .collect();
    // SAFETY: `name_w` is NUL-terminated UTF-16 valid during the call.
    let handle = unsafe {
        RegisterServiceCtrlHandlerExW(
            name_w.as_ptr(),
            Some(scm_control_handler),
            core::ptr::null(),
        )
    };
    if handle.is_null() {
        return;
    }

    let (stop_tx, mut stop_rx) = watch::channel(false);
    let config = {
        let Ok(mut state) = SCM_STATE.lock() else {
            return;
        };
        state.status_handle = handle;
        state.stop_tx = Some(stop_tx);
        state.config.take().unwrap_or_default()
    };

    set_scm_status(SERVICE_START_PENDING, 0, 0);

    let rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(_) => {
            set_scm_status(SERVICE_STOPPED, 0, 1);
            return;
        }
    };

    let exit_code = rt.block_on(async move {
        let bfe = match crate::bfe::Win32BfeController::open() {
            Ok(b) => b,
            Err(err) => {
                tracing::error!(error = %err, "Failed to open BFE engine session");
                return 1;
            }
        };
        let driver = match crate::bfe::Win32DriverChannel::open() {
            Ok(d) => d,
            Err(err) => {
                tracing::error!(error = %err, "Failed to open ProxlynDrv device");
                return 1;
            }
        };

        let running = match ServiceHost::start(
            config,
            proxlyn_router::WfpRedirectRuntime,
            bfe,
            driver,
            ServiceCredentialResolver::new(),
        )
        .await
        {
            Ok(r) => r,
            Err(err) => {
                tracing::error!(error = %err, "Failed to start ProxlynService");
                return 1;
            }
        };

        set_scm_status(
            SERVICE_RUNNING,
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN,
            0,
        );

        while !*stop_rx.borrow() {
            if stop_rx.changed().await.is_err() {
                break;
            }
        }

        running.shutdown();
        if let Err(err) = running.join().await {
            tracing::error!(error = %err, "Error during ProxlynService shutdown");
            return 1;
        }
        0
    });

    set_scm_status(SERVICE_STOPPED, 0, exit_code);
}

/// Registers and dispatches `ProxlynService` with the Windows Service Control Manager.
#[cfg(windows)]
pub fn run_windows_service(config: ServiceConfig) -> Result<(), ServiceError> {
    use windows_sys::Win32::System::Services::{StartServiceCtrlDispatcherW, SERVICE_TABLE_ENTRYW};

    if let Ok(mut state) = SCM_STATE.lock() {
        state.config = Some(config);
    }

    let mut name_w: Vec<u16> = SERVICE_NAME
        .encode_utf16()
        .chain(core::iter::once(0))
        .collect();
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: name_w.as_mut_ptr(),
            lpServiceProc: Some(scm_service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: core::ptr::null_mut(),
            lpServiceProc: None,
        },
    ];

    // SAFETY: `table` is NULL-terminated and `name_w` lives until dispatcher returns.
    let ok = unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) };
    if ok == 0 {
        return Err(ServiceError::Scm(
            std::io::Error::last_os_error().to_string(),
        ));
    }
    Ok(())
}
