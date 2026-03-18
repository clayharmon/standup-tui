use anyhow::Context;
use rusqlite::{Connection, params};

#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    pub goal: String,
    pub phase: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub metadata: String,
}

pub fn create(conn: &Connection, id: &str, goal: &str) -> anyhow::Result<()> {
    conn.execute("INSERT INTO sessions (id, goal) VALUES (?1, ?2)", params![id, goal])
        .context("inserting session")?;
    Ok(())
}

pub fn get(conn: &Connection, id: &str) -> anyhow::Result<Option<Session>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, goal, phase, status, created_at, updated_at, completed_at, metadata
             FROM sessions WHERE id = ?1",
        )
        .context("preparing session select")?;

    let mut rows = stmt
        .query_map(params![id], |row| {
            Ok(Session {
                id: row.get(0)?,
                goal: row.get(1)?,
                phase: row.get(2)?,
                status: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
                completed_at: row.get(6)?,
                metadata: row.get(7)?,
            })
        })
        .context("querying session")?;

    match rows.next() {
        Some(row) => Ok(Some(row.context("reading session row")?)),
        None => Ok(None),
    }
}

pub fn update_phase(conn: &Connection, id: &str, phase: &str) -> anyhow::Result<()> {
    let updated = conn
        .execute(
            "UPDATE sessions SET phase = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![phase, id],
        )
        .context("updating session phase")?;
    anyhow::ensure!(updated == 1, "session not found: {id}");
    Ok(())
}

pub fn update_status(conn: &Connection, id: &str, status: &str) -> anyhow::Result<()> {
    let completed_clause = if status == "completed" || status == "abandoned" {
        ", completed_at = datetime('now')"
    } else {
        ""
    };
    let sql = format!(
        "UPDATE sessions SET status = ?1, updated_at = datetime('now'){completed_clause} WHERE id = ?2"
    );
    let updated = conn.execute(&sql, params![status, id]).context("updating session status")?;
    anyhow::ensure!(updated == 1, "session not found: {id}");
    Ok(())
}

pub fn list_active(conn: &Connection) -> anyhow::Result<Vec<Session>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, goal, phase, status, created_at, updated_at, completed_at, metadata
             FROM sessions WHERE status = 'active' ORDER BY created_at DESC",
        )
        .context("preparing active sessions query")?;

    let rows = stmt
        .query_map([], |row| {
            Ok(Session {
                id: row.get(0)?,
                goal: row.get(1)?,
                phase: row.get(2)?,
                status: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
                completed_at: row.get(6)?,
                metadata: row.get(7)?,
            })
        })
        .context("querying active sessions")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting active sessions")
}

pub fn list_all(conn: &Connection) -> anyhow::Result<Vec<Session>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, goal, phase, status, created_at, updated_at, completed_at, metadata
             FROM sessions ORDER BY created_at DESC",
        )
        .context("preparing all sessions query")?;

    let rows = stmt
        .query_map([], |row| {
            Ok(Session {
                id: row.get(0)?,
                goal: row.get(1)?,
                phase: row.get(2)?,
                status: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
                completed_at: row.get(6)?,
                metadata: row.get(7)?,
            })
        })
        .context("querying all sessions")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting all sessions")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open_in_memory;

    #[test]
    fn create_and_get_session() {
        let conn = open_in_memory().unwrap();
        create(&conn, "test-123", "Build a feature").unwrap();

        let session = get(&conn, "test-123").unwrap().unwrap();
        assert_eq!(session.id, "test-123");
        assert_eq!(session.goal, "Build a feature");
        assert_eq!(session.phase, "discovery");
        assert_eq!(session.status, "active");
        assert!(session.completed_at.is_none());
    }

    #[test]
    fn get_nonexistent_returns_none() {
        let conn = open_in_memory().unwrap();
        assert!(get(&conn, "nope").unwrap().is_none());
    }

    #[test]
    fn update_phase_succeeds() {
        let conn = open_in_memory().unwrap();
        create(&conn, "test-1", "goal").unwrap();
        update_phase(&conn, "test-1", "rfc").unwrap();

        let session = get(&conn, "test-1").unwrap().unwrap();
        assert_eq!(session.phase, "rfc");
    }

    #[test]
    fn update_phase_nonexistent_fails() {
        let conn = open_in_memory().unwrap();
        assert!(update_phase(&conn, "nope", "rfc").is_err());
    }

    #[test]
    fn update_status_to_completed() {
        let conn = open_in_memory().unwrap();
        create(&conn, "test-1", "goal").unwrap();
        update_status(&conn, "test-1", "completed").unwrap();

        let session = get(&conn, "test-1").unwrap().unwrap();
        assert_eq!(session.status, "completed");
        assert!(session.completed_at.is_some());
    }

    #[test]
    fn list_active_filters_correctly() {
        let conn = open_in_memory().unwrap();
        create(&conn, "s1", "active goal").unwrap();
        create(&conn, "s2", "completed goal").unwrap();
        update_status(&conn, "s2", "completed").unwrap();

        let active = list_active(&conn).unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, "s1");
    }

    #[test]
    fn list_all_returns_everything() {
        let conn = open_in_memory().unwrap();
        create(&conn, "s1", "g1").unwrap();
        create(&conn, "s2", "g2").unwrap();
        update_status(&conn, "s2", "completed").unwrap();

        let all = list_all(&conn).unwrap();
        assert_eq!(all.len(), 2);
    }
}
