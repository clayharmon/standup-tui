use std::{fmt::Write, path::Path};

use anyhow::Context;
use standup_api::types::CostInfo;
use standup_core::{
    agents::{AgentRole, prompts},
    config::MemoryConfig,
    memory::{self, extraction},
    orchestrator::{
        invoke::{self, AgentInvocation, CommandRunner, RealCommandRunner},
        routing::{self, RecentMessage},
    },
    phases::Phase,
};
use tokio::sync::mpsc;

use super::{
    DbConn,
    embedder::LocalEmbedder,
    session_manager::{self, AgentMessageParams},
};
use crate::event::AppEvent;

/// Run a full team discussion in response to a user message.
///
/// Spawned as a background task. Stores the message, routes via PM,
/// invokes selected agents, and streams results to the TUI.
pub async fn run_discussion(
    db: DbConn,
    tx: mpsc::UnboundedSender<AppEvent>,
    session_id: String,
    phase: Phase,
    user_message: String,
    forced_speakers: Vec<AgentRole>,
    embedder: Option<LocalEmbedder>,
) {
    if let Err(e) = run_discussion_inner(
        &db,
        &tx,
        &session_id,
        phase,
        &user_message,
        &forced_speakers,
        embedder.as_ref(),
    )
    .await
    {
        let _ =
            tx.send(AppEvent::AgentStreamError { agent: AgentRole::Pm, error: format!("{e:#}") });
    }
}

#[allow(clippy::significant_drop_tightening)]
async fn run_discussion_inner(
    db: &DbConn,
    tx: &mpsc::UnboundedSender<AppEvent>,
    session_id: &str,
    phase: Phase,
    user_message: &str,
    forced_speakers: &[AgentRole],
    embedder: Option<&LocalEmbedder>,
) -> anyhow::Result<()> {
    // 1. Store user message
    session_manager::store_user_message(db, session_id, phase.db_key(), user_message).await?;

    // 2. Get recent messages for routing context
    let recent = {
        let conn = db.lock().await;
        let msgs = standup_db::messages::get_recent(&conn, session_id, 10)?;
        msgs.into_iter()
            .map(|m| RecentMessage { role: m.role, content: m.content })
            .collect::<Vec<_>>()
    };

    // 3. Build routing prompt and invoke PM for routing decision
    let forced_names: Vec<String> =
        forced_speakers.iter().map(|r| r.db_key().to_string()).collect();
    let routing_prompt =
        routing::build_routing_prompt(phase.db_key(), &recent, user_message, &forced_names)?;

    let runner = RealCommandRunner;
    let working_dir = std::env::current_dir().context("getting working directory")?;

    tracing::info!("invoking PM for routing decision...");
    let routing_result = standup_core::orchestrator::invoke::invoke_agent(
        &runner,
        &AgentInvocation {
            role: AgentRole::Pm,
            prompt: routing_prompt,
            working_dir: working_dir.clone(),
            model_override: None,
        },
    )
    .await
    .context("PM routing call")?;
    tracing::info!(output = %routing_result.output, "PM routing response");

    // 4. Parse routing decision
    let mut decision =
        routing::parse_routing_response(&routing_result.output).unwrap_or_else(|_| {
            // Fallback: if routing fails, just have PM and Architect respond
            standup_core::orchestrator::RoutingDecision {
                speakers: vec!["pm".into(), "architect".into()],
                order: standup_core::orchestrator::SpeakingOrder::Sequential,
                pm_commentary: Some(routing_result.output.clone()),
            }
        });

    routing::merge_forced_speakers(&mut decision, forced_speakers);

    // 5. If PM has commentary, show it
    if let Some(ref commentary) = decision.pm_commentary {
        let _ = tx.send(AppEvent::AgentStreamStart { agent: AgentRole::Pm });
        let _ =
            tx.send(AppEvent::AgentStreamChunk { agent: AgentRole::Pm, text: commentary.clone() });
        let _ = tx.send(AppEvent::AgentStreamEnd {
            agent: AgentRole::Pm,
            cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
        });

        session_manager::store_agent_message(
            db,
            &AgentMessageParams {
                session_id,
                role: "pm",
                content: commentary,
                phase: phase.db_key(),
                model: AgentRole::Pm.model(),
                input_tokens: 0,
                output_tokens: 0,
                cost_usd: routing_result.cost_usd,
            },
        )
        .await?;
    }

    // 6. Invoke each selected speaker
    let speakers = decision.speaker_roles();
    tracing::info!(?speakers, "invoking speakers");
    for role in speakers {
        if role == AgentRole::Pm && decision.pm_commentary.is_some() {
            continue;
        }

        if let Err(e) = invoke_speaker(
            db,
            tx,
            &runner,
            session_id,
            phase,
            role,
            user_message,
            &recent,
            &working_dir,
            embedder,
        )
        .await
        {
            let _ = tx.send(AppEvent::AgentStreamError { agent: role, error: format!("{e:#}") });
        }
    }

    // Signal that the discussion round is done (enables heartbeat loop)
    let _ = tx.send(AppEvent::HeartbeatComplete);

    Ok(())
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines, clippy::significant_drop_tightening)]
pub async fn invoke_speaker(
    db: &DbConn,
    tx: &mpsc::UnboundedSender<AppEvent>,
    runner: &RealCommandRunner,
    session_id: &str,
    phase: Phase,
    role: AgentRole,
    user_message: &str,
    recent: &[RecentMessage],
    working_dir: &Path,
    embedder: Option<&LocalEmbedder>,
) -> anyhow::Result<()> {
    // Embed query for semantic retrieval (async, no DB lock needed)
    let query_embedding = if let Some(e) = embedder {
        match e.embed(&[user_message.to_string()]).await {
            Ok(embs) => embs.into_iter().next(),
            Err(e) => {
                tracing::warn!("query embedding failed, falling back to text-only: {e:#}");
                None
            }
        }
    } else {
        None
    };

    // Build system prompt with memories and artifacts
    let (memories_prompt, artifacts_prompt) = {
        let conn = db.lock().await;
        let config = MemoryConfig::default();
        let memories = if let Some(ref embedding) = query_embedding {
            memory::retrieve_memories_semantic(
                &conn,
                embedding,
                &[role.db_key(), "shared"],
                8,
                &config,
            )?
        } else {
            memory::retrieve_memories_text_only(&conn, &[role.db_key(), "shared"], 8, &config)?
        };
        let prompt_memories = memory::memories_to_prompt(&memories);
        let artifacts = standup_core::artifacts::artifacts_for_prompt(&conn, session_id)?;
        (prompt_memories, artifacts)
    };

    let system_prompt =
        prompts::build_system_prompt(role, phase, &memories_prompt, &artifacts_prompt)?;

    // Build full prompt: system + conversation history + user message
    let mut full_prompt = system_prompt;
    full_prompt.push_str("\n\n## Recent Conversation\n");
    for msg in recent {
        let _ = writeln!(full_prompt, "[{}]: {}", msg.role, msg.content);
    }
    let _ = write!(full_prompt, "\n[user]: {user_message}\n");
    full_prompt.push_str(concat!(
        "\n\nIMPORTANT style rules for your response:\n",
        "- Talk like a real person in a casual team chat, not a formal document\n",
        "- Keep it SHORT — 2-4 sentences max for a normal reply\n",
        "- No numbered lists, no **bold headers**, no markdown formatting\n",
        "- Use plain bullet points (- ) only if listing quick ideas\n",
        "- Use natural paragraph breaks, not walls of text\n",
        "- Don't repeat what others said, just add your perspective\n",
        "- Be direct — say what you think, skip the preamble\n",
    ));

    // Signal streaming start
    let _ = tx.send(AppEvent::AgentStreamStart { agent: role });

    // Create channel for incremental text chunks and forward to TUI event bus
    let (chunk_tx, mut chunk_rx) = mpsc::unbounded_channel::<String>();
    let tx_fwd = tx.clone();
    let forward_task = tokio::spawn(async move {
        while let Some(text) = chunk_rx.recv().await {
            let _ = tx_fwd.send(AppEvent::AgentStreamChunk { agent: role, text });
        }
    });

    // Invoke claude CLI with streaming
    let invoke_result = invoke::invoke_agent_streaming(
        runner,
        &AgentInvocation {
            role,
            prompt: full_prompt,
            working_dir: working_dir.to_path_buf(),
            model_override: None,
        },
        chunk_tx,
    )
    .await
    .context("invoking agent");

    // Wait for all chunks to be forwarded before continuing
    let _ = forward_task.await;
    let result = invoke_result?;

    let actual_cost = result.cost_usd;
    let _ = tx.send(AppEvent::AgentStreamEnd {
        agent: role,
        cost: CostInfo {
            model: role.model().to_string(),
            input_tokens: 0,
            output_tokens: 0,
            cost_usd: actual_cost,
        },
    });

    // Store response in DB
    session_manager::store_agent_message(
        db,
        &AgentMessageParams {
            session_id,
            role: role.db_key(),
            content: &result.output,
            phase: phase.db_key(),
            model: role.model(),
            input_tokens: 0,
            output_tokens: 0,
            cost_usd: actual_cost,
        },
    )
    .await?;

    // Extract and store memories from the response (best-effort)
    extract_and_store_memories(
        db,
        runner,
        embedder,
        session_id,
        role,
        user_message,
        &result.output,
        working_dir,
    )
    .await;

    Ok(())
}

/// Extract memories from an agent response via Haiku, then store with embeddings.
///
/// Failures are logged but never propagate — memory extraction is best-effort
/// and must not block the discussion flow.
#[allow(clippy::too_many_arguments)]
async fn extract_and_store_memories(
    db: &DbConn,
    runner: &RealCommandRunner,
    embedder: Option<&LocalEmbedder>,
    session_id: &str,
    role: AgentRole,
    user_message: &str,
    agent_response: &str,
    working_dir: &Path,
) {
    // 1. Build extraction prompt and invoke Haiku
    let prompt = extraction::build_extraction_prompt(role.db_key(), user_message, agent_response);
    let result = match runner.run_claude(&prompt, "haiku", working_dir).await {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("memory extraction call failed: {e:#}");
            return;
        }
    };

    let extracted = extraction::parse_extraction_response(&result.output);
    if extracted.is_empty() {
        return;
    }

    let new_memories = extraction::to_memory_params(&extracted, role.db_key(), Some(session_id));
    if new_memories.is_empty() {
        return;
    }

    tracing::info!(
        agent = role.db_key(),
        count = new_memories.len(),
        "extracted memories from response"
    );

    // 2. Batch-embed all extracted memory contents
    let contents: Vec<String> = new_memories.iter().map(|m| m.content.clone()).collect();
    let embeddings = if let Some(e) = embedder {
        match e.embed(&contents).await {
            Ok(embs) => Some(embs),
            Err(e) => {
                tracing::warn!("batch embedding failed: {e:#}");
                None
            }
        }
    } else {
        None
    };

    // 3. Store each memory + its embedding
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
                                "failed to store embedding for memory {memory_id}: {e:#}"
                            );
                        }
                    }
                }
            }
            Err(e) => tracing::warn!("failed to store extracted memory: {e:#}"),
        }
    }
}
