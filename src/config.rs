use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Deserialize)]
pub struct ExperimentConfig {
    pub experiment: ExperimentMeta,
    pub targets: Vec<Target>,
    pub faults: Vec<Fault>,
}

#[derive(Debug, Deserialize)]
pub struct ExperimentMeta {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Target {
    pub name: String,
    #[serde(default = "default_target_type")]
    pub r#type: TargetType,
    /// Docker container name or ID
    pub container: String,
}

fn default_target_type() -> TargetType {
    TargetType::Docker
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TargetType {
    Docker,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Fault {
    #[serde(rename = "type")]
    pub fault_type: FaultType,
    pub target: String,
    #[serde(with = "humantime_serde", default)]
    pub after: Option<Duration>,
    #[serde(with = "humantime_serde", default)]
    pub duration: Option<Duration>,
    /// Latency to inject (for network-delay)
    #[serde(with = "humantime_serde", default)]
    pub delay: Option<Duration>,
    /// Random jitter around delay (for network-delay)
    #[serde(with = "humantime_serde", default)]
    pub jitter: Option<Duration>,
    /// Packet loss percentage 0-100 (for packet-loss)
    pub loss: Option<f64>,
    /// Bandwidth rate e.g. "1mbit" (for bandwidth-limit)
    pub rate: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum FaultType {
    Kill,
    Stop,
    Pause,
    Restart,
    NetworkDelay,
    PacketLoss,
    BandwidthLimit,
    DnsFailure,
}

impl std::fmt::Display for FaultType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FaultType::Kill => write!(f, "kill"),
            FaultType::Stop => write!(f, "stop"),
            FaultType::Pause => write!(f, "pause"),
            FaultType::Restart => write!(f, "restart"),
            FaultType::NetworkDelay => write!(f, "network-delay"),
            FaultType::PacketLoss => write!(f, "packet-loss"),
            FaultType::BandwidthLimit => write!(f, "bandwidth-limit"),
            FaultType::DnsFailure => write!(f, "dns-failure"),
        }
    }
}

pub fn load(path: &Path) -> Result<ExperimentConfig> {
    let content =
        std::fs::read_to_string(path).with_context(|| format!("Failed to read {}", path.display()))?;
    let config: ExperimentConfig =
        serde_yaml::from_str(&content).with_context(|| format!("Failed to parse {}", path.display()))?;
    validate(&config)?;
    Ok(config)
}

fn validate(config: &ExperimentConfig) -> Result<()> {
    if config.targets.is_empty() {
        anyhow::bail!("Experiment must define at least one target");
    }
    if config.faults.is_empty() {
        anyhow::bail!("Experiment must define at least one fault");
    }

    for fault in &config.faults {
        let target_exists = config.targets.iter().any(|t| t.name == fault.target);
        if !target_exists {
            anyhow::bail!(
                "Fault references unknown target '{}'. Available targets: {:?}",
                fault.target,
                config.targets.iter().map(|t| &t.name).collect::<Vec<_>>()
            );
        }

        // Pause requires a duration so it can be auto-reverted
        if fault.fault_type == FaultType::Pause && fault.duration.is_none() {
            anyhow::bail!(
                "Pause fault on target '{}' must specify a duration for auto-unpause",
                fault.target
            );
        }

        // Network faults require a duration for auto-cleanup
        if matches!(
            fault.fault_type,
            FaultType::NetworkDelay | FaultType::PacketLoss | FaultType::BandwidthLimit | FaultType::DnsFailure
        ) && fault.duration.is_none()
        {
            anyhow::bail!(
                "{} fault on target '{}' must specify a duration for auto-revert",
                fault.fault_type,
                fault.target
            );
        }

        // network-delay requires a delay value
        if fault.fault_type == FaultType::NetworkDelay && fault.delay.is_none() {
            anyhow::bail!(
                "network-delay fault on target '{}' must specify a 'delay' value",
                fault.target
            );
        }

        // packet-loss requires a loss percentage
        if fault.fault_type == FaultType::PacketLoss {
            match fault.loss {
                None => anyhow::bail!(
                    "packet-loss fault on target '{}' must specify a 'loss' percentage",
                    fault.target
                ),
                Some(pct) if !(0.0..=100.0).contains(&pct) => anyhow::bail!(
                    "packet-loss fault on target '{}': loss must be between 0 and 100, got {pct}",
                    fault.target
                ),
                _ => {}
            }
        }

        // bandwidth-limit requires a rate
        if fault.fault_type == FaultType::BandwidthLimit && fault.rate.is_none() {
            anyhow::bail!(
                "bandwidth-limit fault on target '{}' must specify a 'rate' (e.g. \"1mbit\")",
                fault.target
            );
        }
    }

    Ok(())
}
