use serde::Deserialize;

/// Result of a completed claude CLI stream-json invocation.
#[derive(Debug, Clone, Default)]
pub struct StreamResult {
    pub output: String,
    pub cost_usd: f64,
    pub duration_ms: u64,
    pub turns: u32,
    pub session_id: String,
}

/// Parse a single line of stream-json output.
///
/// Returns `Some(text)` if the line contains assistant text content,
/// `None` otherwise (system events, result events, etc.)
///
/// Call `parse_result_line` separately on the final "result" line to get cost/metadata.
pub fn parse_text_line(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let event: StreamEvent = serde_json::from_str(trimmed).ok()?;

    match event {
        StreamEvent::Assistant { message } => {
            let mut text = String::new();
            for block in message.content {
                if let ContentBlock::Text { text: t } = block {
                    text.push_str(&t);
                }
            }
            if text.is_empty() { None } else { Some(text) }
        }
        _ => None,
    }
}

/// Parse a single line of stream-json output for `tool_use` blocks.
///
/// Returns `Some(tool_name)` if the line contains a `tool_use` content block,
/// `None` otherwise.
pub fn parse_tool_use_line(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let event: StreamEvent = serde_json::from_str(trimmed).ok()?;

    match event {
        StreamEvent::Assistant { message } => {
            for block in message.content {
                if let ContentBlock::ToolUse { name } = block {
                    return Some(name);
                }
            }
            None
        }
        _ => None,
    }
}

/// Parse the result line from stream-json output to extract cost and metadata.
pub fn parse_result_line(line: &str) -> Option<StreamResult> {
    let trimmed = line.trim();
    let event: StreamEvent = serde_json::from_str(trimmed).ok()?;

    match event {
        StreamEvent::Result { result } => Some(StreamResult {
            output: String::new(),
            cost_usd: result.total_cost_usd.unwrap_or(0.0),
            duration_ms: result.duration_ms.unwrap_or(0),
            turns: result.num_turns.unwrap_or(0),
            session_id: result.session_id,
        }),
        _ => None,
    }
}

/// Parse all lines of stream-json output into a complete result.
/// Concatenates all text blocks and extracts metadata from the result event.
pub fn parse_stream_output(output: &str) -> StreamResult {
    let mut result = StreamResult::default();
    let mut text_parts = Vec::new();

    for line in output.lines() {
        if let Some(text) = parse_text_line(line) {
            text_parts.push(text);
        }
        if let Some(r) = parse_result_line(line) {
            result.cost_usd = r.cost_usd;
            result.duration_ms = r.duration_ms;
            result.turns = r.turns;
            result.session_id = r.session_id;
        }
    }

    result.output = text_parts.join("");
    result
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum StreamEvent {
    #[serde(rename = "system")]
    System {},
    #[serde(rename = "assistant")]
    Assistant { message: AssistantMessage },
    #[serde(rename = "result")]
    Result { result: ResultData },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct AssistantMessage {
    content: Vec<ContentBlock>,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum ContentBlock {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "tool_use")]
    ToolUse { name: String },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct ResultData {
    // Claude CLI uses total_cost_usd, not cost_usd
    #[serde(alias = "cost_usd")]
    total_cost_usd: Option<f64>,
    duration_ms: Option<u64>,
    num_turns: Option<u32>,
    session_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_assistant_text() {
        let line =
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Hello world"}]}}"#;
        assert_eq!(parse_text_line(line), Some("Hello world".into()));
    }

    #[test]
    fn parse_assistant_multiple_blocks() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Hello "},{"type":"text","text":"world"}]}}"#;
        assert_eq!(parse_text_line(line), Some("Hello world".into()));
    }

    #[test]
    fn parse_system_event_returns_none() {
        let line = r#"{"type":"system","subtype":"init","session_id":"sess-123"}"#;
        assert!(parse_text_line(line).is_none());
    }

    #[test]
    fn parse_result_event() {
        let line = r#"{"type":"result","result":{"cost_usd":0.05,"duration_ms":3000,"num_turns":1,"session_id":"sess-abc"}}"#;
        let result = parse_result_line(line).unwrap();
        assert!((result.cost_usd - 0.05).abs() < f64::EPSILON);
        assert_eq!(result.duration_ms, 3000);
        assert_eq!(result.turns, 1);
        assert_eq!(result.session_id, "sess-abc");
    }

    #[test]
    fn parse_result_with_missing_fields() {
        let line = r#"{"type":"result","result":{"session_id":"s1"}}"#;
        let result = parse_result_line(line).unwrap();
        assert!((result.cost_usd - 0.0).abs() < f64::EPSILON);
        assert_eq!(result.duration_ms, 0);
    }

    #[test]
    fn parse_empty_line_returns_none() {
        assert!(parse_text_line("").is_none());
        assert!(parse_text_line("  ").is_none());
    }

    #[test]
    fn parse_malformed_json_returns_none() {
        assert!(parse_text_line("not json at all").is_none());
        assert!(parse_text_line("{broken").is_none());
    }

    #[test]
    fn parse_tool_use_block_ignored() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Read","input":{}}]}}"#;
        assert!(parse_text_line(line).is_none());
    }

    #[test]
    fn parse_full_stream() {
        let output = r#"{"type":"system","subtype":"init","session_id":"sess-123"}
{"type":"assistant","message":{"content":[{"type":"text","text":"Hello "}]}}
{"type":"assistant","message":{"content":[{"type":"text","text":"team!"}]}}
{"type":"result","result":{"cost_usd":0.03,"duration_ms":2000,"num_turns":1,"session_id":"sess-123"}}"#;

        let result = parse_stream_output(output);
        assert_eq!(result.output, "Hello team!");
        assert!((result.cost_usd - 0.03).abs() < f64::EPSILON);
        assert_eq!(result.duration_ms, 2000);
        assert_eq!(result.session_id, "sess-123");
    }

    #[test]
    fn parse_empty_stream() {
        let result = parse_stream_output("");
        assert!(result.output.is_empty());
        assert!((result.cost_usd - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn unknown_event_type_ignored() {
        let line = r#"{"type":"unknown_future_event","data":{}}"#;
        assert!(parse_text_line(line).is_none());
    }

    #[test]
    fn parse_tool_use_extracts_name() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"/src/main.rs"}}]}}"#;
        assert_eq!(parse_tool_use_line(line), Some("Read".into()));
    }

    #[test]
    fn parse_tool_use_returns_none_for_text() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Hello"}]}}"#;
        assert!(parse_tool_use_line(line).is_none());
    }

    #[test]
    fn parse_tool_use_returns_none_for_system() {
        let line = r#"{"type":"system","subtype":"init","session_id":"s1"}"#;
        assert!(parse_tool_use_line(line).is_none());
    }

    #[test]
    fn parse_tool_use_empty_line() {
        assert!(parse_tool_use_line("").is_none());
        assert!(parse_tool_use_line("  ").is_none());
    }
}
