use anyhow::Context;
use rusqlite::{Connection, params};

#[derive(Debug, Clone)]
pub struct CostEntry {
    pub id: i64,
    pub session_id: String,
    pub agent_role: String,
    pub model: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost_usd: f64,
    pub created_at: String,
}

pub struct NewCostEntry<'a> {
    pub session_id: &'a str,
    pub agent_role: &'a str,
    pub model: &'a str,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost_usd: f64,
}

pub fn insert(conn: &Connection, entry: &NewCostEntry<'_>) -> anyhow::Result<i64> {
    conn.execute(
        "INSERT INTO cost_log (session_id, agent_role, model, input_tokens, output_tokens, cost_usd)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            entry.session_id,
            entry.agent_role,
            entry.model,
            entry.input_tokens,
            entry.output_tokens,
            entry.cost_usd,
        ],
    )
    .context("inserting cost log entry")?;
    Ok(conn.last_insert_rowid())
}

pub fn total_by_session(conn: &Connection, session_id: &str) -> anyhow::Result<f64> {
    conn.query_row(
        "SELECT COALESCE(SUM(cost_usd), 0.0) FROM cost_log WHERE session_id = ?1",
        params![session_id],
        |row| row.get(0),
    )
    .context("summing session cost")
}

pub fn total_by_agent(
    conn: &Connection,
    session_id: &str,
    agent_role: &str,
) -> anyhow::Result<f64> {
    conn.query_row(
        "SELECT COALESCE(SUM(cost_usd), 0.0) FROM cost_log WHERE session_id = ?1 AND agent_role = ?2",
        params![session_id, agent_role],
        |row| row.get(0),
    )
    .context("summing agent cost")
}

pub fn list_by_session(conn: &Connection, session_id: &str) -> anyhow::Result<Vec<CostEntry>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, agent_role, model, input_tokens, output_tokens, cost_usd, created_at
             FROM cost_log WHERE session_id = ?1 ORDER BY id ASC",
        )
        .context("preparing cost log query")?;

    let rows = stmt
        .query_map(params![session_id], |row| {
            Ok(CostEntry {
                id: row.get(0)?,
                session_id: row.get(1)?,
                agent_role: row.get(2)?,
                model: row.get(3)?,
                input_tokens: row.get(4)?,
                output_tokens: row.get(5)?,
                cost_usd: row.get(6)?,
                created_at: row.get(7)?,
            })
        })
        .context("querying cost log")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting cost log")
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

    fn new_entry(agent: &str, cost: f64) -> NewCostEntry<'_> {
        NewCostEntry {
            session_id: "s1",
            agent_role: agent,
            model: "claude-sonnet-4-20250514",
            input_tokens: 1000,
            output_tokens: 500,
            cost_usd: cost,
        }
    }

    #[test]
    fn insert_and_list() {
        let conn = setup();
        insert(&conn, &new_entry("pm", 0.05)).unwrap();
        insert(&conn, &new_entry("architect", 0.03)).unwrap();

        let entries = list_by_session(&conn, "s1").unwrap();
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn total_by_session_sums_correctly() {
        let conn = setup();
        insert(&conn, &new_entry("pm", 0.05)).unwrap();
        insert(&conn, &new_entry("architect", 0.03)).unwrap();
        insert(&conn, &new_entry("pm", 0.02)).unwrap();

        let total = total_by_session(&conn, "s1").unwrap();
        assert!((total - 0.10).abs() < 1e-10);
    }

    #[test]
    fn total_by_agent_filters() {
        let conn = setup();
        insert(&conn, &new_entry("pm", 0.05)).unwrap();
        insert(&conn, &new_entry("architect", 0.03)).unwrap();

        let pm_cost = total_by_agent(&conn, "s1", "pm").unwrap();
        assert!((pm_cost - 0.05).abs() < f64::EPSILON);
    }

    #[test]
    fn total_for_empty_session_is_zero() {
        let conn = setup();
        let total = total_by_session(&conn, "s1").unwrap();
        assert!((total - 0.0).abs() < f64::EPSILON);
    }
}
