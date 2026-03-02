mod cli;
mod config;
mod docker;
mod executor;
mod reporter;
mod scheduler;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Run { config, dry_run } => {
            let experiment = config::load(&config)?;
            reporter::print_banner(&experiment);

            if dry_run {
                reporter::print_dry_run(&experiment);
                return Ok(());
            }

            let docker = docker::Client::connect().await?;
            docker.verify_targets(&experiment.targets).await?;

            scheduler::run(experiment, docker).await?;
        }
        Commands::Validate { config } => {
            let experiment = config::load(&config)?;
            reporter::print_validated(&experiment);
        }
        Commands::List => {
            let docker = docker::Client::connect().await?;
            docker.list_containers().await?;
        }
    }

    Ok(())
}
