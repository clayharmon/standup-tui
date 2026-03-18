use std::sync::{Arc, Mutex};

use anyhow::Context;

/// Local embedding model using fastembed (`AllMiniLML6V2`, 384 dimensions).
///
/// Runs inference on CPU via ONNX Runtime. The model (~23MB) is downloaded
/// to `~/.local/share/standup/models/` on first use, then loaded from cache.
///
/// Cheap to clone — inner model is behind `Arc<Mutex<>>`.
#[derive(Clone)]
pub struct LocalEmbedder {
    model: Arc<Mutex<fastembed::TextEmbedding>>,
}

impl LocalEmbedder {
    pub fn new() -> anyhow::Result<Self> {
        let cache_dir =
            standup_core::config::Config::models_dir().context("resolving models directory")?;

        let model = fastembed::TextEmbedding::try_new(
            fastembed::InitOptions::new(fastembed::EmbeddingModel::AllMiniLML6V2)
                .with_cache_dir(cache_dir)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Single test to avoid concurrent ONNX model init across nextest processes.
    #[tokio::test]
    async fn embedder_loads_and_produces_384_dim_vectors() {
        // create_embedder() wraps LocalEmbedder::new()
        let embedder = create_embedder().expect("model should load from cache");

        // Multi-text batch
        let texts = vec!["hello world".to_string(), "test embedding".to_string()];
        let vectors = embedder.embed(&texts).await.unwrap();
        assert_eq!(vectors.len(), 2);
        for v in &vectors {
            assert_eq!(v.len(), 384, "AllMiniLML6V2 should produce 384-dim vectors");
        }

        // Single text
        let vectors = embedder.embed(&["single input".to_string()]).await.unwrap();
        assert_eq!(vectors.len(), 1);
        assert_eq!(vectors[0].len(), 384);

        // Empty batch
        let vectors = embedder.embed(&[]).await.unwrap();
        assert!(vectors.is_empty());
    }
}
