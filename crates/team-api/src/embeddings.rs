use anyhow::Context;
use reqwest::Client;

use crate::types::{EmbeddingRequest, EmbeddingResponse};

/// Input type for embedding requests, following Voyage AI conventions.
#[derive(Debug, Clone, Copy)]
pub enum EmbedInputType {
    Query,
    Document,
}

impl EmbedInputType {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Query => "query",
            Self::Document => "document",
        }
    }
}

/// Trait for embedding generation. Mockable for testing.
#[allow(async_fn_in_trait)]
pub trait VoyageClient: Send + Sync {
    /// Generate embeddings for a batch of texts.
    async fn embed(
        &self,
        texts: &[String],
        input_type: EmbedInputType,
    ) -> anyhow::Result<Vec<Vec<f32>>>;
}

/// Real implementation that calls the Voyage AI Embeddings API.
pub struct RealVoyageClient {
    http: Client,
    api_key: String,
    base_url: String,
    model: String,
}

impl RealVoyageClient {
    pub fn new(api_key: String, model: String) -> Self {
        let http = Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .expect("failed to build HTTP client");

        Self { http, api_key, base_url: "https://api.voyageai.com".to_string(), model }
    }

    #[cfg(test)]
    pub fn with_base_url(api_key: String, model: String, base_url: String) -> Self {
        let http = Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .expect("failed to build HTTP client");

        Self { http, api_key, base_url, model }
    }
}

impl VoyageClient for RealVoyageClient {
    async fn embed(
        &self,
        texts: &[String],
        input_type: EmbedInputType,
    ) -> anyhow::Result<Vec<Vec<f32>>> {
        let request =
            EmbeddingRequest { model: &self.model, input: texts, input_type: input_type.as_str() };

        let response = self
            .http
            .post(format!("{}/v1/embeddings", self.base_url))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("content-type", "application/json")
            .json(&request)
            .send()
            .await
            .context("sending embedding request")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Voyage API error {status}: {body}");
        }

        let resp: EmbeddingResponse =
            response.json().await.context("parsing embedding response")?;

        let mut embeddings: Vec<(usize, Vec<f32>)> =
            resp.data.into_iter().map(|d| (d.index, d.embedding)).collect();
        embeddings.sort_by_key(|(i, _)| *i);

        Ok(embeddings.into_iter().map(|(_, e)| e).collect())
    }
}
