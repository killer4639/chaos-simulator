use anyhow::{Context, Result};
use bollard::container::{
    KillContainerOptions, ListContainersOptions, RestartContainerOptions, StopContainerOptions,
};
use bollard::exec::{CreateExecOptions, StartExecResults};
use bollard::Docker;
use colored::Colorize;
use futures_util::StreamExt;

use crate::config::Target;

pub struct Client {
    docker: Docker,
}

impl Client {
    pub async fn connect() -> Result<Self> {
        let docker =
            Docker::connect_with_local_defaults().context("Failed to connect to Docker daemon")?;

        // Verify connection
        docker
            .ping()
            .await
            .context("Docker daemon is not responding. Is Docker running?")?;

        Ok(Self { docker })
    }

    pub async fn list_containers(&self) -> Result<()> {
        let options = ListContainersOptions::<String> {
            all: false,
            ..Default::default()
        };

        let containers = self
            .docker
            .list_containers(Some(options))
            .await
            .context("Failed to list containers")?;

        if containers.is_empty() {
            println!("{}", "No running containers found.".yellow());
            return Ok(());
        }

        println!(
            "{:<20} {:<40} {:<15} {}",
            "NAME".bold(),
            "ID".bold(),
            "STATUS".bold(),
            "IMAGE".bold()
        );
        println!("{}", "─".repeat(90));

        for container in containers {
            let names = container
                .names
                .unwrap_or_default()
                .into_iter()
                .map(|n| n.trim_start_matches('/').to_string())
                .collect::<Vec<_>>()
                .join(", ");
            let id = container
                .id
                .unwrap_or_default()
                .chars()
                .take(12)
                .collect::<String>();
            let status = container.status.unwrap_or_default();
            let image = container.image.unwrap_or_default();

            println!("{:<20} {:<40} {:<15} {}", names, id, status, image);
        }

        Ok(())
    }

    pub async fn verify_targets(&self, targets: &[Target]) -> Result<()> {
        let options = ListContainersOptions::<String> {
            all: true,
            ..Default::default()
        };

        let containers = self
            .docker
            .list_containers(Some(options))
            .await
            .context("Failed to list containers")?;

        let container_names: Vec<String> = containers
            .iter()
            .flat_map(|c| c.names.clone().unwrap_or_default())
            .map(|n| n.trim_start_matches('/').to_string())
            .collect();

        for target in targets {
            if !container_names.contains(&target.container) {
                anyhow::bail!(
                    "Target '{}' references container '{}' which was not found. Running containers: {:?}",
                    target.name,
                    target.container,
                    container_names
                );
            }
        }

        Ok(())
    }

    /// Resolve a target name to a container name
    pub fn resolve_container<'a>(&self, targets: &'a [Target], target_name: &str) -> &'a str {
        targets
            .iter()
            .find(|t| t.name == target_name)
            .map(|t| t.container.as_str())
            .expect("Target should have been validated")
    }

    pub async fn kill_container(&self, container: &str) -> Result<()> {
        self.docker
            .kill_container(
                container,
                Some(KillContainerOptions {
                    signal: "SIGKILL",
                }),
            )
            .await
            .with_context(|| format!("Failed to kill container '{container}'"))?;
        Ok(())
    }

    pub async fn stop_container(&self, container: &str) -> Result<()> {
        self.docker
            .stop_container(
                container,
                Some(StopContainerOptions { t: 10 }),
            )
            .await
            .with_context(|| format!("Failed to stop container '{container}'"))?;
        Ok(())
    }

    pub async fn pause_container(&self, container: &str) -> Result<()> {
        self.docker
            .pause_container(container)
            .await
            .with_context(|| format!("Failed to pause container '{container}'"))?;
        Ok(())
    }

    pub async fn unpause_container(&self, container: &str) -> Result<()> {
        self.docker
            .unpause_container(container)
            .await
            .with_context(|| format!("Failed to unpause container '{container}'"))?;
        Ok(())
    }

    pub async fn restart_container(&self, container: &str) -> Result<()> {
        self.docker
            .restart_container(
                container,
                Some(RestartContainerOptions { t: 10 }),
            )
            .await
            .with_context(|| format!("Failed to restart container '{container}'"))?;
        Ok(())
    }

    /// Execute a command inside a running container and return combined stdout/stderr.
    pub async fn exec_in_container(&self, container: &str, cmd: Vec<&str>) -> Result<String> {
        let exec = self
            .docker
            .create_exec(
                container,
                CreateExecOptions {
                    attach_stdout: Some(true),
                    attach_stderr: Some(true),
                    cmd: Some(cmd.iter().map(|s| s.to_string()).collect()),
                    ..Default::default()
                },
            )
            .await
            .with_context(|| format!("Failed to create exec in container '{container}'"))?;

        let mut output = String::new();
        if let StartExecResults::Attached { output: mut stream, .. } =
            self.docker.start_exec(&exec.id, None).await?
        {
            while let Some(Ok(msg)) = stream.next().await {
                output.push_str(&msg.to_string());
            }
        }

        // Check exit code
        let inspect = self.docker.inspect_exec(&exec.id).await?;
        if let Some(code) = inspect.exit_code {
            if code != 0 {
                anyhow::bail!(
                    "Command exited with code {code} in container '{container}': {output}"
                );
            }
        }

        Ok(output)
    }
}
