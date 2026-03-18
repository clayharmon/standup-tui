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
}

/// Build the steering prompt for the PM to decide the next autonomous action.
pub fn build_steering_prompt(
    session_goal: &str,
    work_item_summary: &str,
    artifact_summary: &str,
    recent_messages: &[RecentMessage],
    user_interjection: Option<&str>,
    discussion_count: u32,
) -> anyhow::Result<String> {
    let prompt = SteeringPrompt {
        session_goal,
        work_item_summary,
        artifact_summary,
        recent_messages,
        user_interjection,
        discussion_count,
    };
    prompt.render().map_err(|e| anyhow::anyhow!("rendering steering prompt: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_with_empty_state() {
        let prompt =
            build_steering_prompt("Build an auth system", "No work items yet.", "", &[], None, 0)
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
        )
        .unwrap();
        assert!(prompt.contains("USER MESSAGE"));
        assert!(prompt.contains("Actually, focus on the API first"));
    }

    #[test]
    fn renders_without_user_interjection() {
        let prompt = build_steering_prompt("Goal", "items", "arts", &[], None, 0).unwrap();
        assert!(!prompt.contains("USER MESSAGE"));
    }

    #[test]
    fn contains_action_instructions() {
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 0).unwrap();
        assert!(prompt.contains("discuss"));
        assert!(prompt.contains("draft_artifact"));
        assert!(prompt.contains("approve_and_advance"));
        assert!(prompt.contains("create_work_items"));
        assert!(prompt.contains("ask_user"));
        assert!(prompt.contains("session_complete"));
    }

    #[test]
    fn low_discussion_count_shows_warning() {
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 2).unwrap();
        assert!(prompt.contains("2 team discussion messages"));
        assert!(prompt.contains("hasn't discussed enough"));
    }

    #[test]
    fn high_discussion_count_no_warning() {
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 6).unwrap();
        assert!(prompt.contains("6 team discussion messages"));
        assert!(!prompt.contains("hasn't discussed enough"));
    }

    #[test]
    fn contains_artifact_hierarchy() {
        let prompt = build_steering_prompt("Goal", "", "", &[], None, 0).unwrap();
        assert!(prompt.contains("Artifact Hierarchy"));
        assert!(prompt.contains("PRD"));
        assert!(prompt.contains("RFCs"));
        assert!(prompt.contains("User Stories"));
        assert!(prompt.contains("Impl Plans"));
    }
}
