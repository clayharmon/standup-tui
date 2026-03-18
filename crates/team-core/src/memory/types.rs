use serde::{Deserialize, Serialize};

/// Types of memories that agents can store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryType {
    Decision,
    Preference,
    Context,
    Summary,
    Insight,
}

impl MemoryType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Decision => "decision",
            Self::Preference => "preference",
            Self::Context => "context",
            Self::Summary => "summary",
            Self::Insight => "insight",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "decision" => Some(Self::Decision),
            "preference" => Some(Self::Preference),
            "context" => Some(Self::Context),
            "summary" => Some(Self::Summary),
            "insight" => Some(Self::Insight),
            _ => None,
        }
    }
}

/// A memory entry retrieved from the database, scored for relevance.
#[derive(Debug, Clone)]
pub struct ScoredMemory {
    pub id: i64,
    pub agent_role: String,
    pub memory_type: String,
    pub content: String,
    pub importance: f64,
    pub similarity: f64,
    pub recency_score: f64,
    pub final_score: f64,
}

/// A request to search for relevant memories.
#[derive(Debug, Clone)]
pub struct MemoryQuery {
    pub query_text: String,
    pub agent_roles: Vec<String>,
    pub limit: usize,
}

/// Parameters for creating a new memory.
#[derive(Debug, Clone)]
pub struct NewMemoryParams {
    pub agent_role: String,
    pub session_id: Option<String>,
    pub memory_type: MemoryType,
    pub content: String,
    pub importance: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_type_roundtrip() {
        let types = [
            MemoryType::Decision,
            MemoryType::Preference,
            MemoryType::Context,
            MemoryType::Summary,
            MemoryType::Insight,
        ];
        for t in types {
            let s = t.as_str();
            let parsed = MemoryType::parse(s).unwrap();
            assert_eq!(parsed, t);
        }
    }

    #[test]
    fn memory_type_unknown_returns_none() {
        assert!(MemoryType::parse("unknown").is_none());
    }

    #[test]
    fn serde_roundtrip() {
        for t in [
            MemoryType::Decision,
            MemoryType::Preference,
            MemoryType::Context,
            MemoryType::Summary,
            MemoryType::Insight,
        ] {
            let json = serde_json::to_string(&t).unwrap();
            let parsed: MemoryType = serde_json::from_str(&json).unwrap();
            assert_eq!(parsed, t);
        }
    }
}
