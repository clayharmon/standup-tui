pub mod retrieval;
pub mod types;

use anyhow::Context;
use rusqlite::Connection;

use crate::{
    agents::prompts::PromptMemory,
    config::MemoryConfig,
    memory::{
        retrieval::{hybrid_score, rank_memories, recency_score},
        types::{NewMemoryParams, ScoredMemory},
    },
};

/// Store a new memory in the database.
pub fn store_memory(conn: &Connection, params: &NewMemoryParams) -> anyhow::Result<i64> {
    let mem = team_db::memories::NewMemory {
        agent_role: &params.agent_role,
        session_id: params.session_id.as_deref(),
        memory_type: params.memory_type.as_str(),
        content: &params.content,
        importance: params.importance,
    };
    team_db::memories::insert(conn, &mem).context("storing memory")
}

/// Retrieve and score memories for an agent, returning the top-k by hybrid score.
///
/// This is the text-only retrieval path (no vector search). It fetches recent memories
/// for the specified agent roles and scores them by recency and importance only
/// (similarity defaults to 0.5 when no embedding search is available).
pub fn retrieve_memories_text_only(
    conn: &Connection,
    agent_roles: &[&str],
    limit: usize,
    config: &MemoryConfig,
) -> anyhow::Result<Vec<ScoredMemory>> {
    // Fetch more than we need, then score and rank
    #[allow(clippy::cast_possible_truncation)]
    let fetch_limit = (limit * 3).min(50) as u32;
    let raw_memories = team_db::memories::get_recent_by_agent(conn, agent_roles, fetch_limit)
        .context("fetching memories for scoring")?;

    let now = chrono::Utc::now();
    let scored: Vec<ScoredMemory> = raw_memories
        .into_iter()
        .map(|m| {
            let days_since = parse_days_since(&m.last_accessed_at, now);
            let rec = recency_score(days_since);
            let sim = 0.5; // Default similarity when no vector search
            let score = hybrid_score(sim, days_since, m.importance, config);

            ScoredMemory {
                id: m.id,
                agent_role: m.agent_role,
                memory_type: m.memory_type,
                content: m.content,
                importance: m.importance,
                similarity: sim,
                recency_score: rec,
                final_score: score,
            }
        })
        .collect();

    Ok(rank_memories(scored, limit))
}

/// Convert scored memories to the prompt format for injection into system prompts.
pub fn memories_to_prompt(memories: &[ScoredMemory]) -> Vec<PromptMemory> {
    memories
        .iter()
        .map(|m| PromptMemory { memory_type: m.memory_type.clone(), content: m.content.clone() })
        .collect()
}

/// Parse days since a datetime string, defaulting to 0 on parse failure.
#[allow(clippy::cast_precision_loss)]
fn parse_days_since(datetime_str: &str, now: chrono::DateTime<chrono::Utc>) -> f64 {
    chrono::NaiveDateTime::parse_from_str(datetime_str, "%Y-%m-%d %H:%M:%S")
        .map(|dt| {
            let then = dt.and_utc();
            let duration = now.signed_duration_since(then);
            duration.num_hours() as f64 / 24.0
        })
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::types::MemoryType;

    fn setup() -> Connection {
        let conn = team_db::open_in_memory().unwrap();
        team_db::sessions::create(&conn, "s1", "test").unwrap();
        conn
    }

    #[test]
    fn store_and_retrieve_memories() {
        let conn = setup();
        let config = MemoryConfig::default();

        store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "pm".into(),
                session_id: Some("s1".into()),
                memory_type: MemoryType::Decision,
                content: "We chose REST over GraphQL".into(),
                importance: 0.9,
            },
        )
        .unwrap();

        store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "pm".into(),
                session_id: Some("s1".into()),
                memory_type: MemoryType::Preference,
                content: "User prefers simple solutions".into(),
                importance: 0.7,
            },
        )
        .unwrap();

        let results = retrieve_memories_text_only(&conn, &["pm"], 5, &config).unwrap();
        assert_eq!(results.len(), 2);
        // Both should have positive scores
        assert!(results[0].final_score > 0.0);
        assert!(results[1].final_score > 0.0);
    }

    #[test]
    fn retrieve_includes_shared_namespace() {
        let conn = setup();
        let config = MemoryConfig::default();

        store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "pm".into(),
                session_id: None,
                memory_type: MemoryType::Context,
                content: "PM-specific memory".into(),
                importance: 0.5,
            },
        )
        .unwrap();

        store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "shared".into(),
                session_id: None,
                memory_type: MemoryType::Context,
                content: "Shared memory".into(),
                importance: 0.5,
            },
        )
        .unwrap();

        let results = retrieve_memories_text_only(&conn, &["pm", "shared"], 10, &config).unwrap();
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn retrieve_respects_limit() {
        let conn = setup();
        let config = MemoryConfig::default();

        for i in 0..10 {
            store_memory(
                &conn,
                &NewMemoryParams {
                    agent_role: "pm".into(),
                    session_id: Some("s1".into()),
                    memory_type: MemoryType::Decision,
                    content: format!("decision {i}"),
                    importance: 0.5,
                },
            )
            .unwrap();
        }

        let results = retrieve_memories_text_only(&conn, &["pm"], 3, &config).unwrap();
        assert_eq!(results.len(), 3);
    }

    #[test]
    fn memories_to_prompt_conversion() {
        let scored = vec![ScoredMemory {
            id: 1,
            agent_role: "pm".into(),
            memory_type: "decision".into(),
            content: "REST over GraphQL".into(),
            importance: 0.9,
            similarity: 0.8,
            recency_score: 1.0,
            final_score: 0.9,
        }];

        let prompts = memories_to_prompt(&scored);
        assert_eq!(prompts.len(), 1);
        assert_eq!(prompts[0].memory_type, "decision");
        assert_eq!(prompts[0].content, "REST over GraphQL");
    }

    #[test]
    fn parse_days_since_valid_date() {
        let now = chrono::Utc::now();
        let yesterday = (now - chrono::Duration::hours(24)).format("%Y-%m-%d %H:%M:%S").to_string();
        let days = parse_days_since(&yesterday, now);
        assert!((days - 1.0).abs() < 0.1);
    }

    #[test]
    fn parse_days_since_invalid_returns_zero() {
        let now = chrono::Utc::now();
        let days = parse_days_since("not a date", now);
        assert!((days - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn empty_retrieval_returns_empty() {
        let conn = setup();
        let config = MemoryConfig::default();
        let results = retrieve_memories_text_only(&conn, &["pm"], 5, &config).unwrap();
        assert!(results.is_empty());
    }
}
