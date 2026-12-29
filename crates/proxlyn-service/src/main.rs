//! `proxlyn-service` executable entry point supporting Windows SCM and `--console` mode.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use proxlyn_service::{
    run_console_service, ServiceConfig, DEFAULT_PIPE_NAME, DEFAULT_PROFILE_PATH,
};

#[derive(Parser, Debug)]
#[command(name = "proxlyn-service")]
#[command(about = "Headless Windows proxy routing service for Proxlyn")]
#[command(version)]
struct Cli {
    /// Run in foreground console mode instead of registering with Windows SCM
    #[arg(long)]
    console: bool,

    /// Path to the declarative TOML profile configuration
    #[arg(long, default_value = DEFAULT_PROFILE_PATH)]
    profile: PathBuf,

    /// IPv4 loopback address for the local router listener
    #[arg(long, default_value = "127.0.0.1:10808")]
    bind_v4: SocketAddr,

    /// Optional IPv6 loopback address for the local router listener
    #[arg(long)]
    bind_v6: Option<SocketAddr>,

    /// Optional UDP loopback address for the synthetic DNS responder
    #[arg(long)]
    dns_bind: Option<SocketAddr>,

    /// Named Pipe IPC endpoint path
    #[arg(long, default_value = DEFAULT_PIPE_NAME)]
    pipe_name: String,

    /// Use mocked BFE/driver/WFP runtime (useful for non-elevated console testing)
    #[arg(long)]
    mock_wfp: bool,
}

impl Cli {
    fn into_config(self) -> ServiceConfig {
        ServiceConfig {
            profile_path: self.profile,
            bind_v4: self.bind_v4,
            bind_v6: self.bind_v6,
            dns_bind: self.dns_bind,
            pipe_name: self.pipe_name,
            pipe_sddl: if self.mock_wfp {
                None
            } else {
                Some(proxlyn_service::DEFAULT_PIPE_SDDL.to_string())
            },
            enable_v6_filters: self.bind_v6.is_some(),
            ..ServiceConfig::default()
        }
    }
}

fn main() -> ExitCode {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();
    let console = cli.console;
    let mock_wfp = cli.mock_wfp;
    let config = cli.into_config();

    if console {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(rt) => rt,
            Err(err) => {
                eprintln!("[ERROR] Failed to initialize Tokio runtime: {err}");
                return ExitCode::FAILURE;
            }
        };
        match rt.block_on(run_console_service(config, mock_wfp)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("[ERROR] Service exited with error: {err}");
                ExitCode::FAILURE
            }
        }
    } else {
        #[cfg(windows)]
        {
            match proxlyn_service::run_windows_service(config) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("[ERROR] Windows service dispatcher failed: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        #[cfg(not(windows))]
        {
            eprintln!("[ERROR] Windows SCM mode is only supported on Windows; pass --console");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // AC-SVC-011
    #[test]
    fn test_cli_parse_console_and_mock_wfp() {
        let cli = Cli::try_parse_from([
            "proxlyn-service",
            "--console",
            "--mock-wfp",
            "--profile",
            "test-profile.toml",
            "--bind-v4",
            "127.0.0.1:0",
        ])
        .unwrap();

        assert!(cli.console);
        assert!(cli.mock_wfp);
        assert_eq!(cli.profile, PathBuf::from("test-profile.toml"));
        assert_eq!(cli.bind_v4, "127.0.0.1:0".parse().unwrap());
    }
}
