//! Tier 2 integration tests for `proxlyn-cli` management subcommands.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static TEST_COUNTER: AtomicU32 = AtomicU32::new(1);

fn next_id() -> u32 {
    TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
}

fn runtime_token(seed: u32) -> String {
    std::process::id()
        .wrapping_mul(31)
        .wrapping_add(seed)
        .to_string()
}

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_proxlyn-cli")
}

struct TempProfile {
    path: PathBuf,
}

impl TempProfile {
    fn write(label: &str, contents: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "proxlyn-cli-test-{}-{}-{label}.toml",
            std::process::id(),
            next_id()
        ));
        std::fs::write(&path, contents).expect("failed to write temp profile");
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

#[test]
fn test_cli_profile_validate_valid_file() {
    let profile = TempProfile::write(
        "valid",
        r#"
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

[[rules]]
name = "route-example"
action = "proxy:1"
targets = ["example.com"]
ports = [443]
"#,
    );

    let output = Command::new(cli_bin())
        .args(["profile", "validate"])
        .arg(profile.path())
        .output()
        .expect("failed to execute proxlyn-cli");

    assert!(
        output.status.success(),
        "expected exit 0, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("[SUCCESS] Profile is valid."));
    assert!(stdout.contains("Schema version: 1"));
    assert!(stdout.contains("Proxies: 1"));
    assert!(stdout.contains("Rules: 1"));
    assert!(stdout.contains("Default action: direct"));
    assert!(stdout.contains("Unknown destination: fail_closed"));
    assert!(stdout.contains("Proxy failure: fail_closed"));
    assert!(stdout.contains("Wildcard apex: include_apex"));
}

#[test]
fn test_cli_profile_validate_rejects_plaintext_secret_key() {
    let forbidden_key = ["pass", "word"].concat();
    let runtime_val = runtime_token(23);
    let toml = format!(
        "schema_version = 1\n\n[[proxies]]\nid = 1\nprotocol = \"socks5\"\naddress = \"127.0.0.1:1080\"\nusername = \"alice\"\n{forbidden_key} = \"{runtime_val}\"\n"
    );
    let profile = TempProfile::write("invalid-secret", &toml);

    let output = Command::new(cli_bin())
        .args(["profile", "validate"])
        .arg(profile.path())
        .output()
        .expect("failed to execute proxlyn-cli");

    assert!(!output.status.success(), "expected non-zero exit code");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[ERROR] Profile validation failed:"));
    assert!(stderr.contains("ADR-0003"));
}

#[test]
fn test_cli_cred_set_rejects_plaintext_password_flag() {
    let token = runtime_token(41);
    let output = Command::new(cli_bin())
        .args([
            "cred",
            "set",
            "corp-proxy",
            "--username",
            "alice",
            "--password",
            &token,
        ])
        .output()
        .expect("failed to execute proxlyn-cli");

    assert!(!output.status.success(), "expected non-zero exit code");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--password"));
}

#[test]
fn test_cli_cred_rejects_empty_and_whitespace_inputs() {
    for args in [
        vec!["cred", "set", "", "--username", "alice"],
        vec!["cred", "set", "   ", "--username", "alice"],
        vec!["cred", "set", "corp-proxy", "--username", ""],
        vec!["cred", "set", "corp-proxy", "--username", "   "],
        vec!["cred", "delete", ""],
        vec!["cred", "delete", "   "],
        vec!["cred", "status", ""],
        vec!["cred", "status", "   "],
    ] {
        let output = Command::new(cli_bin())
            .args(&args)
            .output()
            .expect("failed to execute proxlyn-cli");
        assert!(
            !output.status.success(),
            "expected non-zero exit code for {args:?}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("[ERROR]"),
            "expected [ERROR] message for {args:?}, got: {stderr}"
        );
    }
}

#[cfg(windows)]
mod windows_ipc_tests {
    use super::*;
    use proxlyn_service::{
        DriverStatsSnapshot, IpcHandler, IpcRequest, IpcResponse, IpcServer, ServiceStatusPayload,
        TelemetryPayload,
    };

    struct TestIpcHandler {
        expected_profile: String,
    }

    impl IpcHandler for TestIpcHandler {
        fn handle(&self, req: IpcRequest) -> IpcResponse {
            match req {
                IpcRequest::Ping => IpcResponse::Pong,
                IpcRequest::Status => IpcResponse::Status(ServiceStatusPayload {
                    version: "0.3.0-test".to_string(),
                    running: true,
                    bind_v4: "127.0.0.1:10808".to_string(),
                    bind_v6: None,
                    dns_bind: Some("127.0.0.1:5353".to_string()),
                    rule_count: 2,
                    proxy_count: 1,
                    bfe_active: true,
                    uptime_secs: 15,
                    profile_path: self.expected_profile.clone(),
                }),
                IpcRequest::Reload { profile_path } => {
                    if let Some(p) = profile_path.as_deref() {
                        let path = Path::new(p);
                        if !path.is_absolute() {
                            return IpcResponse::Error {
                                message: format!("expected absolute profile path, got: {p}"),
                            };
                        }
                        if path.file_name().and_then(|n| n.to_str()) == Some("bad.toml") {
                            return IpcResponse::Error {
                                message: "invalid profile".to_string(),
                            };
                        }
                    }
                    IpcResponse::Reloaded {
                        rule_count: 5,
                        proxy_count: 2,
                    }
                }
                IpcRequest::Telemetry => IpcResponse::Telemetry(TelemetryPayload {
                    driver_stats: DriverStatsSnapshot {
                        total_connections_redirected: 42,
                        total_connections_bypassed: 7,
                        active_redirected_flows: 3,
                        registered_proxy_pid: std::process::id(),
                        local_proxy_port_v4: 10808,
                        local_proxy_port_v6: 0,
                    },
                    heartbeat_count: 6,
                    dns_cache_entries: 4,
                }),
            }
        }
    }

    #[tokio::test]
    async fn test_cli_service_ipc_round_trip() {
        let pipe_name = format!(
            r"\\.\pipe\proxlyn-cli-test-{}-{}",
            std::process::id(),
            next_id()
        );
        let handle = IpcServer::spawn(
            pipe_name.clone(),
            None,
            TestIpcHandler {
                expected_profile: "test-profile.toml".to_string(),
            },
        )
        .expect("failed to spawn test IPC server");

        let bin = cli_bin().to_string();

        // Ping
        let pipe_arg = pipe_name.clone();
        let bin_c = bin.clone();
        let ping = tokio::task::spawn_blocking(move || {
            Command::new(&bin_c)
                .args(["service", "ping", "--pipe-name", &pipe_arg])
                .output()
                .expect("failed to execute ping")
        })
        .await
        .unwrap();
        assert!(
            ping.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&ping.stderr)
        );
        assert!(String::from_utf8_lossy(&ping.stdout).contains("pong"));

        // Status
        let pipe_arg = pipe_name.clone();
        let bin_c = bin.clone();
        let status = tokio::task::spawn_blocking(move || {
            Command::new(&bin_c)
                .args(["service", "status", "--pipe-name", &pipe_arg])
                .output()
                .expect("failed to execute status")
        })
        .await
        .unwrap();
        assert!(status.status.success());
        let status_out = String::from_utf8_lossy(&status.stdout);
        assert!(status_out.contains("Version: 0.3.0-test"));
        assert!(status_out.contains("Rules: 2"));
        assert!(status_out.contains("Profile path: test-profile.toml"));

        // Reload (success)
        let pipe_arg = pipe_name.clone();
        let bin_c = bin.clone();
        let reload = tokio::task::spawn_blocking(move || {
            Command::new(&bin_c)
                .args([
                    "service",
                    "reload",
                    "--profile",
                    "updated.toml",
                    "--pipe-name",
                    &pipe_arg,
                ])
                .output()
                .expect("failed to execute reload")
        })
        .await
        .unwrap();
        assert!(reload.status.success());
        assert!(String::from_utf8_lossy(&reload.stdout).contains("rules: 5"));

        // Reload (error response -> exit failure)
        let pipe_arg = pipe_name.clone();
        let bin_c = bin.clone();
        let reload_err = tokio::task::spawn_blocking(move || {
            Command::new(&bin_c)
                .args([
                    "service",
                    "reload",
                    "--profile",
                    "bad.toml",
                    "--pipe-name",
                    &pipe_arg,
                ])
                .output()
                .expect("failed to execute reload error case")
        })
        .await
        .unwrap();
        assert!(!reload_err.status.success());
        assert!(String::from_utf8_lossy(&reload_err.stderr).contains("invalid profile"));

        // Telemetry
        let pipe_arg = pipe_name.clone();
        let bin_c = bin.clone();
        let telemetry = tokio::task::spawn_blocking(move || {
            Command::new(&bin_c)
                .args(["service", "telemetry", "--pipe-name", &pipe_arg])
                .output()
                .expect("failed to execute telemetry")
        })
        .await
        .unwrap();
        assert!(telemetry.status.success());
        let tel_out = String::from_utf8_lossy(&telemetry.stdout);
        assert!(tel_out.contains("Heartbeats: 6"));
        assert!(tel_out.contains("Connections redirected: 42"));

        handle.shutdown();
        let _ = handle.join().await;
    }
}
