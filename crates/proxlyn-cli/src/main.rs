//! Proxlyn Command Line Interface
//!
//! Diagnostic and testing utility for Proxlyn proxy routing.

use std::io::{BufRead, IsTerminal};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand, ValueEnum};
use proxlyn_core::{
    HttpConnectClient, ProxyClient, ProxyConfig, ProxyProtocol, ProxySecret, Socks5Client,
    TargetAddr,
};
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
    }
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
            Commands::Version => panic!("Expected TestProxy command"),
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
            Commands::Version => panic!("Expected TestProxy command"),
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
            Commands::Version => panic!("Expected TestProxy command"),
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
}
