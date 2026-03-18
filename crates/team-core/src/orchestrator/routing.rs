use askama::Template;

use crate::{agents::AgentRole, orchestrator::RoutingDecision};

/// A recent message for context in the routing prompt.
#[derive(Debug, Clone)]
pub struct RecentMessage {
    pub role: String,
    pub content: String,
}

#[derive(Template)]
#[template(path = "orchestrator/routing_prompt.txt")]
struct RoutingPrompt<'a> {
    phase: &'a str,
    recent_messages: &'a [RecentMessage],
    user_message: &'a str,
    forced_speakers: &'a [String],
}

/// Build the routing prompt for the PM to decide who speaks.
pub fn build_routing_prompt(
    phase: &str,
    recent_messages: &[RecentMessage],
    user_message: &str,
    forced_speakers: &[String],
) -> anyhow::Result<String> {
    let prompt = RoutingPrompt { phase, recent_messages, user_message, forced_speakers };
    prompt.render().map_err(|e| anyhow::anyhow!("rendering routing prompt: {e}"))
}

/// Parse a routing decision from the PM's JSON response.
///
/// Attempts to extract JSON from the response text, handling cases where
/// the PM wraps the JSON in markdown code blocks.
pub fn parse_routing_response(response: &str) -> anyhow::Result<RoutingDecision> {
    let json_str = extract_json(response);
    serde_json::from_str(json_str)
        .map_err(|e| anyhow::anyhow!("parsing routing decision: {e}\nResponse: {response}"))
}

/// Merge forced speakers (from @ mentions) into the routing decision.
pub fn merge_forced_speakers(decision: &mut RoutingDecision, forced: &[AgentRole]) {
    for role in forced {
        let key = role.db_key().to_string();
        if !decision.speakers.contains(&key) {
            decision.speakers.push(key);
        }
    }
}

/// Extract JSON from a response that might be wrapped in markdown code blocks.
pub fn extract_json(text: &str) -> &str {
    let trimmed = text.trim();

    // Try to find JSON within code blocks
    if let Some(start) = trimmed.find("```json") {
        let after_marker = &trimmed[start + 7..];
        if let Some(end) = after_marker.find("```") {
            return after_marker[..end].trim();
        }
    }

    if let Some(start) = trimmed.find("```") {
        let after_marker = &trimmed[start + 3..];
        if let Some(end) = after_marker.find("```") {
            return after_marker[..end].trim();
        }
    }

    // Try to find raw JSON object
    if let Some(start) = trimmed.find('{') {
        if let Some(end) = trimmed.rfind('}') {
            return &trimmed[start..=end];
        }
    }

    trimmed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_routing_prompt_renders() {
        let messages =
            vec![RecentMessage { role: "user".into(), content: "Let's build an API".into() }];

        let prompt =
            build_routing_prompt("discovery", &messages, "What do you think?", &[]).unwrap();
        assert!(prompt.contains("discovery"));
        assert!(prompt.contains("What do you think?"));
        assert!(prompt.contains("Let's build an API"));
    }

    #[test]
    fn build_routing_prompt_with_forced_speakers() {
        let prompt =
            build_routing_prompt("rfc", &[], "test", &["architect".into(), "ux".into()]).unwrap();
        assert!(prompt.contains("architect"));
        assert!(prompt.contains("Forced Speakers"));
    }

    #[test]
    fn parse_routing_response_raw_json() {
        let response =
            r#"{"speakers": ["architect", "ux"], "order": "parallel", "pm_commentary": null}"#;
        let decision = parse_routing_response(response).unwrap();
        assert_eq!(decision.speakers, vec!["architect", "ux"]);
    }

    #[test]
    fn parse_routing_response_with_code_block() {
        let response = r#"
```json
{"speakers": ["pm", "senior_dev"], "order": "sequential", "pm_commentary": "Good question."}
```
"#;
        let decision = parse_routing_response(response).unwrap();
        assert_eq!(decision.speakers, vec!["pm", "senior_dev"]);
    }

    #[test]
    fn parse_routing_response_with_surrounding_text() {
        let response = r#"Here's my decision:
{"speakers": ["architect"], "order": "parallel", "pm_commentary": null}
That should work."#;
        let decision = parse_routing_response(response).unwrap();
        assert_eq!(decision.speakers, vec!["architect"]);
    }

    #[test]
    fn merge_forced_speakers_adds_missing() {
        let mut decision = RoutingDecision {
            speakers: vec!["pm".into()],
            order: crate::orchestrator::SpeakingOrder::Parallel,
            pm_commentary: None,
        };

        merge_forced_speakers(&mut decision, &[AgentRole::Architect, AgentRole::Pm]);
        assert_eq!(decision.speakers.len(), 2);
        assert!(decision.speakers.contains(&"architect".to_string()));
    }

    #[test]
    fn extract_json_raw() {
        assert_eq!(extract_json(r#"{"key": "value"}"#), r#"{"key": "value"}"#);
    }

    #[test]
    fn extract_json_code_block() {
        let text = "```json\n{\"key\": \"value\"}\n```";
        assert_eq!(extract_json(text), r#"{"key": "value"}"#);
    }

    #[test]
    fn extract_json_surrounded_by_text() {
        let text = "Here it is: {\"key\": \"value\"} done.";
        assert_eq!(extract_json(text), r#"{"key": "value"}"#);
    }
}
