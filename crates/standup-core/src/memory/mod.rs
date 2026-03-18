pub mod extraction;
pub mod retrieval;
pub mod types;

use std::collections::HashSet;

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
    let mem = standup_db::memories::NewMemory {
        agent_role: &params.agent_role,
        session_id: params.session_id.as_deref(),
        memory_type: params.memory_type.as_str(),
        content: &params.content,
        importance: params.importance,
    };
    standup_db::memories::insert(conn, &mem).context("storing memory")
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
    let raw_memories = standup_db::memories::get_recent_by_agent(conn, agent_roles, fetch_limit)
        .context("fetching memories for scoring")?;

    let now = chrono::Utc::now();
    let scored: Vec<ScoredMemory> = raw_memories
        .into_iter()
        .map(|m| {
            // Update access tracking so recency scoring stays fresh
            let _ = standup_db::memories::update_access(conn, m.id);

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

/// Retrieve and score memories using vector similarity search.
///
/// Takes a pre-computed query embedding and uses KNN search to find semantically
/// similar memories. Falls back to text-only retrieval if no vectors exist.
/// Results from both paths are deduplicated and ranked by hybrid score.
pub fn retrieve_memories_semantic(
    conn: &Connection,
    query_embedding: &[f32],
    agent_roles: &[&str],
    limit: usize,
    config: &MemoryConfig,
) -> anyhow::Result<Vec<ScoredMemory>> {
    #[allow(clippy::cast_possible_truncation)]
    let fetch_limit = (limit * 3).min(50) as u32;
    let knn_results = standup_db::memories::search_similar(conn, query_embedding, fetch_limit)
        .context("vector search")?;

    if knn_results.is_empty() {
        return retrieve_memories_text_only(conn, agent_roles, limit, config);
    }

    let now = chrono::Utc::now();
    let role_set: HashSet<&str> = agent_roles.iter().copied().collect();

    let mut scored = Vec::new();
    for (memory_id, distance) in &knn_results {
        let Some(mem) = standup_db::memories::get(conn, *memory_id)? else {
            continue;
        };

        if !role_set.contains(mem.agent_role.as_str()) {
            continue;
        }

        // Update access tracking so recency scoring stays fresh
        let _ = standup_db::memories::update_access(conn, *memory_id);

        let days_since = parse_days_since(&mem.last_accessed_at, now);
        let similarity = distance_to_similarity(*distance);
        let score = hybrid_score(similarity, days_since, mem.importance, config);

        scored.push(ScoredMemory {
            id: mem.id,
            agent_role: mem.agent_role,
            memory_type: mem.memory_type,
            content: mem.content,
            importance: mem.importance,
            similarity,
            recency_score: recency_score(days_since),
            final_score: score,
        });
    }

    // Supplement with text-only results if vector search had too few matches
    if scored.len() < limit {
        let text_results = retrieve_memories_text_only(conn, agent_roles, limit, config)?;
        let existing_ids: HashSet<i64> = scored.iter().map(|m| m.id).collect();
        for m in text_results {
            if !existing_ids.contains(&m.id) {
                scored.push(m);
            }
        }
    }

    Ok(rank_memories(scored, limit))
}

/// Convert L2 distance to a similarity score in [0, 1].
///
/// Uses reciprocal mapping: `1 / (1 + distance)`. Returns 1.0 for identical
/// vectors (distance 0) and approaches 0 for distant vectors.
fn distance_to_similarity(distance: f64) -> f64 {
    1.0 / (1.0 + distance)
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
        let conn = standup_db::open_in_memory().unwrap();
        standup_db::sessions::create(&conn, "s1", "test").unwrap();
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

    #[test]
    fn text_only_retrieval_updates_access_count() {
        let conn = setup();
        let config = MemoryConfig::default();

        let id = store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "pm".into(),
                session_id: Some("s1".into()),
                memory_type: MemoryType::Decision,
                content: "We chose REST".into(),
                importance: 0.9,
            },
        )
        .unwrap();

        // Before retrieval: access_count should be 0
        let mem = standup_db::memories::get(&conn, id).unwrap().unwrap();
        assert_eq!(mem.access_count, 0);

        // Retrieve memories — should bump access_count
        retrieve_memories_text_only(&conn, &["pm"], 5, &config).unwrap();

        let mem = standup_db::memories::get(&conn, id).unwrap().unwrap();
        assert_eq!(mem.access_count, 1);
    }

    #[test]
    fn semantic_retrieval_updates_access_count() {
        let conn = setup();
        let config = MemoryConfig::default();

        let id = store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "pm".into(),
                session_id: Some("s1".into()),
                memory_type: MemoryType::Decision,
                content: "REST API chosen".into(),
                importance: 0.9,
            },
        )
        .unwrap();

        let emb = vec![1.0f32; 384];
        standup_db::memories::insert_embedding(&conn, id, &emb).unwrap();

        // Before retrieval
        let mem = standup_db::memories::get(&conn, id).unwrap().unwrap();
        assert_eq!(mem.access_count, 0);

        // Retrieve via semantic search — access count increases
        // (may be > 1 if text-only supplement also touches the same memory)
        retrieve_memories_semantic(&conn, &emb, &["pm"], 5, &config).unwrap();

        let mem = standup_db::memories::get(&conn, id).unwrap().unwrap();
        assert!(mem.access_count >= 1, "access_count should increase after retrieval");
    }

    #[test]
    fn distance_to_similarity_zero_is_one() {
        assert!((distance_to_similarity(0.0) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn distance_to_similarity_monotonically_decreasing() {
        let s1 = distance_to_similarity(0.5);
        let s2 = distance_to_similarity(1.0);
        let s3 = distance_to_similarity(2.0);
        assert!(s1 > s2);
        assert!(s2 > s3);
        assert!(s3 > 0.0);
    }

    #[test]
    fn semantic_retrieval_falls_back_when_no_vectors() {
        let conn = setup();
        let config = MemoryConfig::default();

        store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "pm".into(),
                session_id: Some("s1".into()),
                memory_type: MemoryType::Decision,
                content: "We chose REST".into(),
                importance: 0.9,
            },
        )
        .unwrap();

        // No embeddings stored — should fall back to text-only
        let query = vec![0.0f32; 384];
        let results = retrieve_memories_semantic(&conn, &query, &["pm"], 5, &config).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].content, "We chose REST");
    }

    #[test]
    fn semantic_retrieval_uses_vectors() {
        let conn = setup();
        let config = MemoryConfig::default();

        let id1 = store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "pm".into(),
                session_id: Some("s1".into()),
                memory_type: MemoryType::Decision,
                content: "REST API chosen".into(),
                importance: 0.9,
            },
        )
        .unwrap();

        let id2 = store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "pm".into(),
                session_id: Some("s1".into()),
                memory_type: MemoryType::Context,
                content: "Database is Postgres".into(),
                importance: 0.5,
            },
        )
        .unwrap();

        // Store embeddings: id1 → [1,0,...], id2 → [0,1,...]
        let mut emb1 = vec![0.0f32; 384];
        emb1[0] = 1.0;
        let mut emb2 = vec![0.0f32; 384];
        emb2[1] = 1.0;
        standup_db::memories::insert_embedding(&conn, id1, &emb1).unwrap();
        standup_db::memories::insert_embedding(&conn, id2, &emb2).unwrap();

        // Query close to emb1
        let mut query = vec![0.0f32; 384];
        query[0] = 0.9;
        query[1] = 0.1;

        let results = retrieve_memories_semantic(&conn, &query, &["pm"], 2, &config).unwrap();
        assert_eq!(results.len(), 2);
        // First result should be the one closest to the query vector
        assert_eq!(results[0].content, "REST API chosen");
        // Semantic result should have real similarity, not the 0.5 default
        assert!(results[0].similarity > 0.5);
    }

    #[test]
    fn semantic_retrieval_filters_by_agent_role() {
        let conn = setup();
        let config = MemoryConfig::default();

        let id1 = store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "pm".into(),
                session_id: Some("s1".into()),
                memory_type: MemoryType::Decision,
                content: "PM memory".into(),
                importance: 0.8,
            },
        )
        .unwrap();

        let id2 = store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "architect".into(),
                session_id: Some("s1".into()),
                memory_type: MemoryType::Decision,
                content: "Architect memory".into(),
                importance: 0.8,
            },
        )
        .unwrap();

        let emb = vec![1.0f32; 384];
        standup_db::memories::insert_embedding(&conn, id1, &emb).unwrap();
        standup_db::memories::insert_embedding(&conn, id2, &emb).unwrap();

        let results = retrieve_memories_semantic(&conn, &emb, &["pm"], 10, &config).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].content, "PM memory");
    }

    #[test]
    fn semantic_retrieval_supplements_with_text_only() {
        let conn = setup();
        let config = MemoryConfig::default();

        // Store 3 memories but only embed 1
        let id1 = store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "pm".into(),
                session_id: Some("s1".into()),
                memory_type: MemoryType::Decision,
                content: "Embedded memory".into(),
                importance: 0.9,
            },
        )
        .unwrap();

        store_memory(
            &conn,
            &NewMemoryParams {
                agent_role: "pm".into(),
                session_id: Some("s1".into()),
                memory_type: MemoryType::Context,
                content: "Unembedded memory".into(),
                importance: 0.7,
            },
        )
        .unwrap();

        let emb = vec![1.0f32; 384];
        standup_db::memories::insert_embedding(&conn, id1, &emb).unwrap();

        // Request more than what KNN can return for this role
        let results = retrieve_memories_semantic(&conn, &emb, &["pm"], 5, &config).unwrap();
        // Should get both: the embedded one via KNN + the unembedded one via text-only supplement
        assert_eq!(results.len(), 2);
    }
}
