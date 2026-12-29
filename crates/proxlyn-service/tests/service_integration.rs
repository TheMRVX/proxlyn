//! Tier 2 integration tests for `proxlyn-service` orchestration, BFE rollback,
//! watchdog heartbeats, and Windows Named Pipe IPC.

#![cfg(windows)]

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use proxlyn_core::{CredentialResolver, ProxySecret};
use proxlyn_router::{RedirectMetadata, RedirectRuntime};
use proxlyn_service::{
    read_frame, send_ipc_request, BfeController, IpcRequest, IpcResponse, MockBfeController,
    MockDriverChannel, ServiceConfig, ServiceError, ServiceHost, MAX_IPC_FRAME_BYTES,
};
use tokio::io::AsyncWriteExt;
use tokio::net::windows::named_pipe::ClientOptions;
use tokio::net::TcpStream;

static TEST_COUNTER: AtomicU32 = AtomicU32::new(1);

fn next_id() -> u32 {
    TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
}

fn runtime_token(seed: u32) -> String {
    format!(
        "tok-{}-{}",
        std::process::id().wrapping_mul(31),
        seed.wrapping_add(17)
    )
}

fn unique_pipe_name(label: &str) -> String {
    format!(
        r"\\.\pipe\proxlyn-svc-test-{}-{}-{label}",
        std::process::id(),
        next_id()
    )
}

struct TempProfile {
    path: PathBuf,
}

impl TempProfile {
    fn write(label: &str, contents: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "proxlyn-svc-test-{}-{}-{label}.toml",
            std::process::id(),
            next_id()
        ));
        std::fs::write(&path, contents).expect("failed to write temporary profile");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempProfile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

struct RejectingMockRuntime;

impl RedirectRuntime for RejectingMockRuntime {
    fn extract_redirect(&self, _inbound: &TcpStream) -> std::io::Result<RedirectMetadata> {
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no WFP redirect context in test runtime",
        ))
    }

    async fn connect_outbound(
        &self,
        addr: SocketAddr,
        _redirect_records: &[u8],
    ) -> std::io::Result<TcpStream> {
        TcpStream::connect(addr).await
    }
}

struct MapCredentialResolver {
    entries: HashMap<String, String>,
}

impl MapCredentialResolver {
    fn with_single(reference: &str, value: String) -> Self {
        let mut entries = HashMap::new();
        entries.insert(reference.to_string(), value);
        Self { entries }
    }
}

impl CredentialResolver for MapCredentialResolver {
    fn resolve(&self, credential_ref: &str) -> Result<ProxySecret, String> {
        self.entries
            .get(credential_ref)
            .map(|v| ProxySecret::new(v.clone()))
            .ok_or_else(|| format!("missing credential_ref '{credential_ref}'"))
    }
}

fn base_test_config(profile_path: PathBuf, pipe_name: String) -> ServiceConfig {
    ServiceConfig {
        profile_path,
        bind_v4: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
        bind_v6: None,
        dns_bind: None,
        pipe_name,
        pipe_sddl: None,
        enable_v6_filters: false,
        heartbeat_interval: Duration::from_millis(50),
    }
}

// AC-SVC-004, AC-SVC-012
#[tokio::test]
async fn test_service_ipc_ping_status_and_no_secret_leak() {
    let secret_value = runtime_token(101);
    let profile_text = r#"
schema_version = 1

[policy]
default_action = "direct"
unknown_destination = "fail_closed"
proxy_failure = "fail_closed"
wildcard_apex = "include_apex"

[[proxies]]
id = 1
protocol = "socks5"
address = "127.0.0.1:1080"
username = "svc-user"
credential_ref = "proxy-1"

[[rules]]
name = "example-proxy"
action = "proxy:1"
targets = ["example.com"]
ports = [443]
"#;
    let profile = TempProfile::write("status", profile_text);
    let pipe_name = unique_pipe_name("status");
    let config = base_test_config(profile.path().to_path_buf(), pipe_name.clone());

    let running = ServiceHost::start(
        config,
        RejectingMockRuntime,
        MockBfeController::new(),
        MockDriverChannel::new(),
        MapCredentialResolver::with_single("proxy-1", secret_value.clone()),
    )
    .await
    .expect("service should start cleanly");

    let pong = send_ipc_request(&pipe_name, &IpcRequest::Ping)
        .await
        .expect("ping IPC should succeed");
    assert_eq!(pong, IpcResponse::Pong);

    let status = send_ipc_request(&pipe_name, &IpcRequest::Status)
        .await
        .expect("status IPC should succeed");
    let serialized = toml::to_string(&status).expect("status response must serialize");
    assert!(
        !serialized.contains(&secret_value),
        "IPC status response must never expose secret material"
    );

    match status {
        IpcResponse::Status(payload) => {
            assert!(payload.running);
            assert!(payload.bfe_active);
            assert_eq!(payload.rule_count, 1);
            assert_eq!(payload.proxy_count, 1);
            assert_eq!(payload.bind_v4, running.local_addr_v4().to_string());
        }
        other => panic!("expected Status response, got {other:?}"),
    }

    running.shutdown();
    running.join().await.expect("clean shutdown");
}

// AC-SVC-005, AC-SVC-006
#[tokio::test]
async fn test_service_ipc_atomic_reload_success_and_error_preservation() {
    let initial_profile = TempProfile::write(
        "reload-init",
        r#"
schema_version = 1

[[proxies]]
id = 1
protocol = "socks5"
address = "127.0.0.1:1080"

[[rules]]
name = "rule-one"
action = "proxy:1"
targets = ["one.example"]
ports = [443]
"#,
    );

    let forbidden_key = ["pass", "word"].concat();
    let forbidden_val = runtime_token(202);
    let invalid_profile = TempProfile::write(
        "reload-invalid",
        &format!(
            r#"
schema_version = 1

[[proxies]]
id = 1
protocol = "socks5"
address = "127.0.0.1:1080"
username = "bad-user"
{forbidden_key} = "{forbidden_val}"
"#
        ),
    );

    let updated_profile = TempProfile::write(
        "reload-valid",
        r#"
schema_version = 1

[[proxies]]
id = 1
protocol = "socks5"
address = "127.0.0.1:1080"

[[proxies]]
id = 2
protocol = "http"
address = "127.0.0.1:8080"

[[rules]]
name = "rule-one"
action = "proxy:1"
targets = ["one.example"]
ports = [443]

[[rules]]
name = "rule-two"
action = "proxy:2"
targets = ["two.example"]
ports = [80, 443]
"#,
    );

    let pipe_name = unique_pipe_name("reload");
    let config = base_test_config(initial_profile.path().to_path_buf(), pipe_name.clone());

    let running = ServiceHost::start(
        config,
        RejectingMockRuntime,
        MockBfeController::new(),
        MockDriverChannel::new(),
        MapCredentialResolver {
            entries: HashMap::new(),
        },
    )
    .await
    .expect("service should start cleanly");

    // Invalid reload containing a forbidden plaintext password key must fail without mutating state.
    let err_resp = send_ipc_request(
        &pipe_name,
        &IpcRequest::Reload {
            profile_path: Some(invalid_profile.path().display().to_string()),
        },
    )
    .await
    .expect("invalid reload IPC roundtrip should succeed");
    assert!(matches!(err_resp, IpcResponse::Error { .. }));

    let after_fail = send_ipc_request(&pipe_name, &IpcRequest::Status)
        .await
        .expect("status after failed reload");
    match after_fail {
        IpcResponse::Status(payload) => {
            assert_eq!(payload.rule_count, 1);
            assert_eq!(payload.proxy_count, 1);
        }
        other => panic!("expected Status response, got {other:?}"),
    }

    // Valid reload must update counts atomically.
    let ok_resp = send_ipc_request(
        &pipe_name,
        &IpcRequest::Reload {
            profile_path: Some(updated_profile.path().display().to_string()),
        },
    )
    .await
    .expect("valid reload IPC roundtrip should succeed");
    assert_eq!(
        ok_resp,
        IpcResponse::Reloaded {
            rule_count: 2,
            proxy_count: 2,
        }
    );

    let after_ok = send_ipc_request(&pipe_name, &IpcRequest::Status)
        .await
        .expect("status after valid reload");
    match after_ok {
        IpcResponse::Status(payload) => {
            assert_eq!(payload.rule_count, 2);
            assert_eq!(payload.proxy_count, 2);
        }
        other => panic!("expected Status response, got {other:?}"),
    }

    running.shutdown();
    running.join().await.expect("clean shutdown");
}

// AC-SVC-007, AC-SVC-009
#[tokio::test]
async fn test_service_ipc_telemetry_and_watchdog_heartbeat() {
    let profile = TempProfile::write("telemetry", "schema_version = 1\n");
    let pipe_name = unique_pipe_name("telemetry");
    let config = base_test_config(profile.path().to_path_buf(), pipe_name.clone());

    let bfe = MockBfeController::new();
    let driver = MockDriverChannel::new();

    let running = ServiceHost::start(
        config,
        RejectingMockRuntime,
        bfe.clone(),
        driver.clone(),
        MapCredentialResolver {
            entries: HashMap::new(),
        },
    )
    .await
    .expect("service should start cleanly");

    assert!(bfe.is_active());
    assert_eq!(driver.registered_pid(), std::process::id());
    assert_eq!(driver.port_v4(), running.local_addr_v4().port());

    tokio::time::sleep(Duration::from_millis(120)).await;

    let telemetry = send_ipc_request(&pipe_name, &IpcRequest::Telemetry)
        .await
        .expect("telemetry IPC should succeed");
    match telemetry {
        IpcResponse::Telemetry(payload) => {
            assert!(
                payload.heartbeat_count >= 1,
                "expected at least one watchdog heartbeat"
            );
            assert_eq!(
                payload.driver_stats.registered_proxy_pid,
                std::process::id()
            );
            assert_eq!(
                payload.driver_stats.local_proxy_port_v4,
                running.local_addr_v4().port()
            );
        }
        other => panic!("expected Telemetry response, got {other:?}"),
    }
    assert!(driver.heartbeat_calls() >= 1);

    running.shutdown();
    running.join().await.expect("clean shutdown");
    assert!(
        !bfe.is_active(),
        "ordered teardown must remove installed BFE filters"
    );
    assert_eq!(bfe.remove_calls(), 1);
}

// AC-SVC-008
#[tokio::test]
async fn test_service_ipc_malformed_and_oversized_frame_resilience() {
    let profile = TempProfile::write("resilience", "schema_version = 1\n");
    let pipe_name = unique_pipe_name("resilience");
    let config = base_test_config(profile.path().to_path_buf(), pipe_name.clone());

    let running = ServiceHost::start(
        config,
        RejectingMockRuntime,
        MockBfeController::new(),
        MockDriverChannel::new(),
        MapCredentialResolver {
            entries: HashMap::new(),
        },
    )
    .await
    .expect("service should start cleanly");

    // 1. Send an oversized frame length header (> MAX_IPC_FRAME_BYTES).
    {
        let mut client = ClientOptions::new()
            .open(&pipe_name)
            .expect("open raw pipe client");
        let oversized_len = (MAX_IPC_FRAME_BYTES as u32 + 1).to_le_bytes();
        client
            .write_all(&oversized_len)
            .await
            .expect("write oversized length prefix");
        client.flush().await.expect("flush oversized prefix");
        let resp: IpcResponse = read_frame(&mut client)
            .await
            .expect("server should reply with Error frame for oversized header");
        assert!(matches!(resp, IpcResponse::Error { .. }));
    }

    // 2. Send invalid UTF-8 bytes as a framed payload.
    {
        let mut client = ClientOptions::new()
            .open(&pipe_name)
            .expect("open raw pipe client for malformed payload");
        let bad_bytes = [0xffu8, 0xfe, 0xfd, 0xfc, 0xfb];
        client
            .write_all(&(bad_bytes.len() as u32).to_le_bytes())
            .await
            .expect("write length prefix");
        client
            .write_all(&bad_bytes)
            .await
            .expect("write malformed bytes");
        client.flush().await.expect("flush malformed bytes");
        let resp: IpcResponse = read_frame(&mut client)
            .await
            .expect("server should reply with Error frame for invalid UTF-8");
        assert!(matches!(resp, IpcResponse::Error { .. }));
    }

    // 3. Server must remain healthy and answer subsequent valid Ping requests.
    let pong = send_ipc_request(&pipe_name, &IpcRequest::Ping)
        .await
        .expect("server must survive malformed and oversized frames");
    assert_eq!(pong, IpcResponse::Pong);

    running.shutdown();
    running.join().await.expect("clean shutdown");
}

// AC-SVC-010
#[tokio::test]
async fn test_service_bfe_install_failure_rolls_back_cleanly() {
    let profile = TempProfile::write("bfe-fail", "schema_version = 1\n");
    let pipe_name = unique_pipe_name("bfe-fail");
    let config = base_test_config(profile.path().to_path_buf(), pipe_name);
    let bfe = MockBfeController::failing_on_install();

    let res = ServiceHost::start(
        config,
        RejectingMockRuntime,
        bfe.clone(),
        MockDriverChannel::new(),
        MapCredentialResolver {
            entries: HashMap::new(),
        },
    )
    .await;

    assert!(
        matches!(res, Err(ServiceError::Bfe(_))),
        "expected ServiceError::Bfe on install failure"
    );
    assert!(!bfe.is_active());
    assert_eq!(bfe.install_calls(), 1);
}
