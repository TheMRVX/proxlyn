//! Proxlyn Command Line Interface
//!
//! Diagnostic and testing utility for Proxlyn proxy routing.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};
use proxlyn_core::{ProxyClient, ProxyConfig, Socks5Client, TargetAddr};
use tokio::net::TcpStream;
use tokio::time::timeout;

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

        /// Optional password for SOCKS5 authentication
        #[arg(long)]
        password: Option<String>,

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
            password,
            timeout_secs,
        } => {
            let effective_password = resolve_proxy_password(password);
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

/// Resolves the proxy password securely.
///
/// Priority:
/// 1. Explicit CLI argument (with security warning emitted to stderr).
/// 2. `PROXLYN_PROXY_PASSWORD` environment variable.
/// 3. None.
fn resolve_proxy_password(cli_password: Option<String>) -> Option<String> {
    resolve_proxy_password_from_source(cli_password, |k| std::env::var(k).ok())
}

fn resolve_proxy_password_from_source<F>(
    cli_password: Option<String>,
    env_lookup: F,
) -> Option<String>
where
    F: FnOnce(&str) -> Option<String>,
{
    if let Some(pass) = cli_password {
        eprintln!(
            "[SECURITY WARNING] Passing proxy passwords via CLI arguments can expose credentials in process lists, audit logs, and shell history. Consider using the PROXLYN_PROXY_PASSWORD environment variable instead."
        );
        Some(pass)
    } else {
        env_lookup("PROXLYN_PROXY_PASSWORD")
    }
}

async fn run_test_proxy(
    proxy_str: String,
    target_str: String,
    username: Option<String>,
    password: Option<String>,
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
            "10.0.0.1:1080",
            "--target",
            "1.1.1.1:80",
            "--username",
            "user",
            "--password",
            "pass",
            "--timeout-secs",
            "5",
        ]);
        assert!(cli.is_ok());
    }

    #[test]
    fn test_resolve_proxy_password_cli_precedence() {
        let pass = resolve_proxy_password_from_source(Some("cli_secret".to_string()), |_| {
            Some("env_secret".to_string())
        });
        assert_eq!(pass, Some("cli_secret".to_string()));
    }

    #[test]
    fn test_resolve_proxy_password_env_fallback() {
        let pass = resolve_proxy_password_from_source(None, |k| {
            if k == "PROXLYN_PROXY_PASSWORD" {
                Some("env_secret".to_string())
            } else {
                None
            }
        });
        assert_eq!(pass, Some("env_secret".to_string()));
    }

    #[test]
    fn test_resolve_proxy_password_none() {
        let pass = resolve_proxy_password_from_source(None, |_| None);
        assert_eq!(pass, None);
    }
}
