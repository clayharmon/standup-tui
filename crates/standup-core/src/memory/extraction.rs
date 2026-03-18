use serde::Deserialize;

use crate::memory::types::{MemoryType, NewMemoryParams};

/// A memory extracted from an agent response by the extraction model.
#[derive(Debug, Clone, Deserialize)]
pub struct ExtractedMemory {
    pub memory_type: String,
    pub content: String,
    pub importance: f64,
}

/// Build a prompt for Haiku to extract notable memories from an agent's response.
pub fn build_extraction_prompt(
    agent_role: &str,
    user_message: &str,
    agent_response: &str,
) -> String {
    format!(
        "Extract notable memories from this team discussion. \
         Only extract truly noteworthy items — most responses won't have any.\n\n\
         Agent: {agent_role}\n\
         User said: {user_message}\n\
         Agent responded: {agent_response}\n\n\
         Memory types: decision (a choice made), preference (a stated preference), \
         context (project background), insight (pattern discovered)\n\n\
         Return ONLY a JSON array. Empty array [] if nothing notable.\n\
         Example: [{{\"memory_type\":\"decision\",\"content\":\"Team chose REST over GraphQL\",\"importance\":0.8}}]"
    )
}

/// Parse the extraction response into a list of extracted memories.
///
/// Handles raw JSON arrays, JSON inside markdown code blocks, and garbage input.
pub fn parse_extraction_response(response: &str) -> Vec<ExtractedMemory> {
    let trimmed = response.trim();

    // Try direct parse first
    if let Ok(memories) = serde_json::from_str::<Vec<ExtractedMemory>>(trimmed) {
        return memories;
    }

    // Try to extract a JSON array from surrounding text or code blocks
    if let Some(start) = trimmed.find('[') {
        if let Some(end) = trimmed.rfind(']') {
            let json_str = &trimmed[start..=end];
            if let Ok(memories) = serde_json::from_str::<Vec<ExtractedMemory>>(json_str) {
                return memories;
            }
        }
    }

    Vec::new()
}

/// Convert extracted memories into `NewMemoryParams` for storage.
///
/// Filters out entries with invalid memory types and clamps importance to [0, 1].
pub fn to_memory_params(
    extracted: &[ExtractedMemory],
    agent_role: &str,
    session_id: Option<&str>,
) -> Vec<NewMemoryParams> {
    extracted
        .iter()
        .filter_map(|e| {
            let memory_type = MemoryType::parse(&e.memory_type)?;
            Some(NewMemoryParams {
                agent_role: agent_role.to_string(),
                session_id: session_id.map(String::from),
                memory_type,
                content: e.content.clone(),
                importance: e.importance.clamp(0.0, 1.0),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_json_array() {
        let response = r#"[{"memory_type":"decision","content":"Use REST API","importance":0.8}]"#;
        let memories = parse_extraction_response(response);
        assert_eq!(memories.len(), 1);
        assert_eq!(memories[0].memory_type, "decision");
        assert_eq!(memories[0].content, "Use REST API");
        assert!((memories[0].importance - 0.8).abs() < f64::EPSILON);
    }

    #[test]
    fn parse_empty_array() {
        let memories = parse_extraction_response("[]");
        assert!(memories.is_empty());
    }

    #[test]
    fn parse_json_in_code_block() {
        let response =
            "```json\n[{\"memory_type\":\"insight\",\"content\":\"test\",\"importance\":0.7}]\n```";
        let memories = parse_extraction_response(response);
        assert_eq!(memories.len(), 1);
        assert_eq!(memories[0].memory_type, "insight");
    }

    #[test]
    fn parse_invalid_returns_empty() {
        let memories = parse_extraction_response("I couldn't find any notable memories.");
        assert!(memories.is_empty());
    }

    #[test]
    fn parse_multiple_memories() {
        let response = r#"[
            {"memory_type":"decision","content":"REST over GraphQL","importance":0.9},
            {"memory_type":"preference","content":"Simple solutions preferred","importance":0.7}
        ]"#;
        let memories = parse_extraction_response(response);
        assert_eq!(memories.len(), 2);
    }

    #[test]
    fn to_memory_params_filters_invalid_types() {
        let extracted = vec![
            ExtractedMemory {
                memory_type: "decision".into(),
                content: "valid".into(),
                importance: 0.8,
            },
            ExtractedMemory {
                memory_type: "invalid_type".into(),
                content: "invalid".into(),
                importance: 0.5,
            },
        ];
        let params = to_memory_params(&extracted, "pm", Some("s1"));
        assert_eq!(params.len(), 1);
        assert_eq!(params[0].content, "valid");
    }

    #[test]
    fn to_memory_params_clamps_importance() {
        let extracted = vec![ExtractedMemory {
            memory_type: "decision".into(),
            content: "test".into(),
            importance: 1.5,
        }];
        let params = to_memory_params(&extracted, "pm", None);
        assert!((params[0].importance - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn to_memory_params_clamps_negative_importance() {
        let extracted = vec![ExtractedMemory {
            memory_type: "insight".into(),
            content: "test".into(),
            importance: -0.3,
        }];
        let params = to_memory_params(&extracted, "architect", None);
        assert!(params[0].importance.abs() < f64::EPSILON);
    }

    #[test]
    fn extraction_prompt_contains_all_context() {
        let prompt =
            build_extraction_prompt("pm", "What should we build?", "Let's build a REST API");
        assert!(prompt.contains("pm"));
        assert!(prompt.contains("What should we build?"));
        assert!(prompt.contains("Let's build a REST API"));
        assert!(prompt.contains("decision"));
        assert!(prompt.contains("JSON array"));
    }

    #[test]
    fn parse_json_with_surrounding_text() {
        let response = "Here are the memories:\n[{\"memory_type\":\"context\",\"content\":\"Project uses Rust\",\"importance\":0.6}]\nDone.";
        let memories = parse_extraction_response(response);
        assert_eq!(memories.len(), 1);
        assert_eq!(memories[0].memory_type, "context");
    }
}
