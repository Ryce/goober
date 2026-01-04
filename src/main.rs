use anyhow::Result;
use clap::Parser;
use goober::cli::{Args, Commands};
use goober::{commands, config::Config};

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    // Load configuration
    let config = Config::load(args.config.as_deref())?;

    // Execute the appropriate command
    match args.command {
        Commands::Scan { path, mode } => {
            commands::scan(path, mode.or(config.mode), &config).await?;
        }
        Commands::Watch { path, mode } => {
            commands::watch(path, mode.or(config.mode), &config).await?;
        }
        Commands::Hook { action } => {
            commands::hook(action, &config).await?;
        }
        Commands::Clean => {
            commands::clean(&config).await?;
        }
        Commands::Report => {
            commands::report(&config).await?;
        }
    }

    Ok(())
}
