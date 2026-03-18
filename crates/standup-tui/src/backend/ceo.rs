use std::io::Write;

use anyhow::Context;
use standup_core::{
    ceo::{ideas, prompts},
    config::{Config, MemoryConfig},
    memory::{self, extraction},
    orchestrator::{
        invoke::{CommandRunner, RealCommandRunner},
        stream,
    },
};
use tokio::io::AsyncBufReadExt;

use super::{DbConn, embedder::LocalEmbedder};

/// Run the CEO agent in CLI mode with streaming output.
///
/// Gathers context (past artifacts, memories, existing ideas), invokes the
/// claude CLI with extended tools, streams output to stdout, and extracts
/// memories afterward.
#[allow(clippy::too_many_lines)]
pub async fn run_ceo(db: &DbConn, embedder: Option<&LocalEmbedder>) -> anyhow::Result<()> {
    // 1. Ensure ideas directory exists
    let ideas_dir = Config::ideas_dir().context("resolving ideas directory")?;
    let ideas_dir_str = ideas_dir.to_string_lossy().to_string();

    // 2. Scan for next idea number and existing ideas
    let next_number = ideas::next_idea_number(&ideas_dir)?;
    let existing_ideas = ideas::list_ideas(&ideas_dir)?;

    eprintln!("CEO researching ideas (next number: {next_number:03})...\n");

    // 3. Retrieve CEO memories and artifact summaries from DB
    let (memories_prompt, artifact_summaries) = {
        let conn = db.lock().await;
        let config = MemoryConfig::default();
        let memories = memory::retrieve_memories_text_only(&conn, &["ceo", "shared"], 8, &config)?;
        let prompt_memories = memory::memories_to_prompt(&memories);
        let summaries = prompts::load_artifact_summaries(&conn)?;
        drop(conn);
        (prompt_memories, summaries)
    };

    // 5. Build CEO prompt
    let prompt = prompts::build_ceo_prompt(
        next_number,
        &ideas_dir_str,
        &existing_ideas,
        &memories_prompt,
        &artifact_summaries,
    )?;

    // 6. Snapshot idea files before invocation (to detect new ones later)
    let ideas_before: std::collections::HashSet<String> = list_idea_files(&ideas_dir)?;

    // 7. Spawn claude CLI with streaming
    let working_dir = std::env::current_dir().context("getting working directory")?;
    let full_text = stream_claude(&prompt, &working_dir).await?;

    // 8. Report new ideas created
    let ideas_after: std::collections::HashSet<String> = list_idea_files(&ideas_dir)?;
    let new_ideas: Vec<&String> = ideas_after.difference(&ideas_before).collect();
    if new_ideas.is_empty() {
        eprintln!("\nNo new idea files were created.");
    } else {
        eprintln!("\nCreated {} new idea(s):", new_ideas.len());
        for name in &new_ideas {
            eprintln!("  .standup/ideas/{name}");
        }
    }

    // 9. Extract and store CEO memories (best-effort)
    if !full_text.is_empty() {
        extract_ceo_memories(db, embedder, &full_text, &working_dir).await;
    }

    Ok(())
}

/// Spawn the claude CLI and stream output to stdout, returning the accumulated text.
async fn stream_claude(prompt: &str, working_dir: &std::path::Path) -> anyhow::Result<String> {
    use tokio::{io::AsyncWriteExt, process::Command};

    let mut cmd = Command::new("claude");
    cmd.args(["-p", "--verbose", "--output-format", "stream-json"])
        .args(["--model", "sonnet"])
        .args(["--allowedTools", "Read,Glob,Grep,WebSearch,WebFetch,Write,Bash"])
        .current_dir(working_dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::inherit())
        .kill_on_drop(true);

    let mut child =
        cmd.spawn().context("spawning claude CLI — is `claude` installed and in PATH?")?;

    // Write prompt to stdin, then close for EOF
    let mut stdin = child.stdin.take().context("capturing claude stdin")?;
    stdin.write_all(prompt.as_bytes()).await.context("writing CEO prompt")?;
    stdin.shutdown().await.context("closing stdin")?;
    drop(stdin);

    // Read stdout line by line, parse and display
    let stdout = child.stdout.take().context("capturing claude stdout")?;
    let mut reader = tokio::io::BufReader::new(stdout).lines();
    let mut full_text = String::new();
    let mut cost_usd = 0.0f64;
    let mut duration_ms = 0u64;

    let mut stdout_handle = std::io::stdout();

    while let Some(line) = reader.next_line().await.context("reading claude output")? {
        // Try to extract text content
        if let Some(text) = stream::parse_text_line(&line) {
            let _ = stdout_handle.write_all(text.as_bytes());
            let _ = stdout_handle.flush();
            full_text.push_str(&text);
            continue;
        }

        // Try to extract tool use indicator
        if let Some(tool_name) = stream::parse_tool_use_line(&line) {
            // Print dim indicator
            let _ = writeln!(stdout_handle, "\n\x1b[2m[{tool_name}...]\x1b[0m");
            let _ = stdout_handle.flush();
            continue;
        }

        // Try to extract result metadata
        if let Some(result) = stream::parse_result_line(&line) {
            cost_usd = result.cost_usd;
            duration_ms = result.duration_ms;
        }
    }

    // Wait for process to finish
    let status = child.wait().await.context("waiting for claude")?;
    if !status.success() {
        anyhow::bail!("claude CLI exited with {status}");
    }

    // Print summary
    #[allow(clippy::cast_precision_loss)]
    let duration_secs = duration_ms as f64 / 1000.0;
    eprintln!("\n\x1b[2m--- CEO session complete (${cost_usd:.4}, {duration_secs:.1}s) ---\x1b[0m");

    Ok(full_text)
}

/// Extract and store memories from the CEO's response (best-effort).
async fn extract_ceo_memories(
    db: &DbConn,
    embedder: Option<&LocalEmbedder>,
    ceo_response: &str,
    working_dir: &std::path::Path,
) {
    let prompt = extraction::build_extraction_prompt(
        "ceo",
        "Research and generate product ideas",
        ceo_response,
    );

    let runner = RealCommandRunner;
    let result = match runner.run_claude(&prompt, "haiku", working_dir).await {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("CEO memory extraction call failed: {e:#}");
            return;
        }
    };

    let extracted = extraction::parse_extraction_response(&result.output);
    if extracted.is_empty() {
        return;
    }

    let new_memories = extraction::to_memory_params(&extracted, "ceo", None);
    if new_memories.is_empty() {
        return;
    }

    tracing::info!(count = new_memories.len(), "extracted CEO memories");

    // Batch-embed memory contents
    let contents: Vec<String> = new_memories.iter().map(|m| m.content.clone()).collect();
    let embeddings = if let Some(e) = embedder {
        match e.embed(&contents).await {
            Ok(embs) => Some(embs),
            Err(e) => {
                tracing::warn!("CEO memory batch embedding failed: {e:#}");
                None
            }
        }
    } else {
        None
    };

    // Store each memory + its embedding
    let conn = db.lock().await;
    for (i, params) in new_memories.iter().enumerate() {
        match memory::store_memory(&conn, params) {
            Ok(memory_id) => {
                if let Some(ref embs) = embeddings {
                    if let Some(embedding) = embs.get(i) {
                        if let Err(e) =
                            standup_db::memories::insert_embedding(&conn, memory_id, embedding)
                        {
                            tracing::warn!(
                                "failed to store CEO memory embedding {memory_id}: {e:#}"
                            );
                        }
                    }
                }
            }
            Err(e) => tracing::warn!("failed to store CEO memory: {e:#}"),
        }
    }
}

/// List all `.md` filenames in the ideas directory.
fn list_idea_files(
    ideas_dir: &std::path::Path,
) -> anyhow::Result<std::collections::HashSet<String>> {
    let mut files = std::collections::HashSet::new();
    if !ideas_dir.exists() {
        return Ok(files);
    }
    for entry in std::fs::read_dir(ideas_dir)? {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str() {
            if std::path::Path::new(name)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
            {
                files.insert(name.to_string());
            }
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_idea_files_empty() {
        let dir = tempfile::tempdir().unwrap();
        let files = list_idea_files(dir.path()).unwrap();
        assert!(files.is_empty());
    }

    #[test]
    fn list_idea_files_finds_md() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("001-foo.md"), "content").unwrap();
        std::fs::write(dir.path().join("002-bar.md"), "content").unwrap();
        std::fs::write(dir.path().join("notes.txt"), "content").unwrap();

        let files = list_idea_files(dir.path()).unwrap();
        assert_eq!(files.len(), 2);
        assert!(files.contains("001-foo.md"));
        assert!(files.contains("002-bar.md"));
    }

    #[test]
    fn list_idea_files_nonexistent_dir() {
        let path = std::path::PathBuf::from("/tmp/nonexistent-ceo-test-98765");
        let files = list_idea_files(&path).unwrap();
        assert!(files.is_empty());
    }
}
