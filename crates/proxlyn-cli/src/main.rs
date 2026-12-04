//! Proxlyn Command Line Interface
//!
//! Diagnostic and testing utility for Proxlyn proxy routing.

use std::io::{BufRead, IsTerminal};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};
use proxlyn_core::{ProxyClient, ProxyConfig, ProxySecret, Socks5Client, TargetAddr};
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

        /// Optional username for SOCKS5 authentication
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

            match run_test_proxy(proxy, target, username, effective_password, timeout_secs).await {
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

    let client = Socks5Client::new(config);
    let connect_target = proxy_addr.to_string();

    let start = Instant::now();
    let fut = async {
        let mut stream = TcpStream::connect(&connect_target)
            .await
            .map_err(|e| format!("Failed to connect to proxy at {connect_target}: {e}"))?;

        client
            .handshake(&mut stream, &target_addr)
            .await
            .map_err(|e| format!("SOCKS5 handshake failed: {e}"))?;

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
