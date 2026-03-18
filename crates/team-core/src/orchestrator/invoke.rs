use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::Context;

use crate::{agents::AgentRole, orchestrator::stream};

/// Result of invoking a claude agent.
#[derive(Debug, Clone)]
pub struct AgentResult {
    pub output: String,
    pub cost_usd: f64,
    pub duration: Duration,
    pub turns: u32,
    pub success: bool,
}

/// Parameters for invoking an agent.
#[derive(Debug, Clone)]
pub struct AgentInvocation {
    pub role: AgentRole,
    pub prompt: String,
    pub working_dir: PathBuf,
    /// Override the role's default model (e.g. use "haiku" for lightweight routing tasks).
    pub model_override: Option<&'static str>,
}

/// Trait for running the claude CLI. Mockable for testing.
#[cfg_attr(test, mockall::automock)]
pub trait CommandRunner: Send + Sync {
    /// Run claude with the given prompt, model, and working directory.
    fn run_claude(
        &self,
        prompt: &str,
        model: &str,
        working_dir: &Path,
    ) -> impl std::future::Future<Output = anyhow::Result<AgentResult>> + Send;
}

/// Real implementation that spawns the claude CLI process.
pub struct RealCommandRunner;

impl CommandRunner for RealCommandRunner {
    async fn run_claude(
        &self,
        prompt: &str,
        model: &str,
        working_dir: &Path,
    ) -> anyhow::Result<AgentResult> {
        use tokio::{io::AsyncWriteExt, process::Command};

        tracing::info!(model, working_dir = %working_dir.display(), prompt_len = prompt.len(), "spawning claude CLI");

        let mut cmd = Command::new("claude");
        cmd.args(["-p", "--verbose", "--output-format", "stream-json"])
            .args(["--model", model])
            .args(["--allowedTools", "Edit,Write,Read,Glob,Grep,Bash"])
            .current_dir(working_dir)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);

        let mut child =
            cmd.spawn().context("spawning claude CLI — is `claude` installed and in PATH?")?;

        // Write prompt via stdin, then drop to send EOF (matches oven-cli pattern)
        let mut stdin = child.stdin.take().context("capturing claude stdin")?;
        stdin.write_all(prompt.as_bytes()).await.context("writing prompt")?;
        stdin.shutdown().await.context("closing stdin")?;
        drop(stdin);

        tracing::info!("waiting for claude response...");

        // Wait for completion with timeout (4 minutes)
        let output = tokio::time::timeout(Duration::from_secs(240), child.wait_with_output())
            .await
            .context("claude CLI timed out after 240 seconds")?
            .context("waiting for claude")?;

        let stderr_str = String::from_utf8_lossy(&output.stderr);
        if !stderr_str.is_empty() {
            tracing::debug!(stderr = %stderr_str, "claude stderr");
        }

        if !output.status.success() {
            let stdout_str = String::from_utf8_lossy(&output.stdout);
            tracing::error!(
                status = %output.status,
                stderr = %stderr_str,
                stdout = %stdout_str,
                "claude CLI failed"
            );
            anyhow::bail!("claude CLI exited with {}: {stderr_str}", output.status);
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        tracing::info!(stdout_len = stdout.len(), "claude response received");
        let stream_result = stream::parse_stream_output(&stdout);

        Ok(AgentResult {
            output: stream_result.output,
            cost_usd: stream_result.cost_usd,
            duration: Duration::from_millis(stream_result.duration_ms),
            turns: stream_result.turns,
            success: true,
        })
    }
}

/// Invoke an agent using the given command runner.
pub async fn invoke_agent<R: CommandRunner>(
    runner: &R,
    invocation: &AgentInvocation,
) -> anyhow::Result<AgentResult> {
    let model = invocation.model_override.unwrap_or_else(|| invocation.role.model());
    runner
        .run_claude(&invocation.prompt, model, &invocation.working_dir)
        .await
        .with_context(|| format!("invoking {} agent", invocation.role.display_name()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn invoke_agent_with_mock() {
        let mut mock = MockCommandRunner::new();
        mock.expect_run_claude().returning(|prompt, _model, _dir| {
            let owned = prompt.to_string();
            Box::pin(async move {
                assert!(owned.contains("test prompt"));
                Ok(AgentResult {
                    output: "Agent response".into(),
                    cost_usd: 0.01,
                    duration: Duration::from_secs(1),
                    turns: 1,
                    success: true,
                })
            })
        });

        let invocation = AgentInvocation {
            role: AgentRole::Pm,
            prompt: "test prompt".into(),
            working_dir: PathBuf::from("/tmp"),
            model_override: None,
        };

        let result = invoke_agent(&mock, &invocation).await.unwrap();
        assert_eq!(result.output, "Agent response");
        assert!(result.success);
    }

    #[tokio::test]
    async fn invoke_agent_propagates_error() {
        let mut mock = MockCommandRunner::new();
        mock.expect_run_claude()
            .returning(|_, _, _| Box::pin(async { Err(anyhow::anyhow!("claude not found")) }));

        let invocation = AgentInvocation {
            role: AgentRole::Architect,
            prompt: "test".into(),
            working_dir: PathBuf::from("/tmp"),
            model_override: None,
        };

        let err = invoke_agent(&mock, &invocation).await.unwrap_err();
        assert!(err.to_string().contains("Architect"));
    }

    #[tokio::test]
    async fn invoke_agent_model_override() {
        let mut mock = MockCommandRunner::new();
        mock.expect_run_claude().returning(|_prompt, model, _dir| {
            let model = model.to_string();
            Box::pin(async move {
                assert_eq!(model, "haiku", "model override should take effect");
                Ok(AgentResult {
                    output: "ok".into(),
                    cost_usd: 0.001,
                    duration: Duration::from_secs(1),
                    turns: 1,
                    success: true,
                })
            })
        });

        let invocation = AgentInvocation {
            role: AgentRole::Pm, // default model is "sonnet"
            prompt: "test".into(),
            working_dir: PathBuf::from("/tmp"),
            model_override: Some("haiku"),
        };

        let result = invoke_agent(&mock, &invocation).await.unwrap();
        assert!(result.success);
    }

    /// Helper that mirrors the heartbeat drafting override logic.
    fn drafting_model_override(role: AgentRole) -> Option<&'static str> {
        if role.model() == "opus" { Some("sonnet") } else { None }
    }

    #[tokio::test]
    async fn drafting_override_downgrades_architect_to_sonnet() {
        let mut mock = MockCommandRunner::new();
        mock.expect_run_claude().returning(|_prompt, model, _dir| {
            let model = model.to_string();
            Box::pin(async move {
                assert_eq!(model, "sonnet", "architect should use sonnet for drafting");
                Ok(AgentResult {
                    output: "draft".into(),
                    cost_usd: 0.01,
                    duration: Duration::from_secs(1),
                    turns: 1,
                    success: true,
                })
            })
        });

        let role = AgentRole::Architect;
        let invocation = AgentInvocation {
            role,
            prompt: "draft a PRD".into(),
            working_dir: PathBuf::from("/tmp"),
            model_override: drafting_model_override(role),
        };

        let result = invoke_agent(&mock, &invocation).await.unwrap();
        assert!(result.success);
    }

    #[tokio::test]
    async fn drafting_override_downgrades_senior_dev_to_sonnet() {
        let mut mock = MockCommandRunner::new();
        mock.expect_run_claude().returning(|_prompt, model, _dir| {
            let model = model.to_string();
            Box::pin(async move {
                assert_eq!(model, "sonnet", "senior dev should use sonnet for drafting");
                Ok(AgentResult {
                    output: "draft".into(),
                    cost_usd: 0.01,
                    duration: Duration::from_secs(1),
                    turns: 1,
                    success: true,
                })
            })
        });

        let role = AgentRole::SeniorDev;
        let invocation = AgentInvocation {
            role,
            prompt: "draft an RFC".into(),
            working_dir: PathBuf::from("/tmp"),
            model_override: drafting_model_override(role),
        };

        let result = invoke_agent(&mock, &invocation).await.unwrap();
        assert!(result.success);
    }

    #[tokio::test]
    async fn drafting_override_keeps_sonnet_roles_unchanged() {
        let mut mock = MockCommandRunner::new();
        mock.expect_run_claude().returning(|_prompt, model, _dir| {
            let model = model.to_string();
            Box::pin(async move {
                assert_eq!(model, "sonnet", "PM should stay on sonnet (no override)");
                Ok(AgentResult {
                    output: "draft".into(),
                    cost_usd: 0.01,
                    duration: Duration::from_secs(1),
                    turns: 1,
                    success: true,
                })
            })
        });

        let role = AgentRole::Pm;
        assert!(drafting_model_override(role).is_none());
        let invocation = AgentInvocation {
            role,
            prompt: "draft a PRD".into(),
            working_dir: PathBuf::from("/tmp"),
            model_override: drafting_model_override(role),
        };

        let result = invoke_agent(&mock, &invocation).await.unwrap();
        assert!(result.success);
    }

    #[tokio::test]
    async fn drafting_override_keeps_haiku_roles_unchanged() {
        let mut mock = MockCommandRunner::new();
        mock.expect_run_claude().returning(|_prompt, model, _dir| {
            let model = model.to_string();
            Box::pin(async move {
                assert_eq!(model, "haiku", "QE should stay on haiku (no override)");
                Ok(AgentResult {
                    output: "draft".into(),
                    cost_usd: 0.001,
                    duration: Duration::from_secs(1),
                    turns: 1,
                    success: true,
                })
            })
        });

        let role = AgentRole::Qe;
        assert!(drafting_model_override(role).is_none());
        let invocation = AgentInvocation {
            role,
            prompt: "draft".into(),
            working_dir: PathBuf::from("/tmp"),
            model_override: drafting_model_override(role),
        };

        let result = invoke_agent(&mock, &invocation).await.unwrap();
        assert!(result.success);
    }
}
