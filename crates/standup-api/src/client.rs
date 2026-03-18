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
