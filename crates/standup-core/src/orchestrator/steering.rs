use askama::Template;

use super::routing::RecentMessage;

#[derive(Template)]
#[template(path = "orchestrator/steering_prompt.txt")]
struct SteeringPrompt<'a> {
    session_goal: &'a str,
    work_item_summary: &'a str,
    artifact_summary: &'a str,
    recent_messages: &'a [RecentMessage],
    user_interjection: Option<&'a str>,
    discussion_count: u32,
    can_set_starting_phase: bool,
}

/// Build the steering prompt for the PM to decide the next autonomous action.
pub fn build_steering_prompt(
    session_goal: &str,
    work_item_summary: &str,
    artifact_summary: &str,
    recent_messages: &[RecentMessage],
    user_interjection: Option<&str>,
    discussion_count: u32,
    can_set_starting_phase: bool,
) -> anyhow::Result<String> {
    let prompt = SteeringPrompt {
        session_goal,
        work_item_summary,
        artifact_summary,
        recent_messages,
        user_interjection,
        discussion_count,
        can_set_starting_phase,
    };
    prompt.render().map_err(|e| anyhow::anyhow!("rendering steering prompt: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_with_empty_state() {
        let prompt = build_steering_prompt(
            "Build an auth system",
            "No work items yet.",
            "",
            &[],
            None,
            0,
            false,
        )
        .unwrap();
        assert!(prompt.contains("Build an auth system"));
        assert!(prompt.contains("No work items yet"));
        assert!(prompt.contains("No artifacts"));
    }

    #[test]
    fn renders_with_messages() {
        let messages = vec![
            RecentMessage { role: "user".into(), content: "Let's build auth".into() },
            RecentMessage { role: "pm".into(), content: "Great idea".into() },
        ];
        let prompt = build_steering_prompt(
            "Build auth",
            "[ ] Auth feature",
            "PRD v1 (draft)",
            &messages,
            None,
            3,
            false,
        )
        .unwrap();
        assert!(prompt.contains("[user]: Let's build auth"));
        assert!(prompt.contains("[pm]: Great idea"));
        assert!(prompt.contains("PRD v1 (draft)"));
    }

    #[test]
    fn renders_with_user_interjection() {
        let prompt = build_steering_prompt(
            "Goal",
            "work items",
            "artifacts",
            &[],
            Some("Actually, focus on the API first"),
            0,
            false,
        )
        .unwrap();
        assert!(prompt.contains("USER MESSAGE"));
        assert!(prompt.contains("Actually, focus on the API first"));
    }

    #[test]
    fn renders_without_user_interjection() {
        let prompt = build_steering_prompt("Goal", "items", "arts", &[], None, 0, false).unwrap();
        assert!(!prompt.contains("USER MESSAGE"));
    }

    #[test]
    fn contains_action_instructions() {
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 0, false).unwrap();
        assert!(prompt.contains("discuss"));
        assert!(prompt.contains("draft_artifact"));
        assert!(prompt.contains("approve_and_advance"));
        assert!(prompt.contains("create_work_items"));
        assert!(prompt.contains("ask_user"));
        assert!(prompt.contains("session_complete"));
    }

    #[test]
    fn low_discussion_count_shows_warning() {
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 2, false).unwrap();
        assert!(prompt.contains("2 team discussion messages"));
        assert!(prompt.contains("hasn't discussed enough"));
    }

    #[test]
    fn high_discussion_count_no_warning() {
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 6, false).unwrap();
        assert!(prompt.contains("6 team discussion messages"));
        assert!(!prompt.contains("hasn't discussed enough"));
    }

    #[test]
    fn contains_artifact_hierarchy() {
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 0, false).unwrap();
        assert!(prompt.contains("Artifact Hierarchy"));
        assert!(prompt.contains("PRD"));
        assert!(prompt.contains("RFCs"));
        assert!(prompt.contains("User Stories"));
        assert!(prompt.contains("Impl Plans"));
    }

    #[test]
    fn renders_with_set_starting_phase_when_true() {
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 0, true).unwrap();
        assert!(prompt.contains("set_starting_phase"));
        // Should include the complexity heuristics
        assert!(prompt.contains("discovery"));
        assert!(prompt.contains("user_stories"));
        assert!(prompt.contains("NEVER"));
        assert!(prompt.contains("impl_plan"));
        assert!(prompt.contains("Honor explicit requests"));
    }

    #[test]
    fn renders_without_set_starting_phase_when_false() {
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 0, false).unwrap();
        assert!(!prompt.contains("set_starting_phase"));
        // The skip heuristics should NOT appear
        assert!(!prompt.contains("Honor explicit requests"));
    }

    #[test]
    fn set_starting_phase_section_has_valid_json_example() {
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 0, true).unwrap();
        // The prompt should contain a parseable JSON example for set_starting_phase
        assert!(prompt.contains(r#""action": "set_starting_phase""#));
        assert!(prompt.contains(r#""phase": "rfc""#));
        assert!(prompt.contains(r#""reasoning""#));
    }

    #[test]
    fn all_actions_present_regardless_of_starting_phase_flag() {
        // With flag true, all normal actions should still be present
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 0, true).unwrap();
        assert!(prompt.contains("discuss"));
        assert!(prompt.contains("draft_artifact"));
        assert!(prompt.contains("approve_and_advance"));
        assert!(prompt.contains("create_work_items"));
        assert!(prompt.contains("ask_user"));
        assert!(prompt.contains("session_complete"));
    }
}
