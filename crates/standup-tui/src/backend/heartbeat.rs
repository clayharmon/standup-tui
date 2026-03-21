use anyhow::Context;
use standup_api::types::CostInfo;
use standup_core::{
    agents::AgentRole,
    orchestrator::{
        actions::{PmAction, parse_pm_action},
        drafting::{self, DraftingContext},
        invoke::{self, AgentInvocation, RealCommandRunner},
        routing::RecentMessage,
        steering,
    },
};
use tokio::sync::mpsc;

use super::{
    DbConn,
    session_manager::{self, AgentMessageParams},
};
use crate::event::AppEvent;

/// Maximum heartbeat cycles before autopilot pauses.
const MAX_BEATS: u32 = 200;

/// Run one heartbeat cycle: evaluate session state, invoke PM for action, execute it.
pub async fn run_heartbeat(
    db: DbConn,
    tx: mpsc::UnboundedSender<AppEvent>,
    session_id: String,
    beat_count: u32,
    user_interjection: Option<String>,
    embedder: Option<super::embedder::LocalEmbedder>,
) {
    if let Err(e) = run_heartbeat_inner(
        &db,
        &tx,
        &session_id,
        beat_count,
        user_interjection.as_deref(),
        embedder.as_ref(),
    )
    .await
    {
        tracing::error!("Heartbeat error: {e:#}");
        let _ = tx.send(AppEvent::AgentStreamError {
            agent: AgentRole::Pm,
            error: format!("Heartbeat error: {e:#}"),
        });
    }
    let _ = tx.send(AppEvent::HeartbeatComplete);
}

#[allow(clippy::too_many_lines, clippy::significant_drop_tightening, clippy::cognitive_complexity)]
async fn run_heartbeat_inner(
    db: &DbConn,
    tx: &mpsc::UnboundedSender<AppEvent>,
    session_id: &str,
    beat_count: u32,
    user_interjection: Option<&str>,
    embedder: Option<&super::embedder::LocalEmbedder>,
) -> anyhow::Result<()> {
    // Safety: enforce beat limit
    if beat_count >= MAX_BEATS {
        let _ = tx.send(AppEvent::AutopilotPaused {
            reason: format!("Reached maximum beat count ({MAX_BEATS}). Use /auto to resume."),
        });
        return Ok(());
    }

    // 1. Load session state
    let (session_goal, session_phase, recent, work_item_summary, artifact_summary) = {
        let conn = db.lock().await;
        let session = standup_db::sessions::get(&conn, session_id)?
            .ok_or_else(|| anyhow::anyhow!("session not found: {session_id}"))?;

        let phase = standup_core::phases::Phase::from_db_key(&session.phase)
            .unwrap_or(standup_core::phases::Phase::Discovery);

        let msgs = standup_db::messages::get_recent(&conn, session_id, 15)?;
        let recent: Vec<RecentMessage> =
            msgs.into_iter().map(|m| RecentMessage { role: m.role, content: m.content }).collect();

        let wi_summary = standup_core::work_items::summary_for_prompt(&conn, session_id)?;
        let art_summary = build_artifact_summary(&conn, session_id)?;

        (session.goal, phase, recent, wi_summary, art_summary)
    };

    // 2. Load discussion counts and build steering prompt
    let (discussion_count, distinct_speakers) = {
        let conn = db.lock().await;
        let count = standup_db::messages::count_discussion_since_last_artifact(&conn, session_id)?;
        let speakers =
            standup_db::messages::count_distinct_speakers_since_last_artifact(&conn, session_id)?;
        (u32::try_from(count).unwrap_or(0), u32::try_from(speakers).unwrap_or(0))
    };

    let can_set_starting_phase = session_phase == standup_core::phases::Phase::Discovery
        && artifact_summary.is_empty()
        && discussion_count == 0;

    let steering_prompt = steering::build_steering_prompt(
        &session_goal,
        &work_item_summary,
        &artifact_summary,
        &recent,
        user_interjection,
        discussion_count,
        can_set_starting_phase,
    )?;

    // 3. Invoke PM
    let runner = RealCommandRunner;
    let working_dir = std::env::current_dir().context("getting working directory")?;

    tracing::info!(beat = beat_count, "heartbeat: invoking PM for steering decision");
    let _ = tx.send(AppEvent::AgentStreamStart { agent: AgentRole::Pm });

    let pm_result = standup_core::orchestrator::invoke::invoke_agent(
        &runner,
        &AgentInvocation {
            role: AgentRole::Pm,
            prompt: steering_prompt,
            working_dir: working_dir.clone(),
            model_override: Some("haiku"),
        },
    )
    .await
    .context("PM steering call")?;

    tracing::info!(output = %pm_result.output, cost = pm_result.cost_usd, "PM steering response");

    // Store PM's raw response as a message
    session_manager::store_agent_message(
        db,
        &AgentMessageParams {
            session_id,
            role: "pm",
            content: &pm_result.output,
            phase: "steering",
            model: AgentRole::Pm.model(),
            input_tokens: 0,
            output_tokens: 0,
            cost_usd: pm_result.cost_usd,
        },
    )
    .await?;

    // 4. Parse PM action
    let action = parse_pm_action(&pm_result.output);
    tracing::info!(?action, "PM action parsed");

    // 5. Execute action
    match action {
        PmAction::Discuss { speakers, topic, pm_commentary, order: _ } => {
            // Show PM's commentary
            let commentary_text = pm_commentary.unwrap_or(topic);
            let _ = tx.send(AppEvent::AgentStreamChunk {
                agent: AgentRole::Pm,
                text: commentary_text.clone(),
            });
            let _ = tx.send(AppEvent::AgentStreamEnd {
                agent: AgentRole::Pm,
                cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
            });

            // Invoke each speaker
            let roles: Vec<AgentRole> =
                speakers.iter().filter_map(|s| AgentRole::from_db_key(s)).collect();
            for role in roles {
                if role == AgentRole::Pm {
                    continue;
                }
                if let Err(e) = super::discussion::invoke_speaker(
                    db,
                    tx,
                    &runner,
                    session_id,
                    session_phase,
                    role,
                    &commentary_text,
                    &recent,
                    &working_dir,
                    embedder,
                )
                .await
                {
                    let _ = tx
                        .send(AppEvent::AgentStreamError { agent: role, error: format!("{e:#}") });
                }
            }
        }

        PmAction::DraftArtifact { assigned_to, artifact_type, work_item_id, guidance } => {
            // Soft-enforce discussion minimum: require at least 3 distinct speakers OR
            // 4+ total discussion messages before allowing a draft. Parallel discussions
            // (e.g. 3 agents speaking simultaneously) should count as sufficient breadth.
            if distinct_speakers < 3 && discussion_count < 4 {
                tracing::warn!(
                    discussion_count,
                    distinct_speakers,
                    "PM tried to draft with only {discussion_count} discussion messages \
                     from {distinct_speakers} speakers, redirecting to discuss"
                );
                let _ = tx.send(AppEvent::AgentStreamChunk {
                    agent: AgentRole::Pm,
                    text: format!("Let's discuss this more before drafting. {guidance}"),
                });
                let _ = tx.send(AppEvent::AgentStreamEnd {
                    agent: AgentRole::Pm,
                    cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
                });

                let fallback_speakers = [AgentRole::Architect, AgentRole::SeniorDev];
                for role in fallback_speakers {
                    if let Err(e) = super::discussion::invoke_speaker(
                        db,
                        tx,
                        &runner,
                        session_id,
                        session_phase,
                        role,
                        &guidance,
                        &recent,
                        &working_dir,
                        embedder,
                    )
                    .await
                    {
                        let _ = tx.send(AppEvent::AgentStreamError {
                            agent: role,
                            error: format!("{e:#}"),
                        });
                    }
                }
                return Ok(());
            }

            // Auto-correct artifact_type to match work item depth
            let artifact_type = if let Some(wi_id) = work_item_id {
                let conn = db.lock().await;
                let expected =
                    standup_core::work_items::expected_artifact_for_work_item(&conn, wi_id)?;
                drop(conn);
                if artifact_type != expected {
                    tracing::warn!(
                        requested = artifact_type,
                        expected,
                        wi_id,
                        "auto-correcting artifact_type for work item"
                    );
                }
                expected.to_string()
            } else {
                let expected = session_phase.output_artifact();
                if artifact_type != expected {
                    tracing::warn!(
                        requested = artifact_type,
                        expected,
                        "auto-correcting to {expected} (no work_item_id)"
                    );
                }
                expected.to_string()
            };

            // Finish PM stream
            let _ = tx.send(AppEvent::AgentStreamChunk {
                agent: AgentRole::Pm,
                text: format!("Assigning {assigned_to} to draft {artifact_type}..."),
            });
            let _ = tx.send(AppEvent::AgentStreamEnd {
                agent: AgentRole::Pm,
                cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
            });

            let role = AgentRole::from_db_key(&assigned_to)
                .ok_or_else(|| anyhow::anyhow!("unknown agent: {assigned_to}"))?;

            // Load work item context and parent artifact
            let (wi_title, wi_desc, parent_content) = {
                let conn = db.lock().await;
                load_work_item_context(&conn, session_id, work_item_id, &artifact_type)?
            };

            // Build drafting prompt
            let draft_prompt = drafting::build_drafting_prompt(&DraftingContext {
                session_goal: &session_goal,
                artifact_type: &artifact_type,
                work_item_title: &wi_title,
                work_item_description: &wi_desc,
                guidance: &guidance,
                parent_artifact_content: &parent_content,
                recent_messages: &recent,
            })?;

            let _ = tx.send(AppEvent::AgentStreamStart { agent: role });

            let (chunk_tx, mut chunk_rx) = mpsc::unbounded_channel::<String>();
            let tx_fwd = tx.clone();
            let forward_task = tokio::spawn(async move {
                while let Some(text) = chunk_rx.recv().await {
                    let _ = tx_fwd.send(AppEvent::AgentStreamChunk { agent: role, text });
                }
            });

            let invoke_result = invoke::invoke_agent_streaming(
                &runner,
                &AgentInvocation {
                    role,
                    prompt: draft_prompt,
                    working_dir: working_dir.clone(),
                    model_override: None,
                },
                chunk_tx,
            )
            .await
            .context("drafting agent call");

            let _ = forward_task.await;
            let result = invoke_result?;
            let _ = tx.send(AppEvent::AgentStreamEnd {
                agent: role,
                cost: CostInfo {
                    model: role.model().to_string(),
                    input_tokens: 0,
                    output_tokens: 0,
                    cost_usd: result.cost_usd,
                },
            });

            // Store as artifact
            {
                let conn = db.lock().await;
                let phase = match artifact_type.as_str() {
                    "rfc" => "rfc",
                    "user_story" => "user_stories",
                    "impl_plan" => "impl_plan",
                    _ => "discovery",
                };
                standup_db::artifacts::create(
                    &conn,
                    &standup_db::artifacts::NewArtifact {
                        session_id,
                        artifact_type: &artifact_type,
                        title: &wi_title,
                        content: &result.output,
                        phase,
                        created_by: &assigned_to,
                        work_item_id,
                    },
                )?;
            }

            // Store agent message
            session_manager::store_agent_message(
                db,
                &AgentMessageParams {
                    session_id,
                    role: role.db_key(),
                    content: &result.output,
                    phase: "drafting",
                    model: role.model(),
                    input_tokens: 0,
                    output_tokens: 0,
                    cost_usd: result.cost_usd,
                },
            )
            .await?;

            let _ = tx.send(AppEvent::ArtifactDrafted {
                artifact_type: artifact_type.clone(),
                title: wi_title,
                content: result.output.clone(),
            });
        }

        PmAction::ReviseArtifact { assigned_to, artifact_type, work_item_id: _, feedback } => {
            let _ = tx.send(AppEvent::AgentStreamChunk {
                agent: AgentRole::Pm,
                text: format!("Asking {assigned_to} to revise {artifact_type}..."),
            });
            let _ = tx.send(AppEvent::AgentStreamEnd {
                agent: AgentRole::Pm,
                cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
            });

            let role = AgentRole::from_db_key(&assigned_to)
                .ok_or_else(|| anyhow::anyhow!("unknown agent: {assigned_to}"))?;

            // Load current artifact
            let (current_content, artifact_id) = {
                let conn = db.lock().await;
                let artifact =
                    standup_db::artifacts::get_latest_by_type(&conn, session_id, &artifact_type)?
                        .ok_or_else(|| anyhow::anyhow!("no {artifact_type} artifact to revise"))?;
                (artifact.content, artifact.id)
            };

            // Build revision prompt
            let revision_prompt = format!(
                "You are revising the following {artifact_type} artifact based on feedback.\n\n\
                 ## Current Artifact\n{current_content}\n\n\
                 ## Feedback\n{feedback}\n\n\
                 ## Instructions\n\
                 Rewrite the complete artifact incorporating the feedback. \
                 Output only the revised document, no explanation."
            );

            let _ = tx.send(AppEvent::AgentStreamStart { agent: role });

            let (chunk_tx, mut chunk_rx) = mpsc::unbounded_channel::<String>();
            let tx_fwd = tx.clone();
            let forward_task = tokio::spawn(async move {
                while let Some(text) = chunk_rx.recv().await {
                    let _ = tx_fwd.send(AppEvent::AgentStreamChunk { agent: role, text });
                }
            });

            let invoke_result = invoke::invoke_agent_streaming(
                &runner,
                &AgentInvocation {
                    role,
                    prompt: revision_prompt,
                    working_dir: working_dir.clone(),
                    model_override: None,
                },
                chunk_tx,
            )
            .await
            .context("revision agent call");

            let _ = forward_task.await;
            let result = invoke_result?;
            let _ = tx.send(AppEvent::AgentStreamEnd {
                agent: role,
                cost: CostInfo {
                    model: role.model().to_string(),
                    input_tokens: 0,
                    output_tokens: 0,
                    cost_usd: result.cost_usd,
                },
            });

            // Store as revision
            {
                let conn = db.lock().await;
                standup_db::artifacts::create_revision(
                    &conn,
                    artifact_id,
                    &result.output,
                    &assigned_to,
                )?;
            }

            session_manager::store_agent_message(
                db,
                &AgentMessageParams {
                    session_id,
                    role: role.db_key(),
                    content: &result.output,
                    phase: "revision",
                    model: role.model(),
                    input_tokens: 0,
                    output_tokens: 0,
                    cost_usd: result.cost_usd,
                },
            )
            .await?;

            let _ = tx
                .send(AppEvent::ArtifactUpdated { artifact_type, content: result.output.clone() });
        }

        PmAction::ApproveAndAdvance { work_item_id, pm_commentary } => {
            let conn = db.lock().await;
            if let Some(wi_id) = work_item_id {
                // Verify an artifact exists before approving. If the draft was blocked
                // (e.g. by the discussion guard), we must not silently advance.
                if !has_artifact_for_work_item(&conn, session_id, wi_id)? {
                    tracing::warn!(
                        wi_id,
                        "PM tried to approve work item with no artifact, redirecting to draft"
                    );
                    let _ = tx.send(AppEvent::AgentStreamChunk {
                        agent: AgentRole::Pm,
                        text: "Cannot approve — no artifact has been drafted for this work item \
                               yet. Let's draft it first."
                            .to_string(),
                    });
                    let _ = tx.send(AppEvent::AgentStreamEnd {
                        agent: AgentRole::Pm,
                        cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
                    });
                    return Ok(());
                }

                approve_latest_artifact_for_work_item(&conn, session_id, wi_id)?;
                standup_core::work_items::complete_work_item(&conn, wi_id)?;
            } else {
                // Approve the session-level artifact and advance to the next phase
                let current_artifact_type = session_phase.output_artifact();
                let artifact = standup_db::artifacts::get_latest_by_type(
                    &conn,
                    session_id,
                    current_artifact_type,
                )?;
                if artifact.is_none() {
                    tracing::warn!(
                        "PM tried to approve {current_artifact_type} but none exists, ignoring"
                    );
                    let _ = tx.send(AppEvent::AgentStreamChunk {
                        agent: AgentRole::Pm,
                        text: format!(
                            "Cannot approve — no {} has been drafted yet. Let's draft it first.",
                            current_artifact_type.to_uppercase()
                        ),
                    });
                    let _ = tx.send(AppEvent::AgentStreamEnd {
                        agent: AgentRole::Pm,
                        cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
                    });
                    return Ok(());
                }
                standup_db::artifacts::update_status(&conn, artifact.unwrap().id, "approved")?;
                if let Some(next) = session_phase.next() {
                    standup_db::sessions::update_phase(&conn, session_id, next.db_key())?;
                }
            }

            let commentary = pm_commentary.unwrap_or_else(|| "Approved.".into());
            let _ = tx.send(AppEvent::AgentStreamChunk { agent: AgentRole::Pm, text: commentary });
            let _ = tx.send(AppEvent::AgentStreamEnd {
                agent: AgentRole::Pm,
                cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
            });
        }

        PmAction::CreateWorkItems { parent_work_item_id, items } => {
            // Validate max depth: grandchildren (depth 2) are the deepest allowed
            if let Some(pid) = parent_work_item_id {
                let conn = db.lock().await;
                let parent_depth = standup_core::work_items::compute_depth(&conn, pid)?;
                drop(conn);
                if parent_depth >= 2 {
                    tracing::warn!(
                        parent_depth,
                        "PM tried to create work items beyond impl_plan depth, ignoring"
                    );
                    let _ = tx.send(AppEvent::AgentStreamChunk {
                        agent: AgentRole::Pm,
                        text: "Cannot create sub-items beyond implementation plan level."
                            .to_string(),
                    });
                    let _ = tx.send(AppEvent::AgentStreamEnd {
                        agent: AgentRole::Pm,
                        cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
                    });
                    return Ok(());
                }
            }

            let count = items.len();
            let _ = tx.send(AppEvent::AgentStreamChunk {
                agent: AgentRole::Pm,
                text: format!("Creating {count} work items..."),
            });
            let _ = tx.send(AppEvent::AgentStreamEnd {
                agent: AgentRole::Pm,
                cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
            });

            {
                let conn = db.lock().await;
                let ids = standup_core::work_items::create_work_items(
                    &conn,
                    session_id,
                    parent_work_item_id,
                    &items,
                )?;

                // Advance session phase to match the new work items' depth
                if let Some(&first_id) = ids.first() {
                    let depth = standup_core::work_items::compute_depth(&conn, first_id)?;
                    let phase = standup_core::work_items::phase_for_depth(depth);
                    standup_db::sessions::update_phase(&conn, session_id, phase)?;
                }
            }

            let _ = tx.send(AppEvent::WorkItemsCreated { count });
        }

        PmAction::SetStartingPhase { phase, reasoning } => {
            if !can_set_starting_phase {
                tracing::warn!("PM tried to set starting phase but preconditions not met");
                let _ = tx.send(AppEvent::AgentStreamChunk {
                    agent: AgentRole::Pm,
                    text: "Cannot change starting phase after discussion has started.".to_string(),
                });
                let _ = tx.send(AppEvent::AgentStreamEnd {
                    agent: AgentRole::Pm,
                    cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
                });
                return Ok(());
            }

            let target = standup_core::phases::Phase::from_db_key(&phase)
                .ok_or_else(|| anyhow::anyhow!("unknown phase: {phase}"))?;

            if !target.is_valid_starting_phase() {
                tracing::warn!("PM tried to skip to impl_plan, rejecting");
                let _ = tx.send(AppEvent::AgentStreamChunk {
                    agent: AgentRole::Pm,
                    text: "Cannot skip directly to Implementation Plan.".to_string(),
                });
                let _ = tx.send(AppEvent::AgentStreamEnd {
                    agent: AgentRole::Pm,
                    cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
                });
                return Ok(());
            }

            // Discovery is the default — nothing to skip
            if target == standup_core::phases::Phase::Discovery {
                let _ =
                    tx.send(AppEvent::AgentStreamChunk { agent: AgentRole::Pm, text: reasoning });
                let _ = tx.send(AppEvent::AgentStreamEnd {
                    agent: AgentRole::Pm,
                    cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
                });
                return Ok(());
            }

            // Execute the phase skip
            {
                let conn = db.lock().await;
                standup_core::session::set_starting_phase(&conn, session_id, target)?;
            }

            let _ = tx.send(AppEvent::PhaseTransition {
                from: standup_core::phases::Phase::Discovery,
                to: target,
            });
            let _ = tx.send(AppEvent::AgentStreamChunk {
                agent: AgentRole::Pm,
                text: format!("Skipping to {} phase: {reasoning}", target.display_name()),
            });
            let _ = tx.send(AppEvent::AgentStreamEnd {
                agent: AgentRole::Pm,
                cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
            });
        }

        PmAction::AskUser { question } => {
            let _ = tx
                .send(AppEvent::AgentStreamChunk { agent: AgentRole::Pm, text: question.clone() });
            let _ = tx.send(AppEvent::AgentStreamEnd {
                agent: AgentRole::Pm,
                cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
            });
            let _ = tx.send(AppEvent::AutopilotPaused { reason: question });
        }

        PmAction::SessionComplete { summary } => {
            // Validate the session has reached the terminal phase (impl_plan)
            // before allowing completion. If the PM tries to end early, redirect.
            if session_phase != standup_core::phases::Phase::ImplPlan {
                tracing::warn!(
                    current_phase = session_phase.db_key(),
                    "PM tried to complete session before reaching impl_plan phase"
                );
                let _ = tx.send(AppEvent::AgentStreamChunk {
                    agent: AgentRole::Pm,
                    text: format!(
                        "Cannot complete session — still in {} phase. \
                         All phases through Implementation Plan must be completed first.",
                        session_phase.display_name()
                    ),
                });
                let _ = tx.send(AppEvent::AgentStreamEnd {
                    agent: AgentRole::Pm,
                    cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
                });
                return Ok(());
            }

            let _ = tx.send(AppEvent::AgentStreamChunk { agent: AgentRole::Pm, text: summary });
            let _ = tx.send(AppEvent::AgentStreamEnd {
                agent: AgentRole::Pm,
                cost: CostInfo::estimate(AgentRole::Pm.model(), 0, 0),
            });

            // Mark session complete
            {
                let conn = db.lock().await;
                standup_db::sessions::update_status(&conn, session_id, "completed")?;
            }

            let _ = tx.send(AppEvent::SessionCompleted);
        }
    }

    Ok(())
}

/// Build a text summary of artifact status for the steering prompt.
fn build_artifact_summary(conn: &rusqlite::Connection, session_id: &str) -> anyhow::Result<String> {
    let artifacts = standup_db::artifacts::list_by_session(conn, session_id)?;
    if artifacts.is_empty() {
        return Ok(String::new());
    }

    let mut summary = String::new();
    let latest = standup_db::artifacts::latest_by_type(&artifacts);

    for artifact in latest.values() {
        use std::fmt::Write;
        let _ = writeln!(
            summary,
            "- {} v{} ({}): \"{}\"",
            artifact.artifact_type, artifact.version, artifact.status, artifact.title,
        );
    }
    Ok(summary)
}

/// Load work item context for drafting prompts.
fn load_work_item_context(
    conn: &rusqlite::Connection,
    session_id: &str,
    work_item_id: Option<i64>,
    artifact_type: &str,
) -> anyhow::Result<(String, String, String)> {
    let (title, description) = if let Some(wi_id) = work_item_id {
        let wi = standup_db::work_items::get(conn, wi_id)?
            .ok_or_else(|| anyhow::anyhow!("work item not found: {wi_id}"))?;
        (wi.title, wi.description)
    } else {
        let session = standup_db::sessions::get(conn, session_id)?
            .ok_or_else(|| anyhow::anyhow!("session not found"))?;
        (session.goal.clone(), session.goal)
    };

    // Get parent artifact content based on artifact type
    let parent_type = match artifact_type {
        "rfc" => Some("prd"),
        "user_story" => Some("rfc"),
        "impl_plan" => Some("user_story"),
        _ => None,
    };
    let parent_content = if let Some(pt) = parent_type {
        standup_db::artifacts::get_latest_by_type(conn, session_id, pt)?
            .map(|a| a.content)
            .unwrap_or_default()
    } else {
        String::new()
    };

    Ok((title, description, parent_content))
}

/// Check whether any artifact exists for a given work item.
fn has_artifact_for_work_item(
    conn: &rusqlite::Connection,
    session_id: &str,
    work_item_id: i64,
) -> anyhow::Result<bool> {
    let artifacts = standup_db::artifacts::list_by_session(conn, session_id)?;
    Ok(artifacts.iter().any(|a| a.work_item_id == Some(work_item_id)))
}

/// Approve the latest artifact associated with a work item.
///
/// Callers must verify an artifact exists (via [`has_artifact_for_work_item`])
/// before calling this function.
fn approve_latest_artifact_for_work_item(
    conn: &rusqlite::Connection,
    session_id: &str,
    work_item_id: i64,
) -> anyhow::Result<()> {
    let artifacts = standup_db::artifacts::list_by_session(conn, session_id)?;
    let latest = artifacts
        .iter()
        .filter(|a| a.work_item_id == Some(work_item_id))
        .max_by_key(|a| a.version)
        .ok_or_else(|| anyhow::anyhow!("no artifact found for work item {work_item_id}"))?;

    standup_db::artifacts::update_status(conn, latest.id, "approved")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_db() -> rusqlite::Connection {
        standup_db::open_in_memory().unwrap()
    }

    fn create_test_session(conn: &rusqlite::Connection) -> String {
        let id = "test-session-1".to_string();
        standup_db::sessions::create(conn, &id, "Test goal").unwrap();
        id
    }

    #[test]
    fn build_artifact_summary_empty() {
        let conn = setup_db();
        let sid = create_test_session(&conn);
        let summary = build_artifact_summary(&conn, &sid).unwrap();
        assert!(summary.is_empty());
    }

    #[test]
    fn build_artifact_summary_with_artifacts() {
        let conn = setup_db();
        let sid = create_test_session(&conn);

        standup_db::artifacts::create(
            &conn,
            &standup_db::artifacts::NewArtifact {
                session_id: &sid,
                artifact_type: "prd",
                title: "My PRD",
                content: "PRD content",
                phase: "discovery",
                created_by: "pm",
                work_item_id: None,
            },
        )
        .unwrap();

        let summary = build_artifact_summary(&conn, &sid).unwrap();
        assert!(summary.contains("prd"));
        assert!(summary.contains("My PRD"));
        assert!(summary.contains("v1"));
    }

    #[test]
    fn load_work_item_context_no_work_item() {
        let conn = setup_db();
        let sid = create_test_session(&conn);

        let (title, desc, parent) = load_work_item_context(&conn, &sid, None, "prd").unwrap();
        assert_eq!(title, "Test goal");
        assert_eq!(desc, "Test goal");
        assert!(parent.is_empty());
    }

    #[test]
    fn load_work_item_context_with_work_item() {
        let conn = setup_db();
        let sid = create_test_session(&conn);

        let ids = standup_core::work_items::create_work_items(
            &conn,
            &sid,
            None,
            &[standup_core::orchestrator::actions::WorkItemSpec {
                title: "WI Title".to_string(),
                description: "WI Description".to_string(),
            }],
        )
        .unwrap();

        let (title, desc, _) = load_work_item_context(&conn, &sid, Some(ids[0]), "prd").unwrap();
        assert_eq!(title, "WI Title");
        assert_eq!(desc, "WI Description");
    }

    #[test]
    fn load_work_item_context_rfc_has_prd_parent() {
        let conn = setup_db();
        let sid = create_test_session(&conn);

        standup_db::artifacts::create(
            &conn,
            &standup_db::artifacts::NewArtifact {
                session_id: &sid,
                artifact_type: "prd",
                title: "PRD",
                content: "PRD body",
                phase: "discovery",
                created_by: "pm",
                work_item_id: None,
            },
        )
        .unwrap();

        let (_, _, parent) = load_work_item_context(&conn, &sid, None, "rfc").unwrap();
        assert_eq!(parent, "PRD body");
    }

    #[test]
    fn has_artifact_for_work_item_false() {
        let conn = setup_db();
        let sid = create_test_session(&conn);
        assert!(!has_artifact_for_work_item(&conn, &sid, 999).unwrap());
    }

    #[test]
    fn has_artifact_for_work_item_true() {
        let conn = setup_db();
        let sid = create_test_session(&conn);

        let ids = standup_core::work_items::create_work_items(
            &conn,
            &sid,
            None,
            &[standup_core::orchestrator::actions::WorkItemSpec {
                title: "WI".to_string(),
                description: "desc".to_string(),
            }],
        )
        .unwrap();

        standup_db::artifacts::create(
            &conn,
            &standup_db::artifacts::NewArtifact {
                session_id: &sid,
                artifact_type: "prd",
                title: "PRD",
                content: "body",
                phase: "discovery",
                created_by: "pm",
                work_item_id: Some(ids[0]),
            },
        )
        .unwrap();

        assert!(has_artifact_for_work_item(&conn, &sid, ids[0]).unwrap());
    }

    #[test]
    fn approve_latest_artifact_for_work_item_succeeds() {
        let conn = setup_db();
        let sid = create_test_session(&conn);

        let ids = standup_core::work_items::create_work_items(
            &conn,
            &sid,
            None,
            &[standup_core::orchestrator::actions::WorkItemSpec {
                title: "WI".to_string(),
                description: "desc".to_string(),
            }],
        )
        .unwrap();

        standup_db::artifacts::create(
            &conn,
            &standup_db::artifacts::NewArtifact {
                session_id: &sid,
                artifact_type: "prd",
                title: "PRD",
                content: "body",
                phase: "discovery",
                created_by: "pm",
                work_item_id: Some(ids[0]),
            },
        )
        .unwrap();

        approve_latest_artifact_for_work_item(&conn, &sid, ids[0]).unwrap();

        let artifact =
            standup_db::artifacts::get_latest_by_type(&conn, &sid, "prd").unwrap().unwrap();
        assert_eq!(artifact.status, "approved");
    }

    #[test]
    fn approve_latest_for_work_item_no_artifact_errors() {
        let conn = setup_db();
        let sid = create_test_session(&conn);
        let result = approve_latest_artifact_for_work_item(&conn, &sid, 999);
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn run_heartbeat_sends_max_beats_pause() {
        let conn = setup_db();
        let db = std::sync::Arc::new(tokio::sync::Mutex::new(conn));
        let (tx, mut rx) = mpsc::unbounded_channel();
        let sid = {
            let conn = db.lock().await;
            create_test_session(&conn)
        };

        run_heartbeat(db, tx, sid, MAX_BEATS, None, None).await;

        // Should receive AutopilotPaused then HeartbeatComplete
        let mut found_paused = false;
        while let Ok(event) = rx.try_recv() {
            if matches!(event, AppEvent::AutopilotPaused { .. }) {
                found_paused = true;
            }
        }
        assert!(found_paused, "Should pause at max beats");
    }
}
