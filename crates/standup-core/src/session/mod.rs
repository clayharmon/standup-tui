use anyhow::Context;
use rusqlite::Connection;

use crate::phases::Phase;

/// Create a new planning session.
pub fn create_session(conn: &Connection, goal: &str) -> anyhow::Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    standup_db::sessions::create(conn, &id, goal).context("creating session")?;
    Ok(id)
}

/// Transition a session to the next phase, validating prerequisites.
pub fn advance_phase(conn: &Connection, session_id: &str) -> anyhow::Result<Phase> {
    let session = standup_db::sessions::get(conn, session_id)?
        .ok_or_else(|| anyhow::anyhow!("session not found: {session_id}"))?;

    let current: Phase = session.phase.parse()?;
    let next =
        current.next().ok_or_else(|| anyhow::anyhow!("already in terminal phase: {current}"))?;

    // Check that required artifacts exist and are approved
    for required_type in next.required_artifacts() {
        let artifact = standup_db::artifacts::get_latest_by_type(conn, session_id, required_type)?;
        match artifact {
            Some(a) if a.status == "approved" => {}
            Some(_) => {
                anyhow::bail!(
                    "artifact '{required_type}' exists but is not approved — approve it before advancing"
                );
            }
            None => {
                anyhow::bail!(
                    "required artifact '{required_type}' not found — create it before advancing to {next}"
                );
            }
        }
    }

    standup_db::sessions::update_phase(conn, session_id, next.db_key())?;
    Ok(next)
}

/// Complete a session.
pub fn complete_session(conn: &Connection, session_id: &str) -> anyhow::Result<()> {
    standup_db::sessions::update_status(conn, session_id, "completed").context("completing session")
}

/// Abandon a session.
pub fn abandon_session(conn: &Connection, session_id: &str) -> anyhow::Result<()> {
    standup_db::sessions::update_status(conn, session_id, "abandoned").context("abandoning session")
}

/// Get the current phase of a session.
pub fn current_phase(conn: &Connection, session_id: &str) -> anyhow::Result<Phase> {
    let session = standup_db::sessions::get(conn, session_id)?
        .ok_or_else(|| anyhow::anyhow!("session not found: {session_id}"))?;
    session.phase.parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Connection {
        standup_db::open_in_memory().unwrap()
    }

    #[test]
    fn create_and_get_phase() {
        let conn = setup();
        let id = create_session(&conn, "Build a feature").unwrap();
        let phase = current_phase(&conn, &id).unwrap();
        assert_eq!(phase, Phase::Discovery);
    }

    #[test]
    fn advance_phase_requires_approved_artifact() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();

        // Trying to advance from Discovery to RFC without a PRD should fail
        let err = advance_phase(&conn, &id).unwrap_err();
        assert!(err.to_string().contains("prd"));
    }

    #[test]
    fn advance_phase_with_draft_artifact_fails() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();

        // Create a draft PRD
        standup_db::artifacts::create(
            &conn,
            &standup_db::artifacts::NewArtifact {
                session_id: &id,
                artifact_type: "prd",
                title: "Test PRD",
                content: "content",
                phase: "discovery",
                created_by: "pm",
                work_item_id: None,
            },
        )
        .unwrap();

        let err = advance_phase(&conn, &id).unwrap_err();
        assert!(err.to_string().contains("not approved"));
    }

    #[test]
    fn advance_phase_succeeds_with_approved_artifact() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();

        let artifact_id = standup_db::artifacts::create(
            &conn,
            &standup_db::artifacts::NewArtifact {
                session_id: &id,
                artifact_type: "prd",
                title: "Test PRD",
                content: "content",
                phase: "discovery",
                created_by: "pm",
                work_item_id: None,
            },
        )
        .unwrap();
        standup_db::artifacts::update_status(&conn, artifact_id, "approved").unwrap();

        let next = advance_phase(&conn, &id).unwrap();
        assert_eq!(next, Phase::Rfc);
        assert_eq!(current_phase(&conn, &id).unwrap(), Phase::Rfc);
    }

    #[test]
    fn advance_from_terminal_phase_fails() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();

        // Manually set to terminal phase
        standup_db::sessions::update_phase(&conn, &id, "impl_plan").unwrap();
        let err = advance_phase(&conn, &id).unwrap_err();
        assert!(err.to_string().contains("terminal"));
    }

    #[test]
    fn complete_session_works() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();
        complete_session(&conn, &id).unwrap();

        let session = standup_db::sessions::get(&conn, &id).unwrap().unwrap();
        assert_eq!(session.status, "completed");
    }

    #[test]
    fn abandon_session_works() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();
        abandon_session(&conn, &id).unwrap();

        let session = standup_db::sessions::get(&conn, &id).unwrap().unwrap();
        assert_eq!(session.status, "abandoned");
    }
}
