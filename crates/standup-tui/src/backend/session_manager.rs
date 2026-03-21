use anyhow::Context;

use super::DbConn;
use crate::app::{App, SessionEntry};

/// Start a new planning session. Updates app state and creates DB record.
#[allow(dead_code)]
pub async fn start_session(db: &DbConn, app: &mut App, goal: &str) -> anyhow::Result<()> {
    let session_id = {
        let conn = db.lock().await;
        standup_core::session::create_session(&conn, goal).context("creating session")?
    };

    app.session_id = Some(session_id);
    app.phase = standup_core::phases::Phase::Discovery;
    app.push_message("System", &format!("Session started. Goal: {goal}\nPhase: Discovery"), false);
    app.status_message = Some("Session active — Discovery phase".into());

    Ok(())
}

/// Advance to the next phase. Validates prerequisites.
#[allow(dead_code)]
pub async fn advance_phase(db: &DbConn, app: &mut App) -> anyhow::Result<()> {
    let session_id = app.session_id.as_ref().ok_or_else(|| anyhow::anyhow!("no active session"))?;

    let next = {
        let conn = db.lock().await;
        standup_core::session::advance_phase(&conn, session_id)?
    };

    app.phase = next;
    app.push_message("System", &format!("Advanced to phase: {next}"), false);
    app.status_message = Some(format!("Phase: {next}"));

    Ok(())
}

/// Export artifacts for the current session.
#[allow(dead_code)]
pub async fn export_artifacts(
    db: &DbConn,
    app: &mut App,
    output_dir: &std::path::Path,
) -> anyhow::Result<()> {
    let session_id = app.session_id.as_ref().ok_or_else(|| anyhow::anyhow!("no active session"))?;

    let (exported, session_dir) = {
        let conn = db.lock().await;
        let session_dir = output_dir.join(session_id);
        let exported = standup_core::artifacts::export::export_session_artifacts(
            &conn,
            session_id,
            &session_dir,
        )?;
        (exported, session_dir)
    };

    if exported.is_empty() {
        app.status_message = Some("No artifacts to export".into());
    } else {
        app.push_message(
            "System",
            &format!(
                "Exported {} artifact(s) to {}: {}",
                exported.len(),
                session_dir.display(),
                exported.join(", ")
            ),
            false,
        );
        app.status_message = Some(format!("Exported {} artifact(s)", exported.len()));
    }

    Ok(())
}

/// List all sessions as picker entries.
pub async fn list_sessions(db: &DbConn) -> anyhow::Result<Vec<SessionEntry>> {
    let conn = db.lock().await;
    let sessions = standup_db::sessions::list_all(&conn).context("listing sessions")?;
    Ok(sessions
        .into_iter()
        .map(|s| SessionEntry { id: s.id, goal: s.goal, phase: s.phase, updated_at: s.updated_at })
        .collect())
}

/// Resume a previous session. Loads session state, message history, and artifacts into app.
pub async fn resume_session(db: &DbConn, app: &mut App, session_id: &str) -> anyhow::Result<()> {
    let (session, messages, cost, artifacts) = {
        let conn = db.lock().await;
        let session = standup_db::sessions::get(&conn, session_id)
            .context("getting session")?
            .ok_or_else(|| anyhow::anyhow!("session not found: {session_id}"))?;
        let messages =
            standup_db::messages::get_by_session(&conn, session_id).context("loading messages")?;
        let cost =
            standup_db::cost_log::total_by_session(&conn, session_id).context("loading cost")?;

        // Load latest artifact for each type
        let mut artifact_contents: [String; 4] = Default::default();
        for tab in crate::app::ArtifactTab::ALL {
            if let Some(artifact) =
                standup_db::artifacts::get_latest_by_type(&conn, session_id, tab.artifact_type())
                    .context("loading artifact")?
            {
                artifact_contents[tab.index()] = artifact.content;
            }
        }

        (session, messages, cost, artifact_contents)
    };

    let phase: standup_core::phases::Phase =
        session.phase.parse().unwrap_or(standup_core::phases::Phase::Discovery);

    // Infer starting phase from artifact existence: if early artifacts are missing
    // and the session is past those phases, they were skipped.
    let starting_phase = if phase > standup_core::phases::Phase::Discovery
        && artifacts[crate::app::ArtifactTab::Prd.index()].is_empty()
    {
        if phase > standup_core::phases::Phase::Rfc
            && artifacts[crate::app::ArtifactTab::Rfc.index()].is_empty()
        {
            standup_core::phases::Phase::UserStories
        } else {
            standup_core::phases::Phase::Rfc
        }
    } else {
        standup_core::phases::Phase::Discovery
    };

    app.session_id = Some(session.id);
    app.phase = phase;
    app.starting_phase = starting_phase;
    app.session_cost = cost;
    app.artifact_contents = artifacts;
    app.artifact_tab = crate::app::ArtifactTab::for_phase(phase);
    app.artifact_scroll = 0;
    app.messages.clear();

    for msg in &messages {
        let is_user = msg.role == "user";
        let role = if is_user { "You" } else { agent_display_name(&msg.role) };
        // Extract HH:MM from the stored timestamp (ISO 8601 format)
        let timestamp = if msg.created_at.len() >= 16 {
            msg.created_at[11..16].to_string()
        } else {
            msg.created_at.clone()
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let output_tokens = msg.output_tokens as u32;
        app.messages.push(crate::app::ChatMessage {
            role: role.to_string(),
            content: msg.content.clone(),
            is_user,
            timestamp,
            output_tokens,
        });
    }

    app.chat_scroll = 0;
    app.status_message = Some(format!("Resumed session — Phase: {phase}"));
    Ok(())
}

fn agent_display_name(role: &str) -> &str {
    match role {
        "pm" => "PM",
        "ux" => "UX",
        "architect" => "Architect",
        "senior_dev" => "Sr. Dev",
        "jr_dev" | "junior_dev_1" => "Jr. Dev",
        "qe" | "junior_dev_2" => "QE",
        "user" => "You",
        other => other,
    }
}

/// Store a user message in the database.
#[allow(dead_code)]
pub async fn store_user_message(
    db: &DbConn,
    session_id: &str,
    phase: &str,
    content: &str,
) -> anyhow::Result<i64> {
    let conn = db.lock().await;
    standup_db::messages::insert(
        &conn,
        &standup_db::messages::NewMessage {
            session_id,
            role: "user",
            content,
            phase,
            cost_usd: 0.0,
            model: None,
            input_tokens: 0,
            output_tokens: 0,
        },
    )
    .context("storing user message")
}

/// Parameters for storing an agent response message.
#[allow(dead_code)]
pub struct AgentMessageParams<'a> {
    pub session_id: &'a str,
    pub role: &'a str,
    pub content: &'a str,
    pub phase: &'a str,
    pub model: &'a str,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost_usd: f64,
}

/// Store an agent response message in the database.
#[allow(dead_code)]
pub async fn store_agent_message(
    db: &DbConn,
    params: &AgentMessageParams<'_>,
) -> anyhow::Result<i64> {
    let conn = db.lock().await;
    let msg_id = standup_db::messages::insert(
        &conn,
        &standup_db::messages::NewMessage {
            session_id: params.session_id,
            role: params.role,
            content: params.content,
            phase: params.phase,
            cost_usd: params.cost_usd,
            model: Some(params.model),
            input_tokens: params.input_tokens,
            output_tokens: params.output_tokens,
        },
    )
    .context("storing agent message")?;

    standup_db::agent_state::upsert(&conn, params.session_id, params.role, params.cost_usd)
        .context("updating agent state")?;

    standup_db::cost_log::insert(
        &conn,
        &standup_db::cost_log::NewCostEntry {
            session_id: params.session_id,
            agent_role: params.role,
            model: params.model,
            input_tokens: params.input_tokens,
            output_tokens: params.output_tokens,
            cost_usd: params.cost_usd,
        },
    )
    .context("logging cost")?;

    Ok(msg_id)
}

/// Load the latest artifact content for a given tab type.
#[allow(dead_code)]
pub async fn load_artifact_content(
    db: &DbConn,
    session_id: &str,
    artifact_type: &str,
) -> anyhow::Result<Option<String>> {
    let conn = db.lock().await;
    let artifact = standup_db::artifacts::get_latest_by_type(&conn, session_id, artifact_type)?;
    Ok(artifact.map(|a| a.content))
}

/// Get the total cost for the current session.
#[allow(dead_code)]
pub async fn session_cost(db: &DbConn, session_id: &str) -> anyhow::Result<f64> {
    let conn = db.lock().await;
    standup_db::cost_log::total_by_session(&conn, session_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::open_db_in_memory;

    #[tokio::test]
    async fn start_and_advance_session() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();

        start_session(&db, &mut app, "Build a feature").await.unwrap();
        assert!(app.session_id.is_some());
        assert_eq!(app.phase, standup_core::phases::Phase::Discovery);
        assert!(!app.messages.is_empty());

        // Can't advance without approved artifact
        let err = advance_phase(&db, &mut app).await;
        assert!(err.is_err());
    }

    #[tokio::test]
    async fn advance_phase_with_approved_artifact() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();

        start_session(&db, &mut app, "test").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        // Create and approve a PRD
        {
            let conn = db.lock().await;
            let id = standup_db::artifacts::create(
                &conn,
                &standup_db::artifacts::NewArtifact {
                    session_id: &session_id,
                    artifact_type: "prd",
                    title: "Test PRD",
                    content: "# PRD",
                    phase: "discovery",
                    created_by: "pm",
                    work_item_id: None,
                },
            )
            .unwrap();
            standup_db::artifacts::update_status(&conn, id, "approved").unwrap();
        }

        advance_phase(&db, &mut app).await.unwrap();
        assert_eq!(app.phase, standup_core::phases::Phase::Rfc);
    }

    #[tokio::test]
    async fn store_and_load_messages() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();
        start_session(&db, &mut app, "test").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        store_user_message(&db, &session_id, "discovery", "Hello team").await.unwrap();
        store_agent_message(
            &db,
            &AgentMessageParams {
                session_id: &session_id,
                role: "pm",
                content: "Hello! Let's get started.",
                phase: "discovery",
                model: "claude-sonnet-4-20250514",
                input_tokens: 100,
                output_tokens: 50,
                cost_usd: 0.01,
            },
        )
        .await
        .unwrap();

        let cost = session_cost(&db, &session_id).await.unwrap();
        assert!((cost - 0.01).abs() < f64::EPSILON);
    }

    #[tokio::test]
    async fn export_with_no_artifacts() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();
        start_session(&db, &mut app, "test").await.unwrap();

        let dir = tempfile::tempdir().unwrap();
        export_artifacts(&db, &mut app, dir.path()).await.unwrap();
        assert!(app.status_message.as_ref().unwrap().contains("No artifacts"));
    }

    #[tokio::test]
    async fn export_with_artifacts() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();
        start_session(&db, &mut app, "test").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        {
            let conn = db.lock().await;
            standup_db::artifacts::create(
                &conn,
                &standup_db::artifacts::NewArtifact {
                    session_id: &session_id,
                    artifact_type: "prd",
                    title: "PRD",
                    content: "# PRD Content",
                    phase: "discovery",
                    created_by: "pm",
                    work_item_id: None,
                },
            )
            .unwrap();
        }

        let dir = tempfile::tempdir().unwrap();
        export_artifacts(&db, &mut app, dir.path()).await.unwrap();
        assert!(app.status_message.as_ref().unwrap().contains("Exported 1"));
    }

    #[tokio::test]
    async fn load_artifact_content_found() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();
        start_session(&db, &mut app, "test").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        {
            let conn = db.lock().await;
            standup_db::artifacts::create(
                &conn,
                &standup_db::artifacts::NewArtifact {
                    session_id: &session_id,
                    artifact_type: "prd",
                    title: "PRD",
                    content: "# My PRD",
                    phase: "discovery",
                    created_by: "pm",
                    work_item_id: None,
                },
            )
            .unwrap();
        }

        let content = load_artifact_content(&db, &session_id, "prd").await.unwrap();
        assert_eq!(content, Some("# My PRD".into()));
    }

    #[tokio::test]
    async fn load_artifact_content_not_found() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();
        start_session(&db, &mut app, "test").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        let content = load_artifact_content(&db, &session_id, "rfc").await.unwrap();
        assert!(content.is_none());
    }

    #[tokio::test]
    async fn resume_restores_artifacts_and_phase() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();
        start_session(&db, &mut app, "test artifacts").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        // Create a PRD and an RFC, approve the PRD so we can advance
        {
            let conn = db.lock().await;
            let prd_id = standup_db::artifacts::create(
                &conn,
                &standup_db::artifacts::NewArtifact {
                    session_id: &session_id,
                    artifact_type: "prd",
                    title: "PRD",
                    content: "# Product Requirements",
                    phase: "discovery",
                    created_by: "pm",
                    work_item_id: None,
                },
            )
            .unwrap();
            standup_db::artifacts::update_status(&conn, prd_id, "approved").unwrap();
            standup_db::artifacts::create(
                &conn,
                &standup_db::artifacts::NewArtifact {
                    session_id: &session_id,
                    artifact_type: "rfc",
                    title: "RFC",
                    content: "# Technical RFC",
                    phase: "rfc",
                    created_by: "architect",
                    work_item_id: None,
                },
            )
            .unwrap();
        }

        // Advance to RFC phase
        advance_phase(&db, &mut app).await.unwrap();
        assert_eq!(app.phase, standup_core::phases::Phase::Rfc);

        // Resume into a fresh app
        let mut fresh_app = App::default();
        resume_session(&db, &mut fresh_app, &session_id).await.unwrap();

        assert_eq!(fresh_app.phase, standup_core::phases::Phase::Rfc);
        assert_eq!(fresh_app.artifact_tab, crate::app::ArtifactTab::Rfc);
        assert_eq!(fresh_app.artifact_contents[0], "# Product Requirements");
        assert_eq!(fresh_app.artifact_contents[1], "# Technical RFC");
        assert!(fresh_app.artifact_contents[2].is_empty());
        assert!(fresh_app.artifact_contents[3].is_empty());
    }

    #[tokio::test]
    async fn resume_with_no_artifacts_leaves_contents_empty() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();
        start_session(&db, &mut app, "empty session").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        let mut fresh_app = App::default();
        resume_session(&db, &mut fresh_app, &session_id).await.unwrap();

        assert_eq!(fresh_app.phase, standup_core::phases::Phase::Discovery);
        assert_eq!(fresh_app.artifact_tab, crate::app::ArtifactTab::Prd);
        assert!(fresh_app.artifact_contents.iter().all(String::is_empty));
    }

    #[test]
    fn artifact_tab_for_phase_mapping() {
        use standup_core::phases::Phase;

        use crate::app::ArtifactTab;

        assert_eq!(ArtifactTab::for_phase(Phase::Discovery), ArtifactTab::Prd);
        assert_eq!(ArtifactTab::for_phase(Phase::Rfc), ArtifactTab::Rfc);
        assert_eq!(ArtifactTab::for_phase(Phase::UserStories), ArtifactTab::Stories);
        assert_eq!(ArtifactTab::for_phase(Phase::ImplPlan), ArtifactTab::Plan);
    }

    #[tokio::test]
    async fn resume_skipped_to_rfc_infers_starting_phase() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();
        start_session(&db, &mut app, "skip to rfc").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        // Simulate a phase skip: set phase to RFC with no PRD artifact
        {
            let conn = db.lock().await;
            standup_db::sessions::update_phase(&conn, &session_id, "rfc").unwrap();
            // Create an RFC artifact but NO PRD
            standup_db::artifacts::create(
                &conn,
                &standup_db::artifacts::NewArtifact {
                    session_id: &session_id,
                    artifact_type: "rfc",
                    title: "RFC",
                    content: "# RFC content",
                    phase: "rfc",
                    created_by: "architect",
                    work_item_id: None,
                },
            )
            .unwrap();
        }

        let mut fresh_app = App::default();
        resume_session(&db, &mut fresh_app, &session_id).await.unwrap();

        assert_eq!(fresh_app.phase, standup_core::phases::Phase::Rfc);
        assert_eq!(fresh_app.starting_phase, standup_core::phases::Phase::Rfc);
        assert_eq!(fresh_app.artifact_tab, crate::app::ArtifactTab::Rfc);
        assert!(fresh_app.artifact_contents[0].is_empty()); // No PRD
        assert_eq!(fresh_app.artifact_contents[1], "# RFC content");
    }

    #[tokio::test]
    async fn resume_skipped_to_user_stories_infers_starting_phase() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();
        start_session(&db, &mut app, "skip to stories").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        // Simulate a phase skip: set phase to UserStories with no PRD or RFC
        {
            let conn = db.lock().await;
            standup_db::sessions::update_phase(&conn, &session_id, "user_stories").unwrap();
            standup_db::artifacts::create(
                &conn,
                &standup_db::artifacts::NewArtifact {
                    session_id: &session_id,
                    artifact_type: "user_story",
                    title: "Story",
                    content: "# Story content",
                    phase: "user_stories",
                    created_by: "pm",
                    work_item_id: None,
                },
            )
            .unwrap();
        }

        let mut fresh_app = App::default();
        resume_session(&db, &mut fresh_app, &session_id).await.unwrap();

        assert_eq!(fresh_app.phase, standup_core::phases::Phase::UserStories);
        assert_eq!(fresh_app.starting_phase, standup_core::phases::Phase::UserStories);
        assert!(fresh_app.artifact_contents[0].is_empty()); // No PRD
        assert!(fresh_app.artifact_contents[1].is_empty()); // No RFC
        assert_eq!(fresh_app.artifact_contents[2], "# Story content");
    }

    #[tokio::test]
    async fn resume_normal_session_has_discovery_starting_phase() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();
        start_session(&db, &mut app, "normal flow").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        // Create a PRD (normal Discovery flow)
        {
            let conn = db.lock().await;
            standup_db::artifacts::create(
                &conn,
                &standup_db::artifacts::NewArtifact {
                    session_id: &session_id,
                    artifact_type: "prd",
                    title: "PRD",
                    content: "# PRD content",
                    phase: "discovery",
                    created_by: "pm",
                    work_item_id: None,
                },
            )
            .unwrap();
        }

        let mut fresh_app = App::default();
        resume_session(&db, &mut fresh_app, &session_id).await.unwrap();

        assert_eq!(fresh_app.phase, standup_core::phases::Phase::Discovery);
        assert_eq!(fresh_app.starting_phase, standup_core::phases::Phase::Discovery);
    }

    #[tokio::test]
    async fn resume_at_impl_plan_skipped_from_rfc_infers_rfc() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();
        start_session(&db, &mut app, "advanced session").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        // Session at impl_plan, has RFC but no PRD → started at RFC
        {
            let conn = db.lock().await;
            standup_db::sessions::update_phase(&conn, &session_id, "impl_plan").unwrap();
            standup_db::artifacts::create(
                &conn,
                &standup_db::artifacts::NewArtifact {
                    session_id: &session_id,
                    artifact_type: "rfc",
                    title: "RFC",
                    content: "# RFC",
                    phase: "rfc",
                    created_by: "architect",
                    work_item_id: None,
                },
            )
            .unwrap();
        }

        let mut fresh_app = App::default();
        resume_session(&db, &mut fresh_app, &session_id).await.unwrap();

        assert_eq!(fresh_app.phase, standup_core::phases::Phase::ImplPlan);
        // Has RFC but no PRD → started at Rfc
        assert_eq!(fresh_app.starting_phase, standup_core::phases::Phase::Rfc);
    }

    #[tokio::test]
    async fn no_session_errors() {
        let db = open_db_in_memory().unwrap();
        let mut app = App::default();

        assert!(advance_phase(&db, &mut app).await.is_err());
        assert!(export_artifacts(&db, &mut app, std::path::Path::new("/tmp")).await.is_err());
    }
}
