use serde::{Deserialize, Serialize};

use super::{SpeakingOrder, routing::extract_json};
use crate::agents::AgentRole;

/// A work item specification for the PM to create.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkItemSpec {
    pub title: String,
    pub description: String,
}

/// The PM's autonomous action decision during a heartbeat cycle.
///
/// During autopilot mode, the PM evaluates the full session state and decides
/// what action to take next: discuss, draft artifacts, approve, or ask the user.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PmAction {
    /// Route discussion to specific team members.
    Discuss {
        speakers: Vec<String>,
        #[serde(default)]
        order: SpeakingOrder,
        topic: String,
        #[serde(default)]
        pm_commentary: Option<String>,
    },
    /// Assign an agent to draft a formal artifact.
    DraftArtifact {
        assigned_to: String,
        artifact_type: String,
        #[serde(default)]
        work_item_id: Option<i64>,
        guidance: String,
    },
    /// Assign an agent to revise an existing artifact based on feedback.
    ReviseArtifact {
        assigned_to: String,
        artifact_type: String,
        #[serde(default)]
        work_item_id: Option<i64>,
        feedback: String,
    },
    /// Approve the current artifact and advance the work item's phase.
    ApproveAndAdvance {
        #[serde(default)]
        work_item_id: Option<i64>,
        #[serde(default)]
        pm_commentary: Option<String>,
    },
    /// Break down an artifact into child work items.
    CreateWorkItems {
        #[serde(default)]
        parent_work_item_id: Option<i64>,
        items: Vec<WorkItemSpec>,
    },
    /// Set the starting phase for this session (skip early phases).
    /// Only valid on the first heartbeat when no artifacts or discussion exist.
    SetStartingPhase { phase: String, reasoning: String },
    /// Pause autopilot and ask the user a question.
    AskUser { question: String },
    /// All work for this session is complete.
    SessionComplete { summary: String },
}

impl PmAction {
    /// Parse agent role strings into `AgentRole` values for Discuss actions.
    pub fn speaker_roles(&self) -> Vec<AgentRole> {
        match self {
            Self::Discuss { speakers, .. } => {
                speakers.iter().filter_map(|s| AgentRole::from_db_key(s)).collect()
            }
            _ => vec![],
        }
    }
}

/// Parse a PM action from the PM's JSON response.
///
/// Falls back to a Discuss action with PM+Architect on parse failure.
pub fn parse_pm_action(response: &str) -> PmAction {
    let json_str = extract_json(response);
    match serde_json::from_str::<PmAction>(json_str) {
        Ok(action) => action,
        Err(e) => {
            tracing::warn!("Failed to parse PM action, falling back to Discuss: {e}");
            PmAction::Discuss {
                speakers: vec!["pm".into(), "architect".into()],
                order: SpeakingOrder::Sequential,
                topic: "Continue the discussion".into(),
                pm_commentary: Some(response.to_string()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_discuss_action() {
        let json = r#"{"action": "discuss", "speakers": ["architect", "ux"], "order": "parallel", "topic": "API design"}"#;
        let action = parse_pm_action(json);
        assert!(matches!(action, PmAction::Discuss { .. }));
        if let PmAction::Discuss { speakers, topic, .. } = action {
            assert_eq!(speakers, vec!["architect", "ux"]);
            assert_eq!(topic, "API design");
        }
    }

    #[test]
    fn parse_draft_artifact_action() {
        let json = r#"{"action": "draft_artifact", "assigned_to": "pm", "artifact_type": "prd", "guidance": "Focus on auth"}"#;
        let action = parse_pm_action(json);
        assert!(matches!(action, PmAction::DraftArtifact { .. }));
        if let PmAction::DraftArtifact { assigned_to, artifact_type, work_item_id, .. } = action {
            assert_eq!(assigned_to, "pm");
            assert_eq!(artifact_type, "prd");
            assert!(work_item_id.is_none());
        }
    }

    #[test]
    fn parse_draft_artifact_with_work_item() {
        let json = r#"{"action": "draft_artifact", "assigned_to": "architect", "artifact_type": "rfc", "work_item_id": 42, "guidance": "Design the API"}"#;
        let action = parse_pm_action(json);
        if let PmAction::DraftArtifact { work_item_id, .. } = action {
            assert_eq!(work_item_id, Some(42));
        } else {
            panic!("expected DraftArtifact");
        }
    }

    #[test]
    fn parse_revise_artifact_action() {
        let json = r#"{"action": "revise_artifact", "assigned_to": "pm", "artifact_type": "prd", "feedback": "Add non-goals section"}"#;
        let action = parse_pm_action(json);
        assert!(matches!(action, PmAction::ReviseArtifact { .. }));
    }

    #[test]
    fn parse_approve_and_advance() {
        let json = r#"{"action": "approve_and_advance", "work_item_id": 5, "pm_commentary": "Looks good"}"#;
        let action = parse_pm_action(json);
        if let PmAction::ApproveAndAdvance { work_item_id, pm_commentary } = action {
            assert_eq!(work_item_id, Some(5));
            assert_eq!(pm_commentary.as_deref(), Some("Looks good"));
        } else {
            panic!("expected ApproveAndAdvance");
        }
    }

    #[test]
    fn parse_create_work_items() {
        let json = r#"{"action": "create_work_items", "parent_work_item_id": null, "items": [{"title": "Auth", "description": "User login"}, {"title": "API", "description": "REST endpoints"}]}"#;
        let action = parse_pm_action(json);
        if let PmAction::CreateWorkItems { parent_work_item_id, items } = action {
            assert!(parent_work_item_id.is_none());
            assert_eq!(items.len(), 2);
            assert_eq!(items[0].title, "Auth");
        } else {
            panic!("expected CreateWorkItems");
        }
    }

    #[test]
    fn parse_set_starting_phase() {
        let json = r#"{"action": "set_starting_phase", "phase": "rfc", "reasoning": "Well-defined feature"}"#;
        let action = parse_pm_action(json);
        if let PmAction::SetStartingPhase { phase, reasoning } = action {
            assert_eq!(phase, "rfc");
            assert_eq!(reasoning, "Well-defined feature");
        } else {
            panic!("expected SetStartingPhase");
        }
    }

    #[test]
    fn parse_set_starting_phase_user_stories() {
        let json = r#"{"action": "set_starting_phase", "phase": "user_stories", "reasoning": "Simple task"}"#;
        let action = parse_pm_action(json);
        if let PmAction::SetStartingPhase { phase, .. } = action {
            assert_eq!(phase, "user_stories");
        } else {
            panic!("expected SetStartingPhase");
        }
    }

    #[test]
    fn serde_roundtrip_set_starting_phase() {
        let action =
            PmAction::SetStartingPhase { phase: "rfc".into(), reasoning: "Clear scope".into() };
        let json = serde_json::to_string(&action).unwrap();
        let parsed: PmAction = serde_json::from_str(&json).unwrap();
        assert!(matches!(parsed, PmAction::SetStartingPhase { .. }));
    }

    #[test]
    fn parse_set_starting_phase_with_code_block() {
        let response = "Based on my analysis:\n```json\n{\"action\": \"set_starting_phase\", \"phase\": \"user_stories\", \"reasoning\": \"Simple task\"}\n```\nLet's begin.";
        let action = parse_pm_action(response);
        if let PmAction::SetStartingPhase { phase, reasoning } = action {
            assert_eq!(phase, "user_stories");
            assert_eq!(reasoning, "Simple task");
        } else {
            panic!("expected SetStartingPhase, got {action:?}");
        }
    }

    #[test]
    fn parse_set_starting_phase_discovery_noop() {
        let json = r#"{"action": "set_starting_phase", "phase": "discovery", "reasoning": "Complex problem needs full analysis"}"#;
        let action = parse_pm_action(json);
        if let PmAction::SetStartingPhase { phase, reasoning } = action {
            assert_eq!(phase, "discovery");
            assert!(reasoning.contains("Complex"));
        } else {
            panic!("expected SetStartingPhase");
        }
    }

    #[test]
    fn parse_ask_user() {
        let json = r#"{"action": "ask_user", "question": "What auth provider should we use?"}"#;
        let action = parse_pm_action(json);
        if let PmAction::AskUser { question } = action {
            assert_eq!(question, "What auth provider should we use?");
        } else {
            panic!("expected AskUser");
        }
    }

    #[test]
    fn parse_session_complete() {
        let json = r#"{"action": "session_complete", "summary": "All plans done"}"#;
        let action = parse_pm_action(json);
        assert!(matches!(action, PmAction::SessionComplete { .. }));
    }

    #[test]
    fn parse_with_code_block() {
        let response = "```json\n{\"action\": \"ask_user\", \"question\": \"Confirm scope?\"}\n```";
        let action = parse_pm_action(response);
        assert!(matches!(action, PmAction::AskUser { .. }));
    }

    #[test]
    fn parse_with_surrounding_text() {
        let response = r#"Based on the discussion, here's my decision:
{"action": "discuss", "speakers": ["architect"], "topic": "Security model"}
Let me know if you disagree."#;
        let action = parse_pm_action(response);
        assert!(matches!(action, PmAction::Discuss { .. }));
    }

    #[test]
    fn parse_invalid_falls_back_to_discuss() {
        let action = parse_pm_action("This is not valid JSON at all");
        if let PmAction::Discuss { speakers, pm_commentary, .. } = action {
            assert!(speakers.contains(&"pm".to_string()));
            assert!(speakers.contains(&"architect".to_string()));
            assert!(pm_commentary.is_some());
        } else {
            panic!("expected fallback Discuss");
        }
    }

    #[test]
    fn serde_roundtrip_discuss() {
        let action = PmAction::Discuss {
            speakers: vec!["pm".into()],
            order: SpeakingOrder::Sequential,
            topic: "test".into(),
            pm_commentary: None,
        };
        let json = serde_json::to_string(&action).unwrap();
        let parsed: PmAction = serde_json::from_str(&json).unwrap();
        assert!(matches!(parsed, PmAction::Discuss { .. }));
    }

    #[test]
    fn serde_roundtrip_session_complete() {
        let action = PmAction::SessionComplete { summary: "Done".into() };
        let json = serde_json::to_string(&action).unwrap();
        let parsed: PmAction = serde_json::from_str(&json).unwrap();
        assert!(matches!(parsed, PmAction::SessionComplete { .. }));
    }

    #[test]
    fn speaker_roles_for_discuss() {
        let action = PmAction::Discuss {
            speakers: vec!["architect".into(), "invalid".into(), "ux".into()],
            order: SpeakingOrder::Parallel,
            topic: "test".into(),
            pm_commentary: None,
        };
        let roles = action.speaker_roles();
        assert_eq!(roles.len(), 2);
        assert_eq!(roles[0], AgentRole::Architect);
        assert_eq!(roles[1], AgentRole::Ux);
    }

    #[test]
    fn speaker_roles_for_non_discuss() {
        let action = PmAction::AskUser { question: "hi".into() };
        assert!(action.speaker_roles().is_empty());
    }

    #[test]
    fn default_order_is_parallel() {
        let json = r#"{"action": "discuss", "speakers": ["pm"], "topic": "test"}"#;
        let action = parse_pm_action(json);
        if let PmAction::Discuss { order, .. } = action {
            assert_eq!(order, SpeakingOrder::Parallel);
        } else {
            panic!("expected Discuss");
        }
    }
}
