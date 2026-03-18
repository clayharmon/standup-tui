use std::sync::{Arc, Mutex};

use anyhow::Context;

/// Local embedding model using fastembed (`AllMiniLML6V2`, 384 dimensions).
///
/// Runs inference on CPU via ONNX Runtime. The model (~23MB) is downloaded
/// to `~/.cache/fastembed/` on first use, then loaded from cache.
pub struct LocalEmbedder {
    model: Arc<Mutex<fastembed::TextEmbedding>>,
}

impl LocalEmbedder {
    pub fn new() -> anyhow::Result<Self> {
        let model = fastembed::TextEmbedding::try_new(
            fastembed::InitOptions::new(fastembed::EmbeddingModel::AllMiniLML6V2)
                .with_show_download_progress(true),
        )
        .map_err(|e| anyhow::anyhow!("initializing embedding model: {e}"))?;

        Ok(Self { model: Arc::new(Mutex::new(model)) })
    }

    /// Generate embeddings for a batch of texts.
    ///
    /// Runs in a blocking thread pool to avoid stalling the async runtime.
    pub async fn embed(&self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        let model = Arc::clone(&self.model);
        let texts = texts.to_vec();

        tokio::task::spawn_blocking(move || {
            let mut model =
                model.lock().map_err(|e| anyhow::anyhow!("model lock poisoned: {e}"))?;
            model.embed(texts, None).map_err(|e| anyhow::anyhow!("embedding generation: {e}"))
        })
        .await
        .context("embedding task panicked")?
    }
}

/// Create a local embedding model, or `None` if initialization fails.
///
/// Failures are logged as warnings — the system falls back to text-only
/// memory retrieval when no embedder is available.
pub fn create_embedder() -> Option<LocalEmbedder> {
    match LocalEmbedder::new() {
        Ok(e) => {
            tracing::info!("local embedding model loaded (AllMiniLML6V2, 384 dims)");
            Some(e)
        }
        Err(e) => {
            tracing::warn!("local embedder init failed, running without embeddings: {e:#}");
            None
        }
    }
}
