pub mod export;

use anyhow::Context;
use rusqlite::Connection;

use crate::agents::prompts::PromptArtifact;

/// Create a new artifact for a session.
pub fn create_artifact(
    conn: &Connection,
    session_id: &str,
    artifact_type: &str,
    title: &str,
    content: &str,
    phase: &str,
    created_by: &str,
) -> anyhow::Result<i64> {
    team_db::artifacts::create(
        conn,
        &team_db::artifacts::NewArtifact {
            session_id,
            artifact_type,
            title,
            content,
            phase,
            created_by,
            work_item_id: None,
        },
    )
    .context("creating artifact")
}

/// Create a new revision of an existing artifact.
pub fn revise_artifact(
    conn: &Connection,
    parent_id: i64,
    content: &str,
    created_by: &str,
) -> anyhow::Result<i64> {
    team_db::artifacts::create_revision(conn, parent_id, content, created_by)
        .context("creating artifact revision")
}

/// Approve an artifact, marking it ready for phase transition.
pub fn approve_artifact(conn: &Connection, artifact_id: i64) -> anyhow::Result<()> {
    team_db::artifacts::update_status(conn, artifact_id, "approved").context("approving artifact")
}

/// Get the latest version of each artifact type for a session, for prompt injection.
pub fn artifacts_for_prompt(
    conn: &Connection,
    session_id: &str,
) -> anyhow::Result<Vec<PromptArtifact>> {
    let all = team_db::artifacts::list_by_session(conn, session_id)?;

    // Deduplicate: keep only the latest version of each type
    let mut latest: std::collections::HashMap<String, &team_db::artifacts::Artifact> =
        std::collections::HashMap::new();

    for artifact in &all {
        latest
            .entry(artifact.artifact_type.clone())
            .and_modify(|existing| {
                if artifact.version > existing.version {
                    *existing = artifact;
                }
            })
            .or_insert(artifact);
    }

    Ok(latest
        .values()
        .map(|a| PromptArtifact {
            title: a.title.clone(),
            artifact_type: a.artifact_type.clone(),
            version: a.version,
            content: a.content.clone(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Connection {
        let conn = team_db::open_in_memory().unwrap();
        team_db::sessions::create(&conn, "s1", "test").unwrap();
        conn
    }

    #[test]
    fn create_and_approve() {
        let conn = setup();
        let id =
            create_artifact(&conn, "s1", "prd", "Test PRD", "content", "discovery", "pm").unwrap();
        approve_artifact(&conn, id).unwrap();

        let artifact = team_db::artifacts::get(&conn, id).unwrap().unwrap();
        assert_eq!(artifact.status, "approved");
    }

    #[test]
    fn revise_creates_new_version() {
        let conn = setup();
        let v1 = create_artifact(&conn, "s1", "prd", "PRD", "v1", "discovery", "pm").unwrap();
        let v2 = revise_artifact(&conn, v1, "v2 content", "architect").unwrap();

        let artifact = team_db::artifacts::get(&conn, v2).unwrap().unwrap();
        assert_eq!(artifact.version, 2);
        assert_eq!(artifact.content, "v2 content");
    }

    #[test]
    fn artifacts_for_prompt_deduplicates() {
        let conn = setup();
        let v1 = create_artifact(&conn, "s1", "prd", "PRD", "v1", "discovery", "pm").unwrap();
        revise_artifact(&conn, v1, "v2", "pm").unwrap();
        create_artifact(&conn, "s1", "rfc", "RFC", "rfc content", "rfc", "architect").unwrap();

        let prompt_artifacts = artifacts_for_prompt(&conn, "s1").unwrap();
        assert_eq!(prompt_artifacts.len(), 2);

        let prd = prompt_artifacts.iter().find(|a| a.artifact_type == "prd").unwrap();
        assert_eq!(prd.version, 2);
        assert_eq!(prd.content, "v2");
    }

    #[test]
    fn artifacts_for_prompt_empty_session() {
        let conn = setup();
        let result = artifacts_for_prompt(&conn, "s1").unwrap();
        assert!(result.is_empty());
    }
}
