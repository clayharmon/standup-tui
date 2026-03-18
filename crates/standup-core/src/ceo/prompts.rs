use anyhow::Context;
use askama::Template;
use rusqlite::Connection;

use super::ideas::IdeaSummary;
use crate::agents::prompts::PromptMemory;

/// Lightweight artifact summary for CEO context (no full content).
#[derive(Debug, Clone)]
pub struct ArtifactSummary {
    pub session_goal: String,
    pub artifact_type: String,
    pub title: String,
}

#[derive(Template)]
#[template(path = "ceo/system_prompt.txt")]
struct CeoPromptTemplate<'a> {
    next_number: u32,
    next_number_padded: String,
    ideas_dir: &'a str,
    existing_ideas: &'a [IdeaSummary],
    memories: &'a [PromptMemory],
    artifact_summaries: &'a [ArtifactSummary],
}

/// Build the CEO system prompt with all context injected.
pub fn build_ceo_prompt(
    next_number: u32,
    ideas_dir: &str,
    existing_ideas: &[IdeaSummary],
    memories: &[PromptMemory],
    artifact_summaries: &[ArtifactSummary],
) -> anyhow::Result<String> {
    let template = CeoPromptTemplate {
        next_number,
        next_number_padded: format!("{next_number:03}"),
        ideas_dir,
        existing_ideas,
        memories,
        artifact_summaries,
    };

    template.render().context("rendering CEO system prompt")
}

/// Load artifact summaries from the most recent sessions.
///
/// Returns the latest version of each artifact type per session,
/// limited to the last 10 sessions that have artifacts.
pub fn load_artifact_summaries(conn: &Connection) -> anyhow::Result<Vec<ArtifactSummary>> {
    let sessions = standup_db::sessions::list_all(conn).context("listing sessions")?;

    let mut summaries = Vec::new();

    for session in sessions.iter().take(10) {
        let artifacts = standup_db::artifacts::list_by_session(conn, &session.id)
            .context("listing session artifacts")?;

        let latest = standup_db::artifacts::latest_by_type(&artifacts);

        for artifact in latest.values() {
            summaries.push(ArtifactSummary {
                session_goal: session.goal.clone(),
                artifact_type: artifact.artifact_type.clone(),
                title: artifact.title.clone(),
            });
        }
    }

    Ok(summaries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_prompt_renders() {
        let ideas = vec![IdeaSummary {
            number: 1,
            title: "Existing Idea".into(),
            status: "proposed".into(),
        }];
        let memories = vec![PromptMemory {
            memory_type: "insight".into(),
            content: "Users want faster loading".into(),
        }];
        let artifacts = vec![ArtifactSummary {
            session_goal: "Build auth".into(),
            artifact_type: "prd".into(),
            title: "Auth PRD".into(),
        }];

        let prompt = build_ceo_prompt(2, "/tmp/ideas", &ideas, &memories, &artifacts).unwrap();

        assert!(prompt.contains("CEO"));
        assert!(prompt.contains("002"));
        assert!(prompt.contains("/tmp/ideas"));
        assert!(prompt.contains("Existing Idea"));
        assert!(prompt.contains("Users want faster loading"));
        assert!(prompt.contains("Auth PRD"));
    }

    #[test]
    fn build_prompt_empty_context() {
        let prompt = build_ceo_prompt(1, "/tmp/ideas", &[], &[], &[]).unwrap();

        assert!(prompt.contains("001"));
        assert!(!prompt.contains("Existing Ideas"));
        assert!(!prompt.contains("ceo_memories"));
        assert!(!prompt.contains("past_work"));
    }

    #[test]
    fn build_prompt_contains_format_instructions() {
        let prompt = build_ceo_prompt(5, "/tmp/ideas", &[], &[], &[]).unwrap();

        assert!(prompt.contains("+++"));
        assert!(prompt.contains("priority"));
        assert!(prompt.contains("status"));
        assert!(prompt.contains("005"));
    }

    #[test]
    fn load_artifact_summaries_empty_db() {
        let conn = standup_db::open_in_memory().unwrap();
        let summaries = load_artifact_summaries(&conn).unwrap();
        assert!(summaries.is_empty());
    }

    #[test]
    fn load_artifact_summaries_with_data() {
        let conn = standup_db::open_in_memory().unwrap();
        standup_db::sessions::create(&conn, "s1", "Build feature X").unwrap();
        standup_db::artifacts::create(
            &conn,
            &standup_db::artifacts::NewArtifact {
                session_id: "s1",
                artifact_type: "prd",
                title: "Feature X PRD",
                content: "content",
                phase: "discovery",
                created_by: "pm",
                work_item_id: None,
            },
        )
        .unwrap();

        let summaries = load_artifact_summaries(&conn).unwrap();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].session_goal, "Build feature X");
        assert_eq!(summaries[0].title, "Feature X PRD");
    }
}
