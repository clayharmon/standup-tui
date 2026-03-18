use serde::{Deserialize, Serialize};

/// A message in the Claude Messages API format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiMessage {
    pub role: String,
    pub content: String,
}

impl ApiMessage {
    pub fn user(content: impl Into<String>) -> Self {
        Self { role: "user".to_string(), content: content.into() }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self { role: "assistant".to_string(), content: content.into() }
    }
}

/// Token usage from the Claude API.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

/// Cost information for a completed response.
#[derive(Debug, Clone, Default)]
pub struct CostInfo {
    pub model: String,
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub cost_usd: f64,
}

impl CostInfo {
    /// Estimate cost based on model and token counts.
    /// Prices as of 2025: Sonnet ($3/$15 per 1M), Haiku ($0.80/$4 per 1M).
    pub fn estimate(model: &str, input_tokens: u32, output_tokens: u32) -> Self {
        let (input_price, output_price) = if model.contains("haiku") {
            (0.80 / 1_000_000.0, 4.0 / 1_000_000.0)
        } else {
            // Default to Sonnet pricing
            (3.0 / 1_000_000.0, 15.0 / 1_000_000.0)
        };

        let cost_usd =
            f64::from(input_tokens).mul_add(input_price, f64::from(output_tokens) * output_price);

        Self { model: model.to_string(), input_tokens, output_tokens, cost_usd }
    }
}

/// Request body for the Claude Messages API.
#[derive(Debug, Serialize)]
pub struct MessagesRequest<'a> {
    pub model: &'a str,
    pub max_tokens: u32,
    pub stream: bool,
    pub system: &'a str,
    pub messages: &'a [ApiMessage],
}

/// Request body for the Voyage Embeddings API.
#[derive(Debug, Serialize)]
pub struct EmbeddingRequest<'a> {
    pub model: &'a str,
    pub input: &'a [String],
    pub input_type: &'a str,
}

/// Response from the Voyage Embeddings API.
#[derive(Debug, Deserialize)]
pub struct EmbeddingResponse {
    pub data: Vec<EmbeddingData>,
    pub usage: EmbeddingUsage,
}

#[derive(Debug, Deserialize)]
pub struct EmbeddingData {
    pub embedding: Vec<f32>,
    pub index: usize,
}

#[derive(Debug, Deserialize)]
pub struct EmbeddingUsage {
    pub total_tokens: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_message_constructors() {
        let user = ApiMessage::user("hello");
        assert_eq!(user.role, "user");
        assert_eq!(user.content, "hello");

        let assistant = ApiMessage::assistant("hi");
        assert_eq!(assistant.role, "assistant");
    }

    #[test]
    fn cost_estimate_sonnet() {
        let cost = CostInfo::estimate("claude-sonnet-4-20250514", 1000, 500);
        // 1000 * 3/1M + 500 * 15/1M = 0.003 + 0.0075 = 0.0105
        assert!((cost.cost_usd - 0.0105).abs() < 1e-10);
    }

    #[test]
    fn cost_estimate_haiku() {
        let cost = CostInfo::estimate("claude-haiku-4-20250414", 1000, 500);
        // 1000 * 0.8/1M + 500 * 4/1M = 0.0008 + 0.002 = 0.0028
        assert!((cost.cost_usd - 0.0028).abs() < 1e-10);
    }
}
