use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "chaos-simulator")]
#[command(about = "A configurable chaos simulator for distributed systems")]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Run a chaos experiment from a YAML config file
    Run {
        /// Path to the experiment YAML config
        config: PathBuf,
        /// Show what would happen without actually injecting faults
        #[arg(long)]
        dry_run: bool,
    },
    /// Validate a chaos experiment config without running it
    Validate {
        /// Path to the experiment YAML config
        config: PathBuf,
    },
    /// List running Docker containers
    List,
}
