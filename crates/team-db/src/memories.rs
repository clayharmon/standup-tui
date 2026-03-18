use anyhow::Context;
use rusqlite::{Connection, params};

#[derive(Debug, Clone)]
pub struct Memory {
    pub id: i64,
    pub agent_role: String,
    pub session_id: Option<String>,
    pub memory_type: String,
    pub content: String,
    pub importance: f64,
    pub created_at: String,
    pub last_accessed_at: String,
    pub access_count: i64,
    pub metadata: String,
}

pub struct NewMemory<'a> {
    pub agent_role: &'a str,
    pub session_id: Option<&'a str>,
    pub memory_type: &'a str,
    pub content: &'a str,
    pub importance: f64,
}

pub fn insert(conn: &Connection, memory: &NewMemory<'_>) -> anyhow::Result<i64> {
    conn.execute(
        "INSERT INTO memories (agent_role, session_id, memory_type, content, importance)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            memory.agent_role,
            memory.session_id,
            memory.memory_type,
            memory.content,
            memory.importance,
        ],
    )
    .context("inserting memory")?;
    Ok(conn.last_insert_rowid())
}

pub fn get(conn: &Connection, id: i64) -> anyhow::Result<Option<Memory>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, agent_role, session_id, memory_type, content, importance,
                    created_at, last_accessed_at, access_count, metadata
             FROM memories WHERE id = ?1",
        )
        .context("preparing memory select")?;

    let mut rows = stmt.query_map(params![id], row_to_memory).context("querying memory")?;

    match rows.next() {
        Some(row) => Ok(Some(row.context("reading memory row")?)),
        None => Ok(None),
    }
}

pub fn get_by_agent(
    conn: &Connection,
    agent_role: &str,
    limit: u32,
) -> anyhow::Result<Vec<Memory>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, agent_role, session_id, memory_type, content, importance,
                    created_at, last_accessed_at, access_count, metadata
             FROM memories WHERE agent_role = ?1
             ORDER BY created_at DESC LIMIT ?2",
        )
        .context("preparing agent memories query")?;

    let rows = stmt
        .query_map(params![agent_role, limit], row_to_memory)
        .context("querying agent memories")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting agent memories")
}

pub fn get_by_agent_and_type(
    conn: &Connection,
    agent_role: &str,
    memory_type: &str,
) -> anyhow::Result<Vec<Memory>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, agent_role, session_id, memory_type, content, importance,
                    created_at, last_accessed_at, access_count, metadata
             FROM memories WHERE agent_role = ?1 AND memory_type = ?2
             ORDER BY created_at DESC",
        )
        .context("preparing typed memories query")?;

    let rows = stmt
        .query_map(params![agent_role, memory_type], row_to_memory)
        .context("querying typed memories")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting typed memories")
}

pub fn get_recent_by_agent(
    conn: &Connection,
    agent_roles: &[&str],
    limit: u32,
) -> anyhow::Result<Vec<Memory>> {
    let placeholders: Vec<String> =
        agent_roles.iter().enumerate().map(|(i, _)| format!("?{}", i + 1)).collect();
    let sql = format!(
        "SELECT id, agent_role, session_id, memory_type, content, importance,
                created_at, last_accessed_at, access_count, metadata
         FROM memories WHERE agent_role IN ({})
         ORDER BY created_at DESC LIMIT ?{}",
        placeholders.join(", "),
        agent_roles.len() + 1
    );

    let mut stmt = conn.prepare(&sql).context("preparing recent memories query")?;

    let mut param_values: Vec<Box<dyn rusqlite::types::ToSql>> = agent_roles
        .iter()
        .map(|r| Box::new((*r).to_string()) as Box<dyn rusqlite::types::ToSql>)
        .collect();
    param_values.push(Box::new(limit));

    let params_ref: Vec<&dyn rusqlite::types::ToSql> =
        param_values.iter().map(AsRef::as_ref).collect();

    let rows =
        stmt.query_map(params_ref.as_slice(), row_to_memory).context("querying recent memories")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting recent memories")
}

pub fn update_access(conn: &Connection, id: i64) -> anyhow::Result<()> {
    conn.execute(
        "UPDATE memories SET last_accessed_at = datetime('now'), access_count = access_count + 1
         WHERE id = ?1",
        params![id],
    )
    .context("updating memory access")?;
    Ok(())
}

pub fn delete(conn: &Connection, id: i64) -> anyhow::Result<()> {
    conn.execute("DELETE FROM memories WHERE id = ?1", params![id]).context("deleting memory")?;
    Ok(())
}

fn row_to_memory(row: &rusqlite::Row<'_>) -> rusqlite::Result<Memory> {
    Ok(Memory {
        id: row.get(0)?,
        agent_role: row.get(1)?,
        session_id: row.get(2)?,
        memory_type: row.get(3)?,
        content: row.get(4)?,
        importance: row.get(5)?,
        created_at: row.get(6)?,
        last_accessed_at: row.get(7)?,
        access_count: row.get(8)?,
        metadata: row.get(9)?,
    })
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

    fn new_memory<'a>(agent: &'a str, content: &'a str) -> NewMemory<'a> {
        NewMemory {
            agent_role: agent,
            session_id: Some("s1"),
            memory_type: "decision",
            content,
            importance: 0.8,
        }
    }

    #[test]
    fn insert_and_get() {
        let conn = setup();
        let id = insert(&conn, &new_memory("pm", "We chose REST over GraphQL")).unwrap();

        let memory = get(&conn, id).unwrap().unwrap();
        assert_eq!(memory.agent_role, "pm");
        assert_eq!(memory.content, "We chose REST over GraphQL");
        assert!((memory.importance - 0.8).abs() < f64::EPSILON);
        assert_eq!(memory.access_count, 0);
    }

    #[test]
    fn get_by_agent_filtered() {
        let conn = setup();
        insert(&conn, &new_memory("pm", "memory 1")).unwrap();
        insert(&conn, &new_memory("architect", "memory 2")).unwrap();
        insert(&conn, &new_memory("pm", "memory 3")).unwrap();

        let pm_memories = get_by_agent(&conn, "pm", 10).unwrap();
        assert_eq!(pm_memories.len(), 2);
    }

    #[test]
    fn get_by_agent_and_type_filtered() {
        let conn = setup();
        insert(&conn, &new_memory("pm", "decision 1")).unwrap();
        insert(&conn, &NewMemory { memory_type: "preference", ..new_memory("pm", "pref 1") })
            .unwrap();

        let decisions = get_by_agent_and_type(&conn, "pm", "decision").unwrap();
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].content, "decision 1");
    }

    #[test]
    fn update_access_increments() {
        let conn = setup();
        let id = insert(&conn, &new_memory("pm", "test")).unwrap();

        update_access(&conn, id).unwrap();
        update_access(&conn, id).unwrap();

        let memory = get(&conn, id).unwrap().unwrap();
        assert_eq!(memory.access_count, 2);
    }

    #[test]
    fn delete_removes_memory() {
        let conn = setup();
        let id = insert(&conn, &new_memory("pm", "test")).unwrap();
        delete(&conn, id).unwrap();
        assert!(get(&conn, id).unwrap().is_none());
    }

    #[test]
    fn cross_agent_query() {
        let conn = setup();
        insert(&conn, &new_memory("pm", "pm mem")).unwrap();
        insert(&conn, &new_memory("shared", "shared mem")).unwrap();
        insert(&conn, &new_memory("architect", "arch mem")).unwrap();

        let results = get_recent_by_agent(&conn, &["pm", "shared"], 10).unwrap();
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn memory_without_session() {
        let conn = setup();
        let id = insert(
            &conn,
            &NewMemory {
                agent_role: "pm",
                session_id: None,
                memory_type: "preference",
                content: "cross-session preference",
                importance: 0.9,
            },
        )
        .unwrap();

        let memory = get(&conn, id).unwrap().unwrap();
        assert!(memory.session_id.is_none());
    }
}
