use crate::config::{Fault, FaultType};
use crate::docker::Client;
use anyhow::Result;

pub async fn execute_fault(docker: &Client, fault: &Fault, targets: &[crate::config::Target]) -> Result<()> {
    let container = docker.resolve_container(targets, &fault.target);

    match fault.fault_type {
        FaultType::Kill => {
            docker.kill_container(container).await?;
        }
        FaultType::Stop => {
            docker.stop_container(container).await?;
        }
        FaultType::Pause => {
            docker.pause_container(container).await?;
        }
        FaultType::Restart => {
            docker.restart_container(container).await?;
        }
        FaultType::NetworkDelay => {
            let delay_ms = fault.delay.unwrap().as_millis();
            let mut cmd = format!("tc qdisc add dev eth0 root netem delay {delay_ms}ms");
            if let Some(jitter) = fault.jitter {
                cmd.push_str(&format!(" {}ms", jitter.as_millis()));
            }
            docker
                .exec_in_container(container, vec!["sh", "-c", &cmd])
                .await?;
        }
        FaultType::PacketLoss => {
            let loss = fault.loss.unwrap();
            let cmd = format!("tc qdisc add dev eth0 root netem loss {loss}%");
            docker
                .exec_in_container(container, vec!["sh", "-c", &cmd])
                .await?;
        }
        FaultType::BandwidthLimit => {
            let rate = fault.rate.as_ref().unwrap();
            let cmd = format!("tc qdisc add dev eth0 root tbf rate {rate} burst 32kbit latency 400ms");
            docker
                .exec_in_container(container, vec!["sh", "-c", &cmd])
                .await?;
        }
        FaultType::DnsFailure => {
            docker
                .exec_in_container(
                    container,
                    vec!["sh", "-c", "iptables -A OUTPUT -p udp --dport 53 -j DROP"],
                )
                .await?;
        }
    }

    Ok(())
}

pub async fn revert_fault(docker: &Client, fault: &Fault, targets: &[crate::config::Target]) -> Result<()> {
    let container = docker.resolve_container(targets, &fault.target);

    match fault.fault_type {
        FaultType::Pause => {
            docker.unpause_container(container).await?;
        }
        FaultType::NetworkDelay | FaultType::PacketLoss | FaultType::BandwidthLimit => {
            docker
                .exec_in_container(container, vec!["sh", "-c", "tc qdisc del dev eth0 root"])
                .await?;
        }
        FaultType::DnsFailure => {
            docker
                .exec_in_container(
                    container,
                    vec!["sh", "-c", "iptables -D OUTPUT -p udp --dport 53 -j DROP"],
                )
                .await?;
        }
        // Kill, Stop, Restart are not auto-reverted
        _ => {}
    }

    Ok(())
}
