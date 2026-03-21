use std::pin::Pin;

use anyhow::Context;
use futures::Stream;
use reqwest::Client;

use crate::{
    streaming::{self, StreamEvent},
    types::{ApiMessage, MessagesRequest},
};

/// Trait for Claude API interaction. Mockable for testing.
#[allow(async_fn_in_trait)]
pub trait ClaudeClient: Send + Sync {
    /// Stream a response from the Claude Messages API.
    async fn stream_message(
        &self,
        model: &str,
        system: &str,
        messages: &[ApiMessage],
        max_tokens: u32,
    ) -> anyhow::Result<Pin<Box<dyn Stream<Item = anyhow::Result<StreamEvent>> + Send>>>;
}

/// Real implementation that calls the Claude Messages API over HTTP.
pub struct RealClaudeClient {
    http: Client,
    api_key: String,
    base_url: String,
}

impl RealClaudeClient {
    pub fn new(api_key: String) -> Self {
        let http = Client::builder()
            .timeout(std::time::Duration::from_secs(300))
            .build()
            .expect("failed to build HTTP client");

        Self { http, api_key, base_url: "https://api.anthropic.com".to_string() }
    }

    #[cfg(test)]
    pub fn with_base_url(api_key: String, base_url: String) -> Self {
        let http = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("failed to build HTTP client");

        Self { http, api_key, base_url }
    }
}

impl ClaudeClient for RealClaudeClient {
    async fn stream_message(
        &self,
        model: &str,
        system: &str,
        messages: &[ApiMessage],
        max_tokens: u32,
    ) -> anyhow::Result<Pin<Box<dyn Stream<Item = anyhow::Result<StreamEvent>> + Send>>> {
        let request = MessagesRequest { model, max_tokens, stream: true, system, messages };

        let response = self
            .http
            .post(format!("{}/v1/messages", self.base_url))
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&request)
            .send()
            .await
            .context("sending request to Claude API")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Claude API error {status}: {body}");
        }

        let stream = async_stream::stream! {
            use futures::StreamExt;

            let mut byte_stream = response.bytes_stream();
            let mut buffer = String::new();
            let mut current_event = String::new();

            while let Some(chunk) = byte_stream.next().await {
                let chunk = chunk.context("reading response chunk")?;
                buffer.push_str(&String::from_utf8_lossy(&chunk));

                while let Some(newline_pos) = buffer.find('\n') {
                    let line = buffer[..newline_pos].to_string();
                    buffer = buffer[newline_pos + 1..].to_string();

                    let line = line.trim_end();
                    if line.is_empty() {
                        continue;
                    }

                    if let Some(event_type) = line.strip_prefix("event: ") {
                        current_event = event_type.to_string();
                    } else if let Some(data) = line.strip_prefix("data: ") {
                        if !current_event.is_empty() {
                            if let Some(event) = streaming::parse_sse_event(&current_event, data) {
                                yield Ok(event);
                            }
                            current_event.clear();
                        }
                    }
                }
            }
        };

        Ok(Box::pin(stream))
    }
}

#[cfg(test)]
mod tests {
    use futures::StreamExt;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path},
    };

    use super::*;

    #[tokio::test]
    async fn stream_message_success() {
        let server = MockServer::start().await;

        let sse_body = "\
event: message_start\n\
data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"type\":\"message\",\"role\":\"assistant\",\"content\":[],\"model\":\"claude-sonnet-4-20250514\",\"usage\":{\"input_tokens\":10,\"output_tokens\":0}}}\n\
\n\
event: content_block_delta\n\
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello\"}}\n\
\n\
event: message_stop\n\
data: {\"type\":\"message_stop\"}\n\
\n";

        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .and(header("x-api-key", "test-key"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string(sse_body)
                    .insert_header("content-type", "text/event-stream"),
            )
            .mount(&server)
            .await;

        let client = RealClaudeClient::with_base_url("test-key".into(), server.uri());
        let mut stream = client
            .stream_message("claude-sonnet-4-20250514", "You are helpful", &[], 100)
            .await
            .unwrap();

        let mut events = Vec::new();
        while let Some(event) = stream.next().await {
            events.push(event.unwrap());
        }

        assert!(!events.is_empty(), "Should receive at least one event");
        // First event should be MessageStart
        assert!(
            matches!(events[0], StreamEvent::MessageStart { .. }),
            "First event should be MessageStart"
        );
    }

    #[tokio::test]
    async fn stream_message_api_error() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(ResponseTemplate::new(401).set_body_string("Unauthorized"))
            .mount(&server)
            .await;

        let client = RealClaudeClient::with_base_url("bad-key".into(), server.uri());
        let result = client.stream_message("claude-sonnet-4-20250514", "system", &[], 100).await;

        let err = result.err().expect("Should be an error");
        assert!(err.to_string().contains("401"), "Error should mention status code");
    }

    #[test]
    fn new_creates_client() {
        let client = RealClaudeClient::new("test-key".into());
        assert_eq!(client.api_key, "test-key");
        assert_eq!(client.base_url, "https://api.anthropic.com");
    }
}
