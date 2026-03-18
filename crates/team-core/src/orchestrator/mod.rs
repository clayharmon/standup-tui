pub mod actions;
pub mod drafting;
pub mod invoke;
pub mod routing;
pub mod steering;
pub mod stream;

use serde::{Deserialize, Serialize};

use crate::agents::AgentRole;

/// The PM's routing decision for who should respond to a message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingDecision {
    pub speakers: Vec<String>,
    pub order: SpeakingOrder,
    pub pm_commentary: Option<String>,
}

/// Whether selected agents respond in parallel or sequentially.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeakingOrder {
    #[default]
    Parallel,
    Sequential,
}

impl RoutingDecision {
    /// Parse agent role strings into `AgentRole` values, skipping invalid ones.
    pub fn speaker_roles(&self) -> Vec<AgentRole> {
        self.speakers.iter().filter_map(|s| AgentRole::from_db_key(s)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routing_decision_parses_speakers() {
        let decision = RoutingDecision {
            speakers: vec!["architect".into(), "ux".into(), "invalid".into()],
            order: SpeakingOrder::Parallel,
            pm_commentary: None,
        };

        let roles = decision.speaker_roles();
        assert_eq!(roles.len(), 2);
        assert_eq!(roles[0], AgentRole::Architect);
        assert_eq!(roles[1], AgentRole::Ux);
    }

    #[test]
    fn routing_decision_serde_roundtrip() {
        let decision = RoutingDecision {
            speakers: vec!["pm".into(), "architect".into()],
            order: SpeakingOrder::Sequential,
            pm_commentary: Some("Let's hear from the architect first.".into()),
        };

        let json = serde_json::to_string(&decision).unwrap();
        let parsed: RoutingDecision = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.speakers.len(), 2);
        assert_eq!(parsed.order, SpeakingOrder::Sequential);
        assert!(parsed.pm_commentary.is_some());
    }

    #[test]
    fn empty_speakers_list() {
        let decision = RoutingDecision {
            speakers: vec![],
            order: SpeakingOrder::Parallel,
            pm_commentary: None,
        };
        assert!(decision.speaker_roles().is_empty());
    }
}
