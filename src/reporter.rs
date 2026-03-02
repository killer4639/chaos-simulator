use crate::config::{ExperimentConfig, Fault, FaultType};
use colored::Colorize;
use chrono::Local;

pub fn print_banner(config: &ExperimentConfig) {
    println!();
    println!("{}", "╔══════════════════════════════════════════════╗".cyan());
    println!(
        "{}  {}  {}",
        "║".cyan(),
        "⚡ CHAOS SIMULATOR".bold().yellow(),
        "║".cyan()
    );
    println!("{}", "╚══════════════════════════════════════════════╝".cyan());
    println!();
    println!(
        "  {} {}",
        "Experiment:".bold(),
        config.experiment.name.green()
    );
    if !config.experiment.description.is_empty() {
        println!(
            "  {} {}",
            "Description:".bold(),
            config.experiment.description
        );
    }
    println!(
        "  {} {}",
        "Targets:".bold(),
        config.targets.len()
    );
    println!(
        "  {} {}",
        "Faults:".bold(),
        config.faults.len()
    );
    println!();
}

pub fn print_dry_run(config: &ExperimentConfig) {
    println!("{}", "── DRY RUN MODE ──".yellow().bold());
    println!();

    for (i, fault) in config.faults.iter().enumerate() {
        let after = fault
            .after
            .map(|d| format!("{:.1}s", d.as_secs_f64()))
            .unwrap_or_else(|| "0s".to_string());
        let duration = fault
            .duration
            .map(|d| format!(" for {:.1}s", d.as_secs_f64()))
            .unwrap_or_default();

        let container = config
            .targets
            .iter()
            .find(|t| t.name == fault.target)
            .map(|t| t.container.as_str())
            .unwrap_or("?");

        println!(
            "  {}. [{}] {} container '{}' (target: {}){}",
            (i + 1).to_string().bold(),
            format!("T+{after}").dimmed(),
            fault_action_label(&fault.fault_type).bold(),
            container.cyan(),
            fault.target,
            duration.dimmed()
        );
    }
    println!();
    println!("{}", "No faults were injected.".green());
}

pub fn print_validated(config: &ExperimentConfig) {
    println!(
        "{} Config is valid: experiment '{}' with {} target(s) and {} fault(s)",
        "✓".green().bold(),
        config.experiment.name,
        config.targets.len(),
        config.faults.len()
    );
}

pub fn print_fault_injected(fault: &Fault, container: &str) {
    let ts = Local::now().format("%H:%M:%S%.3f");
    println!(
        "  {} {} {} on '{}' (target: {})",
        format!("[{ts}]").dimmed(),
        "💥 INJECTED".red().bold(),
        fault.fault_type.to_string().to_uppercase().red(),
        container.cyan(),
        fault.target
    );
}

pub fn print_fault_reverted(fault: &Fault, container: &str) {
    let ts = Local::now().format("%H:%M:%S%.3f");
    println!(
        "  {} {} {} on '{}' (target: {})",
        format!("[{ts}]").dimmed(),
        "✅ REVERTED".green().bold(),
        fault.fault_type.to_string().to_uppercase().green(),
        container.cyan(),
        fault.target
    );
}

pub fn print_experiment_started() {
    let ts = Local::now().format("%H:%M:%S%.3f");
    println!(
        "  {} {}",
        format!("[{ts}]").dimmed(),
        "Experiment started...".bold()
    );
    println!();
}

pub fn print_experiment_complete() {
    println!();
    println!(
        "  {}",
        "🏁 Experiment complete.".green().bold()
    );
    println!();
}

pub fn print_cleanup_start() {
    println!();
    println!(
        "  {}",
        "🧹 Cleaning up active faults...".yellow().bold()
    );
}

pub fn print_interrupted() {
    println!();
    println!(
        "  {}",
        "⚠️  Interrupted! Reverting active faults...".yellow().bold()
    );
}

fn fault_action_label(ft: &FaultType) -> String {
    match ft {
        FaultType::Kill => "KILL".to_string(),
        FaultType::Stop => "STOP".to_string(),
        FaultType::Pause => "PAUSE".to_string(),
        FaultType::Restart => "RESTART".to_string(),
        FaultType::NetworkDelay => "NETWORK-DELAY".to_string(),
        FaultType::PacketLoss => "PACKET-LOSS".to_string(),
        FaultType::BandwidthLimit => "BANDWIDTH-LIMIT".to_string(),
        FaultType::DnsFailure => "DNS-FAILURE".to_string(),
    }
}
