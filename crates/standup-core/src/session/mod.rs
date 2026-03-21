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

/// Set the starting phase of a session, skipping earlier phases.
///
/// Only valid when the session is still at `Discovery` (i.e. nothing has happened yet).
/// The target must be a valid starting phase (not `ImplPlan`).
pub fn set_starting_phase(
    conn: &Connection,
    session_id: &str,
    target: Phase,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        target.is_valid_starting_phase(),
        "cannot start a session at {target} — ImplPlan requires preceding phases"
    );

    let session = standup_db::sessions::get(conn, session_id)?
        .ok_or_else(|| anyhow::anyhow!("session not found: {session_id}"))?;

    let current: Phase = session.phase.parse()?;
    anyhow::ensure!(
        current == Phase::Discovery,
        "can only set starting phase from Discovery, currently at {current}"
    );

    if target != Phase::Discovery {
        standup_db::sessions::update_phase(conn, session_id, target.db_key())?;
    }
    Ok(())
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
    fn set_starting_phase_to_rfc_succeeds() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();
        set_starting_phase(&conn, &id, Phase::Rfc).unwrap();
        assert_eq!(current_phase(&conn, &id).unwrap(), Phase::Rfc);
    }

    #[test]
    fn set_starting_phase_to_user_stories_succeeds() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();
        set_starting_phase(&conn, &id, Phase::UserStories).unwrap();
        assert_eq!(current_phase(&conn, &id).unwrap(), Phase::UserStories);
    }

    #[test]
    fn set_starting_phase_to_discovery_is_noop() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();
        set_starting_phase(&conn, &id, Phase::Discovery).unwrap();
        assert_eq!(current_phase(&conn, &id).unwrap(), Phase::Discovery);
    }

    #[test]
    fn set_starting_phase_to_impl_plan_fails() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();
        let err = set_starting_phase(&conn, &id, Phase::ImplPlan).unwrap_err();
        assert!(err.to_string().contains("ImplPlan"));
    }

    #[test]
    fn set_starting_phase_when_not_at_discovery_fails() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();
        standup_db::sessions::update_phase(&conn, &id, "rfc").unwrap();
        let err = set_starting_phase(&conn, &id, Phase::UserStories).unwrap_err();
        assert!(err.to_string().contains("Discovery"));
    }

    #[test]
    fn set_starting_phase_then_advance_from_rfc() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();

        // Skip to RFC
        set_starting_phase(&conn, &id, Phase::Rfc).unwrap();
        assert_eq!(current_phase(&conn, &id).unwrap(), Phase::Rfc);

        // Create and approve an RFC artifact, then advance to UserStories
        let art_id = standup_db::artifacts::create(
            &conn,
            &standup_db::artifacts::NewArtifact {
                session_id: &id,
                artifact_type: "rfc",
                title: "Test RFC",
                content: "rfc content",
                phase: "rfc",
                created_by: "architect",
                work_item_id: None,
            },
        )
        .unwrap();
        standup_db::artifacts::update_status(&conn, art_id, "approved").unwrap();

        let next = advance_phase(&conn, &id).unwrap();
        assert_eq!(next, Phase::UserStories);
    }

    #[test]
    fn set_starting_phase_then_advance_from_user_stories() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();

        // Skip to UserStories
        set_starting_phase(&conn, &id, Phase::UserStories).unwrap();
        assert_eq!(current_phase(&conn, &id).unwrap(), Phase::UserStories);

        // Create and approve a user_story artifact, then advance to ImplPlan
        let art_id = standup_db::artifacts::create(
            &conn,
            &standup_db::artifacts::NewArtifact {
                session_id: &id,
                artifact_type: "user_story",
                title: "Test Story",
                content: "story content",
                phase: "user_stories",
                created_by: "pm",
                work_item_id: None,
            },
        )
        .unwrap();
        standup_db::artifacts::update_status(&conn, art_id, "approved").unwrap();

        let next = advance_phase(&conn, &id).unwrap();
        assert_eq!(next, Phase::ImplPlan);
    }

    #[test]
    fn set_starting_phase_nonexistent_session_fails() {
        let conn = setup();
        let err = set_starting_phase(&conn, "nonexistent", Phase::Rfc).unwrap_err();
        assert!(err.to_string().contains("session not found"));
    }

    #[test]
    fn set_starting_phase_idempotent_for_discovery() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();

        // Setting to Discovery multiple times is fine (no-op)
        set_starting_phase(&conn, &id, Phase::Discovery).unwrap();
        set_starting_phase(&conn, &id, Phase::Discovery).unwrap();
        assert_eq!(current_phase(&conn, &id).unwrap(), Phase::Discovery);
    }

    #[test]
    fn set_starting_phase_cannot_be_called_twice_with_skip() {
        let conn = setup();
        let id = create_session(&conn, "test").unwrap();

        // First skip succeeds
        set_starting_phase(&conn, &id, Phase::Rfc).unwrap();

        // Second skip fails because we're no longer at Discovery
        let err = set_starting_phase(&conn, &id, Phase::UserStories).unwrap_err();
        assert!(err.to_string().contains("Discovery"));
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
