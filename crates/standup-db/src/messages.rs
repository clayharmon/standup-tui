use anyhow::Context;
use rusqlite::{Connection, params};

#[derive(Debug, Clone)]
pub struct Message {
    pub id: i64,
    pub session_id: String,
    pub role: String,
    pub content: String,
    pub phase: String,
    pub cost_usd: f64,
    pub model: Option<String>,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub created_at: String,
}

pub struct NewMessage<'a> {
    pub session_id: &'a str,
    pub role: &'a str,
    pub content: &'a str,
    pub phase: &'a str,
    pub cost_usd: f64,
    pub model: Option<&'a str>,
    pub input_tokens: i64,
    pub output_tokens: i64,
}

pub fn insert(conn: &Connection, msg: &NewMessage<'_>) -> anyhow::Result<i64> {
    conn.execute(
        "INSERT INTO messages (session_id, role, content, phase, cost_usd, model, input_tokens, output_tokens)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            msg.session_id,
            msg.role,
            msg.content,
            msg.phase,
            msg.cost_usd,
            msg.model,
            msg.input_tokens,
            msg.output_tokens,
        ],
    )
    .context("inserting message")?;
    Ok(conn.last_insert_rowid())
}

pub fn get_by_session(conn: &Connection, session_id: &str) -> anyhow::Result<Vec<Message>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, role, content, phase, cost_usd, model, input_tokens, output_tokens, created_at
             FROM messages WHERE session_id = ?1 ORDER BY id ASC",
        )
        .context("preparing messages query")?;

    let rows = stmt.query_map(params![session_id], row_to_message).context("querying messages")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting messages")
}

pub fn get_recent(conn: &Connection, session_id: &str, limit: u32) -> anyhow::Result<Vec<Message>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, role, content, phase, cost_usd, model, input_tokens, output_tokens, created_at
             FROM messages WHERE session_id = ?1 ORDER BY id DESC LIMIT ?2",
        )
        .context("preparing recent messages query")?;

    let mut rows: Vec<Message> = stmt
        .query_map(params![session_id, limit], row_to_message)
        .context("querying recent messages")?
        .collect::<Result<Vec<_>, _>>()
        .context("collecting recent messages")?;

    rows.reverse();
    Ok(rows)
}

/// Count agent discussion messages since the most recent artifact was created.
///
/// Excludes steering, drafting, and revision messages (internal orchestration)
/// and user messages. If no artifacts exist yet, counts all discussion messages.
pub fn count_discussion_since_last_artifact(
    conn: &Connection,
    session_id: &str,
) -> anyhow::Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM messages
         WHERE session_id = ?1
           AND phase NOT IN ('steering', 'drafting', 'revision')
           AND role != 'user'
           AND id > COALESCE(
               (SELECT MAX(m2.id) FROM messages m2
                WHERE m2.session_id = ?1
                  AND m2.phase IN ('drafting', 'revision')),
               0
           )",
        params![session_id],
        |row| row.get(0),
    )
    .context("counting discussion messages since last artifact")
}

/// Count distinct agent speakers since the most recent artifact was created.
///
/// Parallel discussions (e.g. 3 agents speaking simultaneously) count as 3
/// distinct speakers even though the message count may also be 3. This gives a
/// more accurate picture of discussion breadth than raw message count.
pub fn count_distinct_speakers_since_last_artifact(
    conn: &Connection,
    session_id: &str,
) -> anyhow::Result<i64> {
    conn.query_row(
        "SELECT COUNT(DISTINCT role) FROM messages
         WHERE session_id = ?1
           AND phase NOT IN ('steering', 'drafting', 'revision')
           AND role != 'user'
           AND id > COALESCE(
               (SELECT MAX(m2.id) FROM messages m2
                WHERE m2.session_id = ?1
                  AND m2.phase IN ('drafting', 'revision')),
               0
           )",
        params![session_id],
        |row| row.get(0),
    )
    .context("counting distinct speakers since last artifact")
}

pub fn count_by_session(conn: &Connection, session_id: &str) -> anyhow::Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM messages WHERE session_id = ?1",
        params![session_id],
        |row| row.get(0),
    )
    .context("counting messages")
}

fn row_to_message(row: &rusqlite::Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: row.get(0)?,
        session_id: row.get(1)?,
        role: row.get(2)?,
        content: row.get(3)?,
        phase: row.get(4)?,
        cost_usd: row.get(5)?,
        model: row.get(6)?,
        input_tokens: row.get(7)?,
        output_tokens: row.get(8)?,
        created_at: row.get(9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open_in_memory;

    fn setup() -> Connection {
        let conn = open_in_memory().unwrap();
        crate::sessions::create(&conn, "s1", "test goal").unwrap();
        conn
    }

    fn new_msg<'a>(role: &'a str, content: &'a str) -> NewMessage<'a> {
        NewMessage {
            session_id: "s1",
            role,
            content,
            phase: "discovery",
            cost_usd: 0.01,
            model: Some("claude-sonnet-4-20250514"),
            input_tokens: 100,
            output_tokens: 50,
        }
    }

    #[test]
    fn insert_and_get() {
        let conn = setup();
        let id = insert(&conn, &new_msg("pm", "Hello team")).unwrap();
        assert!(id > 0);

        let msgs = get_by_session(&conn, "s1").unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].role, "pm");
        assert_eq!(msgs[0].content, "Hello team");
    }

    #[test]
    fn get_recent_returns_limited_in_order() {
        let conn = setup();
        for i in 0..5 {
            insert(&conn, &new_msg("pm", &format!("msg {i}"))).unwrap();
        }

        let recent = get_recent(&conn, "s1", 3).unwrap();
        assert_eq!(recent.len(), 3);
        assert_eq!(recent[0].content, "msg 2");
        assert_eq!(recent[2].content, "msg 4");
    }

    #[test]
    fn count_by_session_correct() {
        let conn = setup();
        assert_eq!(count_by_session(&conn, "s1").unwrap(), 0);

        insert(&conn, &new_msg("user", "hi")).unwrap();
        insert(&conn, &new_msg("pm", "hello")).unwrap();
        assert_eq!(count_by_session(&conn, "s1").unwrap(), 2);
    }

    #[test]
    fn foreign_key_enforced() {
        let conn = open_in_memory().unwrap();
        let result = insert(&conn, &new_msg("pm", "orphan"));
        assert!(result.is_err());
    }

    #[test]
    fn discussion_count_empty_session() {
        let conn = setup();
        assert_eq!(count_discussion_since_last_artifact(&conn, "s1").unwrap(), 0);
    }

    #[test]
    fn discussion_count_excludes_steering_and_user() {
        let conn = setup();
        // User message — excluded
        insert(&conn, &new_msg("user", "hi")).unwrap();
        // Steering message — excluded
        insert(&conn, &NewMessage { phase: "steering", ..new_msg("pm", "steering decision") })
            .unwrap();
        // Discussion message — counted
        insert(&conn, &new_msg("architect", "good point")).unwrap();
        insert(&conn, &new_msg("ux", "I agree")).unwrap();

        assert_eq!(count_discussion_since_last_artifact(&conn, "s1").unwrap(), 2);
    }

    #[test]
    fn discussion_count_resets_after_drafting() {
        let conn = setup();
        // Some discussion
        insert(&conn, &new_msg("architect", "let's do X")).unwrap();
        insert(&conn, &new_msg("senior_dev", "sounds good")).unwrap();

        // A drafting message (simulates artifact creation)
        insert(
            &conn,
            &NewMessage { phase: "drafting", ..new_msg("architect", "# RFC content...") },
        )
        .unwrap();

        // New discussion after draft
        insert(&conn, &new_msg("ux", "looks good but...")).unwrap();

        assert_eq!(count_discussion_since_last_artifact(&conn, "s1").unwrap(), 1);
    }

    #[test]
    fn distinct_speakers_empty_session() {
        let conn = setup();
        assert_eq!(count_distinct_speakers_since_last_artifact(&conn, "s1").unwrap(), 0);
    }

    #[test]
    fn distinct_speakers_counts_unique_roles() {
        let conn = setup();
        // Three agents speak (parallel discussion)
        insert(&conn, &new_msg("architect", "point A")).unwrap();
        insert(&conn, &new_msg("senior_dev", "point B")).unwrap();
        insert(&conn, &new_msg("qe", "point C")).unwrap();
        assert_eq!(count_distinct_speakers_since_last_artifact(&conn, "s1").unwrap(), 3);
    }

    #[test]
    fn distinct_speakers_deduplicates_same_agent() {
        let conn = setup();
        // Same agent speaks multiple times
        insert(&conn, &new_msg("architect", "first point")).unwrap();
        insert(&conn, &new_msg("architect", "second point")).unwrap();
        insert(&conn, &new_msg("senior_dev", "I agree")).unwrap();
        // 2 distinct speakers, not 3 messages
        assert_eq!(count_distinct_speakers_since_last_artifact(&conn, "s1").unwrap(), 2);
    }

    #[test]
    fn distinct_speakers_resets_after_drafting() {
        let conn = setup();
        insert(&conn, &new_msg("architect", "design")).unwrap();
        insert(&conn, &new_msg("senior_dev", "looks good")).unwrap();
        insert(&conn, &new_msg("qe", "tests?")).unwrap();

        // Drafting resets the count
        insert(&conn, &NewMessage { phase: "drafting", ..new_msg("architect", "# RFC") }).unwrap();

        // Only one speaker after the draft
        insert(&conn, &new_msg("ux", "nice")).unwrap();
        assert_eq!(count_distinct_speakers_since_last_artifact(&conn, "s1").unwrap(), 1);
    }

    #[test]
    fn distinct_speakers_excludes_user_and_steering() {
        let conn = setup();
        insert(&conn, &new_msg("user", "hi")).unwrap();
        insert(&conn, &NewMessage { phase: "steering", ..new_msg("pm", "action") }).unwrap();
        insert(&conn, &new_msg("architect", "point")).unwrap();
        // Only architect counts
        assert_eq!(count_distinct_speakers_since_last_artifact(&conn, "s1").unwrap(), 1);
    }
}
