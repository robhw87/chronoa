//use adapters::{AppClock, AppConfig, AppState, cache::CacheEngine, db::AppDbPool, telemetry};
use adapters::{AppConfig, telemetry};
use clap::{Parser, Subcommand};
pub mod error;
use error::AppError;
#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Scan { dir: String },
    Commit,
}

#[tokio::main]
async fn main() -> Result<(), AppError> {
    let cli = Cli::parse();
    let config: AppConfig = AppConfig::new("../.env")?;
    telemetry(&config);
    //let cache = CacheEngine::new(&config).await?;
    //let db = AppDbPool::new(&config).await?;
    //let clock = AppClock::new();
    //let state = AppState { cache, db, clock };
    match &cli.command {
        Commands::Scan { dir } => {
            services::handle_scan(dir).await?;
        }
        Commands::Commit => {
            services::handle_commit("/home/rnz23/projects/arsip/.tmp/", "scan_report.json").await?;
        }
    }
    Ok(())
}
