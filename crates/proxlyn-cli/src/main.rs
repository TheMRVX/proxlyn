//! Proxlyn Command Line Interface
//!
//! Diagnostic and testing utility for Proxlyn proxy routing.

use std::io::{BufRead, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand, ValueEnum};
use proxlyn_core::{
    HttpConnectClient, ProfileConfig, ProxyClient, ProxyConfig, ProxyProtocol, ProxySecret,
    Socks5Client, TargetAddr,
};
use proxlyn_secrets::CredentialManagerStore;
use proxlyn_service::{IpcRequest, IpcResponse, DEFAULT_PIPE_NAME};
use tokio::net::TcpStream;
use tokio::time::timeout;
use zeroize::Zeroizing;

#[derive(Parser, Debug)]
#[command(name = "proxlyn")]
#[command(about = "Native Windows application proxy router", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

/// Supported upstream proxy protocols for the CLI.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
enum CliProtocol {
    /// Upstream SOCKS5 proxy (RFC 1928 / RFC 1929)
    Socks5,
    /// Upstream HTTP CONNECT proxy (RFC 9110 / RFC 9112)
    Http,
}

impl From<CliProtocol> for ProxyProtocol {
    fn from(value: CliProtocol) -> Self {
        match value {
            CliProtocol::Socks5 => ProxyProtocol::Socks5,
            CliProtocol::Http => ProxyProtocol::HttpConnect,
        }
    }
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Print version and environment diagnostic information
    Version,

    /// Test connectivity and handshake through an upstream proxy
    TestProxy {
        /// Upstream proxy address (e.g. 127.0.0.1:1080 or proxy.example.com:1080)
        #[arg(long, short)]
        proxy: String,

        /// Target destination address (e.g. 1.1.1.1:80 or api.github.com:443)
        #[arg(long, short)]
        target: String,

        /// Upstream proxy protocol (socks5 or http)
        #[arg(long, value_enum, default_value_t = CliProtocol::Socks5)]
        protocol: CliProtocol,

        /// Optional username for proxy authentication (SOCKS5 or HTTP CONNECT Basic)
        #[arg(long)]
        username: Option<String>,

        /// Read proxy password from standard input (trims trailing CR/LF)
        #[arg(long)]
        password_stdin: bool,

        /// Connection and handshake timeout in seconds
        #[arg(long, default_value_t = 10)]
        timeout_secs: u64,
    },

    /// Validate and inspect declarative TOML routing profiles
    Profile {
        #[command(subcommand)]
        command: ProfileCommands,
    },

    /// Manage proxy credentials in Windows Credential Manager
    Cred {
        #[command(subcommand)]
        command: CredCommands,
    },

    /// Communicate with the running Proxlyn Windows Service over Named Pipe IPC
    Service {
        /// Override Named Pipe endpoint path
        #[arg(long, global = true, default_value = DEFAULT_PIPE_NAME)]
        pipe_name: String,

        #[command(subcommand)]
        command: ServiceCommands,
    },
}

#[derive(Subcommand, Debug)]
enum ProfileCommands {
    /// Validate a TOML profile file without requiring live credentials
    Validate {
        /// Path to the TOML profile file
        path: PathBuf,
    },
}

#[derive(Subcommand, Debug)]
enum CredCommands {
    /// Store or update credentials for a proxy ID in Windows Credential Manager
    Set {
        /// Proxy identifier matching `credential_ref` in the TOML profile
        proxy_id: String,

        /// Username for upstream proxy authentication
        #[arg(long)]
        username: String,

        /// Read proxy password from standard input (trims trailing CR/LF)
        #[arg(long)]
        password_stdin: bool,
    },

    /// Delete stored credentials for a proxy ID from Windows Credential Manager
    Delete {
        /// Proxy identifier to remove
        proxy_id: String,
    },

    /// Check whether credentials exist for a proxy ID (never prints the password)
    Status {
        /// Proxy identifier to inspect
        proxy_id: String,
    },
}

#[derive(Subcommand, Debug)]
enum ServiceCommands {
    /// Send a lightweight health check ping to the service
    Ping,

    /// Query runtime status from the service
    Status,

    /// Trigger an atomic TOML profile reload inside the service
    Reload {
        /// Optional override path to a TOML profile file
        #[arg(long)]
        profile: Option<PathBuf>,
    },

    /// Query driver statistics, heartbeat count, and DNS cache size
    Telemetry,
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    match cli.command {
        Commands::Version => {
            println!("Proxlyn CLI v{}", env!("CARGO_PKG_VERSION"));
            println!("Proxlyn Core v{}", proxlyn_core::version());
            ExitCode::SUCCESS
        }
        Commands::TestProxy {
            proxy,
            target,
            protocol,
            username,
            password_stdin,
            timeout_secs,
        } => {
            let effective_password =
                match resolve_proxy_password(username.as_deref(), password_stdin, &proxy) {
                    Ok(secret) => secret,
                    Err(err) => {
                        eprintln!("[ERROR] {err}");
                        return ExitCode::FAILURE;
                    }
                };

            match run_test_proxy(
                proxy,
                target,
                protocol.into(),
                username,
                effective_password,
                timeout_secs,
            )
            .await
            {
                Ok(latency) => {
                    println!("[SUCCESS] Upstream proxy verification succeeded.");
                    println!(
                        "Handshake latency: {:.2} ms",
                        latency.as_secs_f64() * 1000.0
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("[ERROR] Proxy verification failed: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Profile { command } => match command {
            ProfileCommands::Validate { path } => match run_profile_validate(&path) {
                Ok(output) => {
                    println!("{output}");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("[ERROR] Profile validation failed: {err}");
                    ExitCode::FAILURE
                }
            },
        },
        Commands::Cred { command } => {
            let store = CredentialManagerStore::new();
            match command {
                CredCommands::Set {
                    proxy_id,
                    username,
                    password_stdin,
                } => {
                    if let Err(err) = validate_non_empty("Proxy ID", &proxy_id)
                        .and_then(|()| validate_non_empty("Username", &username))
                    {
                        eprintln!("[ERROR] {err}");
                        return ExitCode::FAILURE;
                    }
                    let secret =
                        match resolve_proxy_password(Some(&username), password_stdin, &proxy_id) {
                            Ok(Some(secret)) => secret,
                            Ok(None) => {
                                eprintln!(
                                    "[ERROR] Proxy password is required for proxy '{proxy_id}'."
                                );
                                return ExitCode::FAILURE;
                            }
                            Err(err) => {
                                eprintln!("[ERROR] {err}");
                                return ExitCode::FAILURE;
                            }
                        };
                    match run_cred_set(&store, &proxy_id, &username, &secret) {
                        Ok(output) => {
                            println!("{output}");
                            ExitCode::SUCCESS
                        }
                        Err(err) => {
                            eprintln!("[ERROR] {err}");
                            ExitCode::FAILURE
                        }
                    }
                }
                CredCommands::Delete { proxy_id } => match run_cred_delete(&store, &proxy_id) {
                    Ok(output) => {
                        println!("{output}");
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("[ERROR] {err}");
                        ExitCode::FAILURE
                    }
                },
                CredCommands::Status { proxy_id } => match run_cred_status(&store, &proxy_id) {
                    Ok(output) => {
                        println!("{output}");
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("[ERROR] {err}");
                        ExitCode::FAILURE
                    }
                },
            }
        }
        Commands::Service { pipe_name, command } => {
            let request = match command {
                ServiceCommands::Ping => IpcRequest::Ping,
                ServiceCommands::Status => IpcRequest::Status,
                ServiceCommands::Reload { profile } => {
                    let profile_path = match resolve_reload_profile_path(profile) {
                        Ok(path) => path,
                        Err(err) => {
                            eprintln!("[ERROR] {err}");
                            return ExitCode::FAILURE;
                        }
                    };
                    IpcRequest::Reload { profile_path }
                }
                ServiceCommands::Telemetry => IpcRequest::Telemetry,
            };

            match run_service_command(&pipe_name, request).await {
                Ok(output) => {
                    println!("{output}");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("[ERROR] {err}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

fn run_profile_validate(path: &Path) -> Result<String, String> {
    let profile = ProfileConfig::validate_file(path).map_err(|e| e.to_string())?;
    Ok(format!(
        "[SUCCESS] Profile is valid.\n\
         Schema version: {}\n\
         Proxies: {}\n\
         Rules: {}\n\
         Default action: {}\n\
         Unknown destination: {}\n\
         Proxy failure: {}\n\
         Wildcard apex: {}",
        profile.schema_version,
        profile.proxies.len(),
        profile.rules.len(),
        profile.policy.default_action,
        profile.policy.unknown_destination,
        profile.policy.proxy_failure,
        profile.policy.wildcard_apex,
    ))
}

fn validate_non_empty(label: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("{label} must not be empty or whitespace-only."));
    }
    Ok(())
}

fn resolve_reload_profile_path(profile: Option<PathBuf>) -> Result<Option<String>, String> {
    let Some(path) = profile else {
        return Ok(None);
    };
    let abs = std::path::absolute(&path).map_err(|e| {
        format!(
            "Failed to resolve profile path '{}': {e}",
            path.to_string_lossy()
        )
    })?;
    let utf8 = abs.into_os_string().into_string().map_err(|raw| {
        format!(
            "Profile path must be valid UTF-8: '{}'",
            raw.to_string_lossy()
        )
    })?;
    Ok(Some(utf8))
}

fn run_cred_set(
    store: &CredentialManagerStore,
    proxy_id: &str,
    username: &str,
    secret: &ProxySecret,
) -> Result<String, String> {
    validate_non_empty("Proxy ID", proxy_id)?;
    validate_non_empty("Username", username)?;
    store
        .set_proxy_password(proxy_id, username, secret)
        .map_err(|e| format!("Failed to store credential for proxy '{proxy_id}': {e}"))?;
    Ok(format!(
        "[SUCCESS] Stored credential for proxy '{proxy_id}'."
    ))
}

fn run_cred_delete(store: &CredentialManagerStore, proxy_id: &str) -> Result<String, String> {
    validate_non_empty("Proxy ID", proxy_id)?;
    match store.delete_proxy_password(proxy_id) {
        Ok(true) => Ok(format!(
            "[SUCCESS] Deleted credential for proxy '{proxy_id}'."
        )),
        Ok(false) => Ok(format!(
            "[NOT FOUND] No credential stored for proxy '{proxy_id}'."
        )),
        Err(e) => Err(format!(
            "Failed to delete credential for proxy '{proxy_id}': {e}"
        )),
    }
}

fn run_cred_status(store: &CredentialManagerStore, proxy_id: &str) -> Result<String, String> {
    validate_non_empty("Proxy ID", proxy_id)?;
    match store.get_proxy_password(proxy_id) {
        Ok(Some((_username, _secret))) => {
            Ok(format!("[FOUND] Credential exists for proxy '{proxy_id}'."))
        }
        Ok(None) => Ok(format!(
            "[NOT FOUND] No credential stored for proxy '{proxy_id}'."
        )),
        Err(e) => Err(format!(
            "Failed to query credential status for proxy '{proxy_id}': {e}"
        )),
    }
}

#[cfg(any(windows, test))]
fn format_ipc_response(response: IpcResponse) -> Result<String, String> {
    match response {
        IpcResponse::Pong => Ok("[SUCCESS] Service is responsive (pong).".to_string()),
        IpcResponse::Status(s) => Ok(format!(
            "Version: {}\n\
             Running: {}\n\
             Bind IPv4: {}\n\
             Bind IPv6: {}\n\
             DNS bind: {}\n\
             Rules: {}\n\
             Proxies: {}\n\
             BFE active: {}\n\
             Uptime (secs): {}\n\
             Profile path: {}",
            s.version,
            s.running,
            s.bind_v4,
            s.bind_v6.as_deref().unwrap_or("disabled"),
            s.dns_bind.as_deref().unwrap_or("disabled"),
            s.rule_count,
            s.proxy_count,
            s.bfe_active,
            s.uptime_secs,
            s.profile_path,
        )),
        IpcResponse::Reloaded {
            rule_count,
            proxy_count,
        } => Ok(format!(
            "[SUCCESS] Profile reloaded (rules: {rule_count}, proxies: {proxy_count})."
        )),
        IpcResponse::Telemetry(t) => Ok(format!(
            "Heartbeats: {}\n\
             DNS cache entries: {}\n\
             Connections redirected: {}\n\
             Connections bypassed: {}\n\
             Active redirected flows: {}\n\
             Registered proxy PID: {}\n\
             Local proxy port IPv4: {}\n\
             Local proxy port IPv6: {}",
            t.heartbeat_count,
            t.dns_cache_entries,
            t.driver_stats.total_connections_redirected,
            t.driver_stats.total_connections_bypassed,
            t.driver_stats.active_redirected_flows,
            t.driver_stats.registered_proxy_pid,
            t.driver_stats.local_proxy_port_v4,
            t.driver_stats.local_proxy_port_v6,
        )),
        IpcResponse::Error { message } => Err(format!("Service returned error: {message}")),
    }
}

#[cfg(windows)]
async fn run_service_command(pipe_name: &str, request: IpcRequest) -> Result<String, String> {
    let response = proxlyn_service::send_ipc_request(pipe_name, &request)
        .await
        .map_err(|e| format!("IPC request to '{pipe_name}' failed: {e}"))?;
    format_ipc_response(response)
}

#[cfg(not(windows))]
async fn run_service_command(_pipe_name: &str, _request: IpcRequest) -> Result<String, String> {
    Err("Windows Named Pipe IPC is only supported on Windows.".to_string())
}

/// Resolves the proxy password securely for authenticated proxy sessions.
///
/// Priority when `username` is provided:
/// 1. `--password-stdin` standard input line (trims trailing `\r`/`\n`; best-effort zeroed on drop).
/// 2. `PROXLYN_PROXY_PASSWORD` environment variable.
/// 3. Interactive terminal prompt without echo (via `rpassword`).
fn resolve_proxy_password(
    username: Option<&str>,
    password_stdin: bool,
    proxy: &str,
) -> Result<Option<ProxySecret>, String> {
    let is_tty = std::io::stdin().is_terminal();
    resolve_proxy_password_with(
        username,
        password_stdin,
        is_tty,
        |k| std::env::var(k).ok(),
        read_password_from_stdin,
        || {
            let label = username.unwrap_or("proxy");
            rpassword::prompt_password(format!("Proxy password for {label}@{proxy}: "))
                .map(Zeroizing::new)
                .map_err(|e| format!("Failed to read interactive password: {e}"))
        },
    )
}

fn read_password_from_stdin() -> Result<Zeroizing<String>, String> {
    let stdin = std::io::stdin();
    let mut handle = stdin.lock();
    let mut line = Zeroizing::new(String::new());
    let bytes = handle
        .read_line(&mut line)
        .map_err(|e| format!("Failed to read password from stdin: {e}"))?;

    if bytes == 0 {
        return Err("No password received on standard input (--password-stdin)".to_string());
    }

    trim_trailing_line_endings(&mut line);
    Ok(line)
}

fn trim_trailing_line_endings(buf: &mut String) {
    while buf.ends_with('\n') || buf.ends_with('\r') {
        buf.pop();
    }
}

fn resolve_proxy_password_with<E, S, P>(
    username: Option<&str>,
    password_stdin: bool,
    is_tty: bool,
    env_lookup: E,
    stdin_reader: S,
    prompt_reader: P,
) -> Result<Option<ProxySecret>, String>
where
    E: FnOnce(&str) -> Option<String>,
    S: FnOnce() -> Result<Zeroizing<String>, String>,
    P: FnOnce() -> Result<Zeroizing<String>, String>,
{
    let Some(user) = username else {
        if password_stdin {
            return Err("Password input (--password-stdin) requires --username".to_string());
        }
        return Ok(None);
    };

    if password_stdin {
        let secret = stdin_reader()?;
        return Ok(Some(ProxySecret::from_zeroizing(secret)));
    }

    if let Some(env_pass) = env_lookup("PROXLYN_PROXY_PASSWORD") {
        return Ok(Some(ProxySecret::new(env_pass)));
    }

    if is_tty {
        let secret = prompt_reader()?;
        return Ok(Some(ProxySecret::from_zeroizing(secret)));
    }

    Err(format!(
        "Proxy password is required for username '{user}' in non-interactive mode. Use --password-stdin, PROXLYN_PROXY_PASSWORD, or run in an interactive terminal."
    ))
}

async fn run_test_proxy(
    proxy_str: String,
    target_str: String,
    protocol: ProxyProtocol,
    username: Option<String>,
    password: Option<ProxySecret>,
    timeout_secs: u64,
) -> Result<Duration, String> {
    let proxy_addr = proxy_str
        .parse::<TargetAddr>()
        .map_err(|e| format!("Invalid proxy address '{proxy_str}': {e}"))?;

    let target_addr = target_str
        .parse::<TargetAddr>()
        .map_err(|e| format!("Invalid target address '{target_str}': {e}"))?;

    let config = match (username, password) {
        (Some(u), Some(p)) => ProxyConfig::with_auth(proxy_addr.clone(), u, p),
        _ => ProxyConfig::anonymous(proxy_addr.clone()),
    };

    let connect_target = proxy_addr.to_string();

    let start = Instant::now();
    let fut = async {
        let mut stream = TcpStream::connect(&connect_target)
            .await
            .map_err(|e| format!("Failed to connect to proxy at {connect_target}: {e}"))?;

        match protocol {
            ProxyProtocol::Socks5 => {
                let client = Socks5Client::new(config);
                client
                    .handshake(&mut stream, &target_addr)
                    .await
                    .map_err(|e| format!("{protocol} handshake failed: {e}"))?;
            }
            ProxyProtocol::HttpConnect => {
                let client = HttpConnectClient::new(config);
                client
                    .handshake(&mut stream, &target_addr)
                    .await
                    .map_err(|e| format!("{protocol} handshake failed: {e}"))?;
            }
        }

        Ok::<(), String>(())
    };

    match timeout(Duration::from_secs(timeout_secs), fut).await {
        Ok(res) => res.map(|_| start.elapsed()),
        Err(_) => Err(format!(
            "Connection or handshake timed out after {timeout_secs} seconds"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parse_version() {
        let cli = Cli::try_parse_from(["proxlyn", "version"]);
        assert!(cli.is_ok());
    }

    #[test]
    fn test_cli_parse_test_proxy() {
        let cli = Cli::try_parse_from([
            "proxlyn",
            "test-proxy",
            "--proxy",
            "127.0.0.1:1080",
            "--target",
            "example.com:443",
        ]);
        assert!(cli.is_ok());
    }

    #[test]
    fn test_cli_parse_test_proxy_with_auth() {
        let cli = Cli::try_parse_from([
            "proxlyn",
            "test-proxy",
            "--proxy",
            "127.0.0.1:1080",
            "--target",
            "203.0.113.10:80",
            "--username",
            "user",
            "--timeout-secs",
            "5",
        ]);
        assert!(cli.is_ok());
    }

    #[test]
    fn test_cli_parse_password_stdin_and_rejects_password_flag() {
        let ok = Cli::try_parse_from([
            "proxlyn",
            "test-proxy",
            "--proxy",
            "127.0.0.1:1080",
            "--target",
            "203.0.113.10:80",
            "--username",
            "user",
            "--password-stdin",
        ]);
        assert!(ok.is_ok());

        let rejected_flag = Cli::try_parse_from([
            "proxlyn",
            "test-proxy",
            "--proxy",
            "127.0.0.1:1080",
            "--target",
            "203.0.113.10:80",
            "--username",
            "user",
            "--password",
            "pass",
        ]);
        assert!(rejected_flag.is_err());
    }

    #[test]
    fn test_resolve_proxy_password_anonymous_without_username() {
        let pass = resolve_proxy_password_with(
            None,
            false,
            true,
            |_| Some("env_secret".to_string()),
            || unreachable!("stdin should not be read"),
            || unreachable!("prompt should not be called"),
        )
        .unwrap();
        assert_eq!(pass, None);
    }

    #[test]
    fn test_resolve_proxy_password_rejects_stdin_without_username() {
        let err_stdin = resolve_proxy_password_with(
            None,
            true,
            false,
            |_| None,
            || unreachable!(),
            || unreachable!(),
        )
        .unwrap_err();
        assert!(err_stdin.contains("--username"));
    }

    #[test]
    fn test_resolve_proxy_password_stdin() {
        let pass = resolve_proxy_password_with(
            Some("alice"),
            true,
            false,
            |_| Some("env_secret".to_string()),
            || {
                let mut raw = Zeroizing::new(String::from("stdin_secret\r\n"));
                trim_trailing_line_endings(&mut raw);
                Ok(raw)
            },
            || unreachable!(),
        )
        .unwrap();
        assert_eq!(pass, Some(ProxySecret::new("stdin_secret")));
    }

    #[test]
    fn test_resolve_proxy_password_env_fallback() {
        let pass = resolve_proxy_password_with(
            Some("alice"),
            false,
            true,
            |k| {
                if k == "PROXLYN_PROXY_PASSWORD" {
                    Some("env_secret".to_string())
                } else {
                    None
                }
            },
            || unreachable!(),
            || unreachable!("prompt should not run when env var is present"),
        )
        .unwrap();
        assert_eq!(pass, Some(ProxySecret::new("env_secret")));
    }

    #[test]
    fn test_resolve_proxy_password_interactive_prompt() {
        let pass = resolve_proxy_password_with(
            Some("alice"),
            false,
            true,
            |_| None,
            || unreachable!(),
            || Ok(Zeroizing::new(String::from("prompt_secret"))),
        )
        .unwrap();
        assert_eq!(pass, Some(ProxySecret::new("prompt_secret")));
    }

    #[test]
    fn test_cli_parse_test_proxy_defaults_to_socks5() {
        let cli = Cli::try_parse_from([
            "proxlyn",
            "test-proxy",
            "--proxy",
            "127.0.0.1:1080",
            "--target",
            "example.com:443",
        ])
        .unwrap();

        match cli.command {
            Commands::TestProxy { protocol, .. } => {
                assert_eq!(protocol, CliProtocol::Socks5);
                assert_eq!(ProxyProtocol::from(protocol), ProxyProtocol::Socks5);
            }
            _ => panic!("Expected TestProxy command"),
        }
    }

    #[test]
    fn test_cli_parse_test_proxy_protocol_socks5() {
        let cli = Cli::try_parse_from([
            "proxlyn",
            "test-proxy",
            "--protocol",
            "socks5",
            "--proxy",
            "127.0.0.1:1080",
            "--target",
            "example.com:443",
        ])
        .unwrap();

        match cli.command {
            Commands::TestProxy { protocol, .. } => {
                assert_eq!(protocol, CliProtocol::Socks5);
            }
            _ => panic!("Expected TestProxy command"),
        }
    }

    #[test]
    fn test_cli_parse_test_proxy_protocol_http() {
        let cli = Cli::try_parse_from([
            "proxlyn",
            "test-proxy",
            "--protocol",
            "http",
            "--proxy",
            "127.0.0.1:8080",
            "--target",
            "example.com:443",
        ])
        .unwrap();

        match cli.command {
            Commands::TestProxy { protocol, .. } => {
                assert_eq!(protocol, CliProtocol::Http);
                assert_eq!(ProxyProtocol::from(protocol), ProxyProtocol::HttpConnect);
            }
            _ => panic!("Expected TestProxy command"),
        }
    }

    #[test]
    fn test_cli_parse_test_proxy_rejects_invalid_protocol() {
        let ftp = Cli::try_parse_from([
            "proxlyn",
            "test-proxy",
            "--protocol",
            "ftp",
            "--proxy",
            "127.0.0.1:8080",
            "--target",
            "example.com:443",
        ]);
        assert!(ftp.is_err());

        let https = Cli::try_parse_from([
            "proxlyn",
            "test-proxy",
            "--protocol",
            "https",
            "--proxy",
            "127.0.0.1:8080",
            "--target",
            "example.com:443",
        ]);
        assert!(https.is_err());
    }

    fn read_http_request_blocking(stream: &mut std::net::TcpStream) -> String {
        use std::io::Read;

        let mut buf = Vec::new();
        let mut single = [0u8; 1];
        loop {
            stream.read_exact(&mut single).unwrap();
            buf.push(single[0]);
            if buf.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        String::from_utf8(buf).unwrap()
    }

    #[tokio::test]
    async fn test_run_test_proxy_http_connect_anonymous_success() {
        use std::io::Write;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy_addr = listener.local_addr().unwrap();

        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let request = read_http_request_blocking(&mut stream);
            assert!(request.starts_with("CONNECT example.com:443 HTTP/1.1\r\n"));
            assert!(!request.contains("Proxy-Authorization"));
            stream
                .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                .unwrap();
            stream.flush().unwrap();
        });

        let res = run_test_proxy(
            proxy_addr.to_string(),
            "example.com:443".to_string(),
            ProxyProtocol::HttpConnect,
            None,
            None,
            5,
        )
        .await;
        assert!(res.is_ok(), "Expected success, got: {res:?}");
        server.join().unwrap();
    }

    #[tokio::test]
    async fn test_run_test_proxy_http_connect_basic_auth_success() {
        use std::io::Write;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy_addr = listener.local_addr().unwrap();

        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let request = read_http_request_blocking(&mut stream);
            assert!(request.starts_with("CONNECT 10.0.0.1:8080 HTTP/1.1\r\n"));
            assert!(request.contains("Proxy-Authorization: Basic YWxpY2U6c2VjcmV0MTIz\r\n"));
            stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
            stream.flush().unwrap();
        });

        let res = run_test_proxy(
            proxy_addr.to_string(),
            "10.0.0.1:8080".to_string(),
            ProxyProtocol::HttpConnect,
            Some("alice".to_string()),
            Some(ProxySecret::new("secret123")),
            5,
        )
        .await;
        assert!(res.is_ok(), "Expected success, got: {res:?}");
        server.join().unwrap();
    }

    #[tokio::test]
    async fn test_run_test_proxy_http_connect_auth_failure_407() {
        use std::io::Write;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy_addr = listener.local_addr().unwrap();

        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let _request = read_http_request_blocking(&mut stream);
            stream
                .write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n")
                .unwrap();
            stream.flush().unwrap();
        });

        let err = run_test_proxy(
            proxy_addr.to_string(),
            "example.com:443".to_string(),
            ProxyProtocol::HttpConnect,
            Some("alice".to_string()),
            Some(ProxySecret::new("wrong")),
            5,
        )
        .await
        .unwrap_err();
        assert!(
            err.contains("HTTP CONNECT handshake failed"),
            "Unexpected error message: {err}"
        );
        assert!(err.contains("407"), "Unexpected error message: {err}");
        server.join().unwrap();
    }

    #[tokio::test]
    async fn test_run_test_proxy_socks5_anonymous_success() {
        use std::io::{Read, Write};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy_addr = listener.local_addr().unwrap();

        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();

            // Greeting: VER=5, NMETHODS=1, METHOD=NO_AUTH(0)
            let mut greeting = [0u8; 3];
            stream.read_exact(&mut greeting).unwrap();
            assert_eq!(greeting, [0x05, 0x01, 0x00]);
            stream.write_all(&[0x05, 0x00]).unwrap();
            stream.flush().unwrap();

            // CONNECT request for IPv4 203.0.113.10:80
            let mut req = [0u8; 10];
            stream.read_exact(&mut req).unwrap();
            assert_eq!(req[0..4], [0x05, 0x01, 0x00, 0x01]);
            assert_eq!(req[4..8], [203, 0, 113, 10]);
            assert_eq!(u16::from_be_bytes([req[8], req[9]]), 80);

            stream
                .write_all(&[0x05, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0, 80])
                .unwrap();
            stream.flush().unwrap();
        });

        let res = run_test_proxy(
            proxy_addr.to_string(),
            "203.0.113.10:80".to_string(),
            ProxyProtocol::Socks5,
            None,
            None,
            5,
        )
        .await;
        assert!(res.is_ok(), "Expected success, got: {res:?}");
        server.join().unwrap();
    }

    #[test]
    fn test_resolve_proxy_password_non_interactive_error() {
        let err = resolve_proxy_password_with(
            Some("alice"),
            false,
            false,
            |_| None,
            || unreachable!(),
            || unreachable!(),
        )
        .unwrap_err();
        assert!(err.contains("non-interactive"));
        assert!(err.contains("--password-stdin"));
    }

    fn runtime_test_token(seed: u32) -> String {
        std::process::id()
            .wrapping_mul(31)
            .wrapping_add(seed)
            .to_string()
    }

    #[test]
    fn test_cli_parse_profile_validate() {
        let cli = Cli::try_parse_from(["proxlyn", "profile", "validate", "profile.toml"]).unwrap();
        match cli.command {
            Commands::Profile {
                command: ProfileCommands::Validate { path },
            } => assert_eq!(path, PathBuf::from("profile.toml")),
            _ => panic!("Expected Profile Validate command"),
        }
    }

    #[test]
    fn test_cli_parse_cred_commands_and_reject_password_flag() {
        let set_ok = Cli::try_parse_from([
            "proxlyn",
            "cred",
            "set",
            "corp-proxy",
            "--username",
            "alice",
            "--password-stdin",
        ]);
        assert!(set_ok.is_ok());

        let token = runtime_test_token(7);
        let rejected = Cli::try_parse_from([
            "proxlyn",
            "cred",
            "set",
            "corp-proxy",
            "--username",
            "alice",
            "--password",
            &token,
        ]);
        assert!(rejected.is_err());

        let del_ok = Cli::try_parse_from(["proxlyn", "cred", "delete", "corp-proxy"]);
        assert!(del_ok.is_ok());

        let status_ok = Cli::try_parse_from(["proxlyn", "cred", "status", "corp-proxy"]);
        assert!(status_ok.is_ok());
    }

    #[test]
    fn test_cli_parse_service_commands() {
        let ping = Cli::try_parse_from(["proxlyn", "service", "ping"]).unwrap();
        match ping.command {
            Commands::Service {
                pipe_name,
                command: ServiceCommands::Ping,
            } => assert_eq!(pipe_name, DEFAULT_PIPE_NAME),
            _ => panic!("Expected Service Ping command"),
        }

        let status = Cli::try_parse_from([
            "proxlyn",
            "service",
            "status",
            "--pipe-name",
            r"\\.\pipe\custom-proxlyn",
        ])
        .unwrap();
        match status.command {
            Commands::Service {
                pipe_name,
                command: ServiceCommands::Status,
            } => assert_eq!(pipe_name, r"\\.\pipe\custom-proxlyn"),
            _ => panic!("Expected Service Status command"),
        }

        let reload =
            Cli::try_parse_from(["proxlyn", "service", "reload", "--profile", "alt.toml"]).unwrap();
        match reload.command {
            Commands::Service {
                command: ServiceCommands::Reload { profile },
                ..
            } => assert_eq!(profile, Some(PathBuf::from("alt.toml"))),
            _ => panic!("Expected Service Reload command"),
        }

        let telemetry = Cli::try_parse_from(["proxlyn", "service", "telemetry"]);
        assert!(telemetry.is_ok());
    }

    #[test]
    fn test_format_ipc_responses() {
        let pong = format_ipc_response(IpcResponse::Pong).unwrap();
        assert!(pong.contains("pong"));

        let status =
            format_ipc_response(IpcResponse::Status(proxlyn_service::ServiceStatusPayload {
                version: "0.3.0".to_string(),
                running: true,
                bind_v4: "127.0.0.1:10808".to_string(),
                bind_v6: None,
                dns_bind: Some("127.0.0.1:5353".to_string()),
                rule_count: 3,
                proxy_count: 1,
                bfe_active: false,
                uptime_secs: 42,
                profile_path: "profile.toml".to_string(),
            }))
            .unwrap();
        assert!(status.contains("Rules: 3"));
        assert!(status.contains("Bind IPv6: disabled"));

        let reloaded = format_ipc_response(IpcResponse::Reloaded {
            rule_count: 4,
            proxy_count: 2,
        })
        .unwrap();
        assert!(reloaded.contains("rules: 4"));
        assert!(reloaded.contains("proxies: 2"));

        let telemetry =
            format_ipc_response(IpcResponse::Telemetry(proxlyn_service::TelemetryPayload {
                driver_stats: proxlyn_service::DriverStatsSnapshot {
                    total_connections_redirected: 12,
                    total_connections_bypassed: 5,
                    active_redirected_flows: 2,
                    registered_proxy_pid: 1234,
                    local_proxy_port_v4: 10808,
                    local_proxy_port_v6: 0,
                },
                heartbeat_count: 9,
                dns_cache_entries: 7,
            }))
            .unwrap();
        assert!(telemetry.contains("Heartbeats: 9"));
        assert!(telemetry.contains("Connections redirected: 12"));

        let err = format_ipc_response(IpcResponse::Error {
            message: "reload rejected".to_string(),
        })
        .unwrap_err();
        assert!(err.contains("reload rejected"));
    }

    #[cfg(windows)]
    #[test]
    fn test_cred_helpers_round_trip_isolated_prefix() {
        let prefix = format!("ProxlynCliTest/{}", std::process::id());
        let store = CredentialManagerStore::with_target_prefix(&prefix);
        let proxy_id = format!("proxy-{}", runtime_test_token(13));
        let token = runtime_test_token(99);
        let secret = ProxySecret::new(&token);

        struct CleanupGuard<'a> {
            store: &'a CredentialManagerStore,
            proxy_id: &'a str,
        }
        impl Drop for CleanupGuard<'_> {
            fn drop(&mut self) {
                let _ = self.store.delete_proxy_password(self.proxy_id);
            }
        }
        let _guard = CleanupGuard {
            store: &store,
            proxy_id: &proxy_id,
        };

        let missing = run_cred_status(&store, &proxy_id).unwrap();
        assert!(missing.contains("[NOT FOUND]"));
        assert!(!missing.contains(&token));

        let stored = run_cred_set(&store, &proxy_id, "alice", &secret).unwrap();
        assert!(stored.contains("[SUCCESS]"));
        assert!(!stored.contains("alice"));
        assert!(!stored.contains(&token));

        let (stored_user, _) = store.get_proxy_password(&proxy_id).unwrap().unwrap();
        assert_eq!(stored_user, "alice");

        let found = run_cred_status(&store, &proxy_id).unwrap();
        assert!(found.contains("[FOUND]"));
        assert!(!found.contains("alice"));
        assert!(!found.contains(&token));

        let deleted = run_cred_delete(&store, &proxy_id).unwrap();
        assert!(deleted.contains("[SUCCESS]"));

        let deleted_again = run_cred_delete(&store, &proxy_id).unwrap();
        assert!(deleted_again.contains("[NOT FOUND]"));
    }

    #[test]
    fn test_resolve_reload_profile_path_handles_none_relative_and_invalid_utf8() {
        assert_eq!(resolve_reload_profile_path(None).unwrap(), None);

        let resolved = resolve_reload_profile_path(Some(PathBuf::from("alt.toml")))
            .unwrap()
            .expect("expected Some path");
        let resolved_path = Path::new(&resolved);
        assert!(
            resolved_path.is_absolute(),
            "expected absolute path, got: {resolved}"
        );
        assert_eq!(
            resolved_path.file_name().and_then(|n| n.to_str()),
            Some("alt.toml")
        );

        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStringExt;
            let invalid = PathBuf::from(std::ffi::OsString::from_wide(&[0xD800]));
            let err = resolve_reload_profile_path(Some(invalid)).unwrap_err();
            assert!(err.contains("UTF-8"));
        }

        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            let invalid = PathBuf::from(std::ffi::OsString::from_vec(vec![0xFF]));
            let err = resolve_reload_profile_path(Some(invalid)).unwrap_err();
            assert!(err.contains("UTF-8"));
        }
    }

    #[test]
    fn test_cred_validation_rejects_empty_and_whitespace() {
        let prefix = format!("ProxlynCliValidationTest/{}", std::process::id());
        let store = CredentialManagerStore::with_target_prefix(&prefix);
        let token = runtime_test_token(53);
        let secret = ProxySecret::new(&token);

        assert!(run_cred_set(&store, "", "alice", &secret)
            .unwrap_err()
            .contains("Proxy ID"));
        assert!(run_cred_set(&store, "   ", "alice", &secret)
            .unwrap_err()
            .contains("Proxy ID"));
        assert!(run_cred_set(&store, "corp-proxy", "", &secret)
            .unwrap_err()
            .contains("Username"));
        assert!(run_cred_set(&store, "corp-proxy", " \t ", &secret)
            .unwrap_err()
            .contains("Username"));
        assert!(run_cred_delete(&store, "")
            .unwrap_err()
            .contains("Proxy ID"));
        assert!(run_cred_delete(&store, "   ")
            .unwrap_err()
            .contains("Proxy ID"));
        assert!(run_cred_status(&store, "")
            .unwrap_err()
            .contains("Proxy ID"));
        assert!(run_cred_status(&store, "\n")
            .unwrap_err()
            .contains("Proxy ID"));
    }
}
