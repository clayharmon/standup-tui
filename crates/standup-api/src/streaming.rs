use serde::Deserialize;

/// Events emitted from the Claude Messages API SSE stream.
#[derive(Debug, Clone)]
pub enum StreamEvent {
    MessageStart { message_id: String, input_tokens: u32 },
    ContentBlockDelta { index: usize, text: String },
    ContentBlockStop { index: usize },
    MessageDelta { stop_reason: Option<String>, usage: StreamUsage },
    MessageStop,
    Ping,
    Error { message: String },
}

#[derive(Debug, Clone, Default)]
pub struct StreamUsage {
    pub output_tokens: u32,
}

/// Parse a single SSE event into a `StreamEvent`.
///
/// Returns `None` for unrecognized event types (forward compatibility).
pub fn parse_sse_event(event_type: &str, data: &str) -> Option<StreamEvent> {
    match event_type {
        "message_start" => parse_message_start(data),
        "content_block_delta" => parse_content_block_delta(data),
        "content_block_stop" => parse_content_block_stop(data),
        "message_delta" => parse_message_delta(data),
        "message_stop" => Some(StreamEvent::MessageStop),
        "ping" => Some(StreamEvent::Ping),
        "error" => parse_error(data),
        _ => None,
    }
}

fn parse_message_start(data: &str) -> Option<StreamEvent> {
    #[derive(Deserialize)]
    struct Wrapper {
        message: MessageStartInner,
    }
    #[derive(Deserialize)]
    struct MessageStartInner {
        id: String,
        #[serde(default)]
        usage: MessageStartUsage,
    }
    #[derive(Deserialize, Default)]
    struct MessageStartUsage {
        #[serde(default)]
        input_tokens: u32,
    }

    let parsed: Wrapper = serde_json::from_str(data).ok()?;
    Some(StreamEvent::MessageStart {
        message_id: parsed.message.id,
        input_tokens: parsed.message.usage.input_tokens,
    })
}

fn parse_content_block_delta(data: &str) -> Option<StreamEvent> {
    #[derive(Deserialize)]
    struct Wrapper {
        index: usize,
        delta: Delta,
    }
    #[derive(Deserialize)]
    struct Delta {
        #[serde(default)]
        text: String,
    }

    let parsed: Wrapper = serde_json::from_str(data).ok()?;
    Some(StreamEvent::ContentBlockDelta { index: parsed.index, text: parsed.delta.text })
}

fn parse_content_block_stop(data: &str) -> Option<StreamEvent> {
    #[derive(Deserialize)]
    struct Wrapper {
        index: usize,
    }

    let parsed: Wrapper = serde_json::from_str(data).ok()?;
    Some(StreamEvent::ContentBlockStop { index: parsed.index })
}

fn parse_message_delta(data: &str) -> Option<StreamEvent> {
    #[derive(Deserialize)]
    struct Wrapper {
        delta: DeltaInner,
        usage: UsageInner,
    }
    #[derive(Deserialize)]
    struct DeltaInner {
        stop_reason: Option<String>,
    }
    #[derive(Deserialize)]
    struct UsageInner {
        output_tokens: u32,
    }

    let parsed: Wrapper = serde_json::from_str(data).ok()?;
    Some(StreamEvent::MessageDelta {
        stop_reason: parsed.delta.stop_reason,
        usage: StreamUsage { output_tokens: parsed.usage.output_tokens },
    })
}

fn parse_error(data: &str) -> Option<StreamEvent> {
    #[derive(Deserialize)]
    struct Wrapper {
        error: ErrorInner,
    }
    #[derive(Deserialize)]
    struct ErrorInner {
        message: String,
    }

    let parsed: Wrapper = serde_json::from_str(data).ok()?;
    Some(StreamEvent::Error { message: parsed.error.message })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_message_start_event() {
        let data = r#"{"type":"message_start","message":{"id":"msg_123","type":"message","role":"assistant","content":[],"model":"claude-sonnet-4-20250514","stop_reason":null,"usage":{"input_tokens":100,"output_tokens":0}}}"#;
        match parse_sse_event("message_start", data) {
            Some(StreamEvent::MessageStart { message_id, input_tokens }) => {
                assert_eq!(message_id, "msg_123");
                assert_eq!(input_tokens, 100);
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn parse_message_start_without_usage() {
        let data = r#"{"type":"message_start","message":{"id":"msg_456"}}"#;
        match parse_sse_event("message_start", data) {
            Some(StreamEvent::MessageStart { message_id, input_tokens }) => {
                assert_eq!(message_id, "msg_456");
                assert_eq!(input_tokens, 0);
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn parse_content_block_delta_event() {
        let data = r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hello"}}"#;
        match parse_sse_event("content_block_delta", data) {
            Some(StreamEvent::ContentBlockDelta { index, text }) => {
                assert_eq!(index, 0);
                assert_eq!(text, "Hello");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn parse_content_block_stop_event() {
        let data = r#"{"type":"content_block_stop","index":0}"#;
        match parse_sse_event("content_block_stop", data) {
            Some(StreamEvent::ContentBlockStop { index }) => assert_eq!(index, 0),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn parse_message_delta_event() {
        let data = r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":42}}"#;
        match parse_sse_event("message_delta", data) {
            Some(StreamEvent::MessageDelta { stop_reason, usage }) => {
                assert_eq!(stop_reason.as_deref(), Some("end_turn"));
                assert_eq!(usage.output_tokens, 42);
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn parse_message_stop_event() {
        assert!(matches!(parse_sse_event("message_stop", ""), Some(StreamEvent::MessageStop)));
    }

    #[test]
    fn parse_ping_event() {
        assert!(matches!(parse_sse_event("ping", ""), Some(StreamEvent::Ping)));
    }

    #[test]
    fn parse_error_event() {
        let data = r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
        match parse_sse_event("error", data) {
            Some(StreamEvent::Error { message }) => assert_eq!(message, "Overloaded"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn unknown_event_type_returns_none() {
        assert!(parse_sse_event("unknown_future_event", "{}").is_none());
    }

    #[test]
    fn malformed_data_returns_none() {
        assert!(parse_sse_event("message_start", "not json").is_none());
        assert!(parse_sse_event("content_block_delta", "").is_none());
    }
}
