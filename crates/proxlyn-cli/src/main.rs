//! Proxlyn Command Line Interface
//!
//! Diagnostic and testing utility for Proxlyn proxy routing.

use clap::{Parser, Subcommand};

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
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    match cli.command {
        Commands::Version => {
            println!("Proxlyn CLI v{}", env!("CARGO_PKG_VERSION"));
            println!("Proxlyn Core v{}", proxlyn_core::version());
        }
    }
}
