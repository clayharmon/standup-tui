use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::Context;
use tokio::sync::mpsc;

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

impl RealCommandRunner {
    /// Run claude CLI with incremental streaming of text chunks.
    ///
    /// Text chunks are sent through `text_tx` as they arrive from stdout.
    /// Returns the final `AgentResult` when the process completes.
    pub async fn run_claude_streaming(
        &self,
        prompt: &str,
        model: &str,
        working_dir: &Path,
        text_tx: mpsc::UnboundedSender<String>,
    ) -> anyhow::Result<AgentResult> {
        use tokio::{
            io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
            process::Command,
        };

        tracing::info!(
            model,
            working_dir = %working_dir.display(),
            prompt_len = prompt.len(),
            "spawning claude CLI (streaming)"
        );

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

        // Write prompt via stdin, then drop to send EOF
        let mut stdin = child.stdin.take().context("capturing claude stdin")?;
        stdin.write_all(prompt.as_bytes()).await.context("writing prompt")?;
        stdin.shutdown().await.context("closing stdin")?;
        drop(stdin);

        tracing::info!("streaming claude response...");

        let stdout = child.stdout.take().context("capturing claude stdout")?;
        let stderr_pipe = child.stderr.take().context("capturing claude stderr")?;

        // Read stderr concurrently so it doesn't block stdout
        let stderr_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            let mut reader = stderr_pipe;
            AsyncReadExt::read_to_end(&mut reader, &mut buf).await.ok();
            String::from_utf8_lossy(&buf).to_string()
        });

        // Read stdout lines incrementally, streaming text chunks as they arrive
        let mut lines = BufReader::new(stdout).lines();
        let mut text_parts = Vec::new();
        let mut stream_meta = stream::StreamResult::default();

        let read_result = tokio::time::timeout(Duration::from_secs(240), async {
            while let Some(line) = lines.next_line().await.context("reading claude stdout")? {
                if let Some(text) = stream::parse_text_line(&line) {
                    let _ = text_tx.send(text.clone());
                    text_parts.push(text);
                }
                if let Some(r) = stream::parse_result_line(&line) {
                    stream_meta = r;
                }
            }
            Ok::<(), anyhow::Error>(())
        })
        .await;

        // Drop sender to signal no more chunks
        drop(text_tx);

        match read_result {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(e),
            Err(_) => anyhow::bail!("claude CLI timed out after 240 seconds"),
        }

        let status = child.wait().await.context("waiting for claude process")?;
        let stderr_str = stderr_task.await.unwrap_or_default();

        if !stderr_str.is_empty() {
            tracing::debug!(stderr = %stderr_str, "claude stderr");
        }

        if !status.success() {
            tracing::error!(status = %status, stderr = %stderr_str, "claude CLI failed");
            anyhow::bail!("claude CLI exited with {status}: {stderr_str}");
        }

        let output = text_parts.join("");
        tracing::info!(output_len = output.len(), "claude streaming complete");

        Ok(AgentResult {
            output,
            cost_usd: stream_meta.cost_usd,
            duration: Duration::from_millis(stream_meta.duration_ms),
            turns: stream_meta.turns,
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

/// Invoke an agent with incremental text streaming via the real CLI.
///
/// Text chunks are sent through `text_tx` as they arrive. Returns the final
/// `AgentResult` when the process completes.
pub async fn invoke_agent_streaming(
    runner: &RealCommandRunner,
    invocation: &AgentInvocation,
    text_tx: mpsc::UnboundedSender<String>,
) -> anyhow::Result<AgentResult> {
    let model = invocation.model_override.unwrap_or_else(|| invocation.role.model());
    runner
        .run_claude_streaming(&invocation.prompt, model, &invocation.working_dir, text_tx)
        .await
        .with_context(|| format!("invoking {} agent (streaming)", invocation.role.display_name()))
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

    #[tokio::test]
    async fn all_roles_use_sonnet_by_default() {
        for role in AgentRole::ALL {
            let mut mock = MockCommandRunner::new();
            mock.expect_run_claude().returning(|_prompt, model, _dir| {
                let model = model.to_string();
                Box::pin(async move {
                    assert_eq!(model, "sonnet", "all roles should default to sonnet");
                    Ok(AgentResult {
                        output: "ok".into(),
                        cost_usd: 0.01,
                        duration: Duration::from_secs(1),
                        turns: 1,
                        success: true,
                    })
                })
            });

            let invocation = AgentInvocation {
                role,
                prompt: "test".into(),
                working_dir: PathBuf::from("/tmp"),
                model_override: None,
            };

            let result = invoke_agent(&mock, &invocation).await.unwrap();
            assert!(result.success, "{role:?} should succeed");
        }
    }

    /// Test the streaming read loop pattern: lines are parsed incrementally
    /// and text chunks are sent through the channel as they arrive.
    #[tokio::test]
    async fn streaming_sends_chunks_incrementally_through_channel() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

        let (chunk_tx, mut chunk_rx) = mpsc::unbounded_channel::<String>();

        let (mut writer, reader) = tokio::io::duplex(4096);

        // Simulate stream-json output arriving line by line
        let write_task = tokio::spawn(async move {
            let lines = [
                r#"{"type":"system","subtype":"init","session_id":"s1"}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Hello "}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Read","input":{}}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"world!"}]}}"#,
                r#"{"type":"result","result":{"total_cost_usd":0.05,"duration_ms":1000,"num_turns":2,"session_id":"s1"}}"#,
            ];
            for line in lines {
                writer.write_all(format!("{line}\n").as_bytes()).await.unwrap();
            }
            // Drop writer to signal EOF
        });

        // Replicate the core streaming read loop from run_claude_streaming
        let read_task = tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            let mut text_parts = Vec::new();
            let mut stream_meta = stream::StreamResult::default();

            while let Some(line) = lines.next_line().await.unwrap() {
                if let Some(text) = stream::parse_text_line(&line) {
                    let _ = chunk_tx.send(text.clone());
                    text_parts.push(text);
                }
                if let Some(r) = stream::parse_result_line(&line) {
                    stream_meta = r;
                }
            }

            (text_parts.join(""), stream_meta)
        });

        write_task.await.unwrap();
        let (output, meta) = read_task.await.unwrap();

        // Verify accumulated output
        assert_eq!(output, "Hello world!");
        assert!((meta.cost_usd - 0.05).abs() < f64::EPSILON);
        assert_eq!(meta.duration_ms, 1000);
        assert_eq!(meta.turns, 2);
        assert_eq!(meta.session_id, "s1");

        // Verify chunks arrived incrementally through the channel
        assert_eq!(chunk_rx.recv().await.unwrap(), "Hello ");
        assert_eq!(chunk_rx.recv().await.unwrap(), "world!");
        // Channel should be closed (sender dropped when read loop ended)
        assert!(chunk_rx.recv().await.is_none());
    }

    /// Test that `tool_use` and system events don't produce text chunks.
    #[tokio::test]
    async fn streaming_skips_non_text_events() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

        let (chunk_tx, mut chunk_rx) = mpsc::unbounded_channel::<String>();

        let (mut writer, reader) = tokio::io::duplex(4096);

        let write_task = tokio::spawn(async move {
            let lines = [
                r#"{"type":"system","subtype":"init","session_id":"s1"}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{}}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"ok"}]}}"#,
                r#"{"type":"result","result":{"total_cost_usd":0.01,"duration_ms":500,"num_turns":1,"session_id":"s2"}}"#,
            ];
            for line in lines {
                writer.write_all(format!("{line}\n").as_bytes()).await.unwrap();
            }
        });

        let read_task = tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Some(line) = lines.next_line().await.unwrap() {
                if let Some(text) = stream::parse_text_line(&line) {
                    let _ = chunk_tx.send(text);
                }
            }
        });

        write_task.await.unwrap();
        read_task.await.unwrap();

        // No text chunks should have been sent
        assert!(chunk_rx.recv().await.is_none());
    }

    /// Test the channel forwarding pattern used by TUI callers.
    #[tokio::test]
    async fn chunk_forwarding_preserves_order() {
        let (chunk_tx, mut chunk_rx) = mpsc::unbounded_channel::<String>();
        let (result_tx, mut result_rx) = mpsc::unbounded_channel::<String>();

        // Simulate the forwarding task pattern from discussion.rs
        let forward_task = tokio::spawn(async move {
            while let Some(text) = chunk_rx.recv().await {
                let _ = result_tx.send(format!("[forwarded] {text}"));
            }
        });

        // Simulate streaming chunks arriving
        chunk_tx.send("chunk1".into()).unwrap();
        chunk_tx.send("chunk2".into()).unwrap();
        chunk_tx.send("chunk3".into()).unwrap();
        drop(chunk_tx);

        let _ = forward_task.await;

        assert_eq!(result_rx.recv().await.unwrap(), "[forwarded] chunk1");
        assert_eq!(result_rx.recv().await.unwrap(), "[forwarded] chunk2");
        assert_eq!(result_rx.recv().await.unwrap(), "[forwarded] chunk3");
        assert!(result_rx.recv().await.is_none());
    }
}
