use crate::config::{ExperimentConfig, Fault};
use crate::docker::Client;
use crate::executor;
use crate::reporter;
use anyhow::Result;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{sleep, Instant};

struct ScheduledRevert {
    fault: Fault,
    revert_at: Instant,
}

pub async fn run(config: ExperimentConfig, docker: Client) -> Result<()> {
    let interrupted = Arc::new(AtomicBool::new(false));
    let interrupted_clone = interrupted.clone();

    ctrlc::set_handler(move || {
        interrupted_clone.store(true, Ordering::SeqCst);
    })
    .expect("Failed to set Ctrl+C handler");

    reporter::print_experiment_started();

    let start = Instant::now();
    let mut pending_faults: Vec<Fault> = config.faults.clone();
    let mut pending_reverts: Vec<ScheduledRevert> = Vec::new();

    // Sort faults by their 'after' delay
    pending_faults.sort_by_key(|f| f.after.unwrap_or(Duration::ZERO));

    loop {
        if interrupted.load(Ordering::SeqCst) {
            reporter::print_interrupted();
            cleanup(&docker, &pending_reverts, &config).await;
            return Ok(());
        }

        let now = start.elapsed();
        // Fire faults whose time has come
        let mut remaining = Vec::new();
        for fault in pending_faults.drain(..) {
            let trigger_at = fault.after.unwrap_or(Duration::ZERO);
            if now >= trigger_at {
                let container = docker.resolve_container(&config.targets, &fault.target);
                match executor::execute_fault(&docker, &fault, &config.targets).await {
                    Ok(()) => {
                        reporter::print_fault_injected(&fault, container);
                        // Schedule revert if fault has a duration
                        if let Some(dur) = fault.duration {
                            pending_reverts.push(ScheduledRevert {
                                fault: fault.clone(),
                                revert_at: Instant::now() + dur,
                            });
                        }
                    }
                    Err(e) => {
                        eprintln!("  ⚠ Failed to inject {} on '{}': {e}", fault.fault_type, fault.target);
                    }
                }
            } else {
                remaining.push(fault);
            }
        }
        pending_faults = remaining;

        // Process reverts whose time has come
        let mut remaining_reverts = Vec::new();
        for revert in pending_reverts.drain(..) {
            if Instant::now() >= revert.revert_at {
                let container = docker.resolve_container(&config.targets, &revert.fault.target);
                match executor::revert_fault(&docker, &revert.fault, &config.targets).await {
                    Ok(()) => {
                        reporter::print_fault_reverted(&revert.fault, container);
                    }
                    Err(e) => {
                        eprintln!(
                            "  ⚠ Failed to revert {} on '{}': {e}",
                            revert.fault.fault_type, revert.fault.target
                        );
                    }
                }
            } else {
                remaining_reverts.push(revert);
            }
        }
        pending_reverts = remaining_reverts;

        // Exit if nothing left to do
        if pending_faults.is_empty() && pending_reverts.is_empty() {
            break;
        }

        // Sleep briefly to avoid busy-waiting
        sleep(Duration::from_millis(100)).await;
    }

    reporter::print_experiment_complete();
    Ok(())
}

async fn cleanup(docker: &Client, active_reverts: &[ScheduledRevert], config: &ExperimentConfig) {
    if active_reverts.is_empty() {
        return;
    }
    reporter::print_cleanup_start();
    for revert in active_reverts {
        let container = docker.resolve_container(&config.targets, &revert.fault.target);
        if let Err(e) = executor::revert_fault(docker, &revert.fault, &config.targets).await {
            eprintln!("  ⚠ Cleanup failed for '{}': {e}", container);
        } else {
            reporter::print_fault_reverted(&revert.fault, container);
        }
    }
}
