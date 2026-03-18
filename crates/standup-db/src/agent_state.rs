use anyhow::Context;
use rusqlite::{Connection, params};

#[derive(Debug, Clone)]
pub struct AgentSession {
    pub id: i64,
    pub session_id: String,
    pub agent_role: String,
    pub last_spoke_at: Option<String>,
    pub messages_contributed: i64,
    pub total_cost_usd: f64,
}

pub fn upsert(
    conn: &Connection,
    session_id: &str,
    agent_role: &str,
    cost_usd: f64,
) -> anyhow::Result<()> {
    conn.execute(
        "INSERT INTO agent_sessions (session_id, agent_role, last_spoke_at, messages_contributed, total_cost_usd)
         VALUES (?1, ?2, datetime('now'), 1, ?3)
         ON CONFLICT(session_id, agent_role) DO UPDATE SET
             last_spoke_at = datetime('now'),
             messages_contributed = messages_contributed + 1,
             total_cost_usd = total_cost_usd + ?3",
        params![session_id, agent_role, cost_usd],
    )
    .context("upserting agent session")?;
    Ok(())
}

pub fn get_by_session(conn: &Connection, session_id: &str) -> anyhow::Result<Vec<AgentSession>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, agent_role, last_spoke_at, messages_contributed, total_cost_usd
             FROM agent_sessions WHERE session_id = ?1 ORDER BY agent_role",
        )
        .context("preparing agent sessions query")?;

    let rows = stmt
        .query_map(params![session_id], |row| {
            Ok(AgentSession {
                id: row.get(0)?,
                session_id: row.get(1)?,
                agent_role: row.get(2)?,
                last_spoke_at: row.get(3)?,
                messages_contributed: row.get(4)?,
                total_cost_usd: row.get(5)?,
            })
        })
        .context("querying agent sessions")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting agent sessions")
}

pub fn get(
    conn: &Connection,
    session_id: &str,
    agent_role: &str,
) -> anyhow::Result<Option<AgentSession>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, agent_role, last_spoke_at, messages_contributed, total_cost_usd
             FROM agent_sessions WHERE session_id = ?1 AND agent_role = ?2",
        )
        .context("preparing agent session select")?;

    let mut rows = stmt
        .query_map(params![session_id, agent_role], |row| {
            Ok(AgentSession {
                id: row.get(0)?,
                session_id: row.get(1)?,
                agent_role: row.get(2)?,
                last_spoke_at: row.get(3)?,
                messages_contributed: row.get(4)?,
                total_cost_usd: row.get(5)?,
            })
        })
        .context("querying agent session")?;

    match rows.next() {
        Some(row) => Ok(Some(row.context("reading agent session row")?)),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open_in_memory;

    fn setup() -> Connection {
        let conn = open_in_memory().unwrap();
        crate::sessions::create(&conn, "s1", "test").unwrap();
        conn
    }

    #[test]
    fn upsert_creates_new_entry() {
        let conn = setup();
        upsert(&conn, "s1", "pm", 0.05).unwrap();

        let agent = get(&conn, "s1", "pm").unwrap().unwrap();
        assert_eq!(agent.messages_contributed, 1);
        assert!((agent.total_cost_usd - 0.05).abs() < f64::EPSILON);
        assert!(agent.last_spoke_at.is_some());
    }

    #[test]
    fn upsert_increments_on_conflict() {
        let conn = setup();
        upsert(&conn, "s1", "pm", 0.05).unwrap();
        upsert(&conn, "s1", "pm", 0.03).unwrap();

        let agent = get(&conn, "s1", "pm").unwrap().unwrap();
        assert_eq!(agent.messages_contributed, 2);
        assert!((agent.total_cost_usd - 0.08).abs() < f64::EPSILON);
    }

    #[test]
    fn get_by_session_returns_all_agents() {
        let conn = setup();
        upsert(&conn, "s1", "pm", 0.01).unwrap();
        upsert(&conn, "s1", "architect", 0.02).unwrap();
        upsert(&conn, "s1", "ux", 0.01).unwrap();

        let agents = get_by_session(&conn, "s1").unwrap();
        assert_eq!(agents.len(), 3);
    }

    #[test]
    fn get_nonexistent_returns_none() {
        let conn = setup();
        assert!(get(&conn, "s1", "pm").unwrap().is_none());
    }
}
