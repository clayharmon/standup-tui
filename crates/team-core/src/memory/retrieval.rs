use crate::{config::MemoryConfig, memory::types::ScoredMemory};

/// Calculate the hybrid retrieval score for a memory.
///
/// score = alpha * cosine + beta * recency + gamma * importance
pub fn hybrid_score(
    cosine_similarity: f64,
    days_since_access: f64,
    importance: f64,
    config: &MemoryConfig,
) -> f64 {
    let recency = 1.0 / (1.0 + days_since_access);
    importance.mul_add(
        config.importance_weight,
        cosine_similarity.mul_add(config.similarity_weight, recency * config.recency_weight),
    )
}

/// Calculate recency score from a days-since-access value.
pub fn recency_score(days_since_access: f64) -> f64 {
    1.0 / (1.0 + days_since_access)
}

/// Rank and select the top-k memories by hybrid score.
pub fn rank_memories(mut memories: Vec<ScoredMemory>, limit: usize) -> Vec<ScoredMemory> {
    memories.sort_by(|a, b| {
        b.final_score.partial_cmp(&a.final_score).unwrap_or(std::cmp::Ordering::Equal)
    });
    memories.truncate(limit);
    memories
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MemoryConfig;

    fn default_config() -> MemoryConfig {
        MemoryConfig::default()
    }

    #[test]
    fn hybrid_score_with_defaults() {
        let config = default_config();
        let score = hybrid_score(1.0, 0.0, 1.0, &config);
        assert!((score - 1.0).abs() < 1e-10);
    }

    #[test]
    fn hybrid_score_zero_similarity() {
        let config = default_config();
        let score = hybrid_score(0.0, 0.0, 0.0, &config);
        assert!((score - 0.2).abs() < 1e-10);
    }

    #[test]
    fn hybrid_score_old_memory_has_low_recency() {
        let config = default_config();
        let recent = hybrid_score(0.5, 0.0, 0.5, &config);
        let old = hybrid_score(0.5, 30.0, 0.5, &config);
        assert!(recent > old);
    }

    #[test]
    fn recency_score_just_accessed() {
        assert!((recency_score(0.0) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn recency_score_one_day_old() {
        assert!((recency_score(1.0) - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn recency_score_approaches_zero() {
        assert!(recency_score(1000.0) < 0.01);
    }

    #[test]
    fn rank_memories_sorts_by_score_descending() {
        let memories = vec![
            ScoredMemory {
                id: 1,
                agent_role: "pm".into(),
                memory_type: "decision".into(),
                content: "low".into(),
                importance: 0.5,
                similarity: 0.3,
                recency_score: 0.5,
                final_score: 0.3,
            },
            ScoredMemory {
                id: 2,
                agent_role: "pm".into(),
                memory_type: "decision".into(),
                content: "high".into(),
                importance: 0.9,
                similarity: 0.9,
                recency_score: 0.9,
                final_score: 0.9,
            },
            ScoredMemory {
                id: 3,
                agent_role: "pm".into(),
                memory_type: "insight".into(),
                content: "mid".into(),
                importance: 0.7,
                similarity: 0.6,
                recency_score: 0.7,
                final_score: 0.6,
            },
        ];

        let ranked = rank_memories(memories, 2);
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].id, 2);
        assert_eq!(ranked[1].id, 3);
    }

    #[test]
    fn rank_memories_truncates() {
        let memories: Vec<ScoredMemory> = (0..10)
            .map(|i: i32| ScoredMemory {
                id: i64::from(i),
                agent_role: "pm".into(),
                memory_type: "decision".into(),
                content: format!("mem {i}"),
                importance: 0.5,
                similarity: 0.5,
                recency_score: 0.5,
                final_score: f64::from(i) / 10.0,
            })
            .collect();

        let ranked = rank_memories(memories, 3);
        assert_eq!(ranked.len(), 3);
    }

    #[test]
    fn hybrid_score_never_nan() {
        let config = default_config();
        let score = hybrid_score(0.0, 0.0, 0.0, &config);
        assert!(!score.is_nan());
        assert!(!score.is_infinite());
    }
}
