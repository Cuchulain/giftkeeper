use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use giftkeeper::cli;
use giftkeeper::config::{Config, LogFormat};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(
    name = "giftkeeper",
    version,
    about = "Self-hosted family gift tracker"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the server (default).
    Serve,
    /// Write a backup archive (safe while the server is running).
    Backup {
        #[arg(long)]
        output: PathBuf,
    },
    /// Restore from a backup archive (the server must be stopped).
    Restore { file: PathBuf },
    /// Exit 0 when the local server answers /api/health.
    Healthcheck,
    /// Set a user's password; the new password is read from stdin.
    SetPassword { username: String },
}

fn init_logging(config: &Config) {
    let filter = EnvFilter::try_new(&config.log).unwrap_or_else(|_| EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false);
    match config.log_format {
        LogFormat::Json => builder.json().init(),
        LogFormat::Text => builder.init(),
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let config = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("configuration error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = match cli.command.unwrap_or(Command::Serve) {
        Command::Serve => {
            init_logging(&config);
            giftkeeper::run_server(config).await
        }
        Command::Backup { output } => cli::backup_to(&config, &output)
            .await
            .map(|()| println!("Backup written to {}", output.display())),
        Command::Restore { file } => cli::restore_from(&config, &file)
            .await
            .map(|()| println!("Restored from {}. Start the server again.", file.display())),
        Command::Healthcheck => cli::healthcheck(&config).await,
        Command::SetPassword { username } => {
            let mut input = String::new();
            if let Err(e) = std::io::stdin().take(1024).read_to_string(&mut input) {
                eprintln!("cannot read password from stdin: {e}");
                return ExitCode::FAILURE;
            }
            let password = input.lines().next().unwrap_or_default().to_string();
            cli::set_password(&config, &username, &password)
                .await
                .map(|()| println!("Password updated for '{username}'."))
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
