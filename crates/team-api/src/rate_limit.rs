use std::time::Duration;

use anyhow::Context;

const MAX_RETRIES: u32 = 4;

/// Retry an async operation with exponential backoff on retryable errors.
///
/// Retries on HTTP 429 (rate limit) and 5xx (server errors).
/// Backoff: 1s, 2s, 4s, 8s.
pub async fn with_retry<F, Fut, T>(operation: F) -> anyhow::Result<T>
where
    F: Fn() -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<T>>,
{
    let mut attempts = 0;
    loop {
        match operation().await {
            Ok(val) => return Ok(val),
            Err(e) => {
                attempts += 1;
                if attempts > MAX_RETRIES || !is_retryable(&e) {
                    return Err(e).context("max retries exceeded or non-retryable error");
                }

                let delay = Duration::from_secs(1u64 << (attempts - 1));
                tracing::warn!(
                    attempt = attempts,
                    delay_secs = delay.as_secs(),
                    error = %e,
                    "retrying after error"
                );
                tokio::time::sleep(delay).await;
            }
        }
    }
}

/// Check if an error is retryable (rate limit or server error).
fn is_retryable(error: &anyhow::Error) -> bool {
    let msg = error.to_string();
    msg.contains("429")
        || msg.contains("rate limit")
        || msg.contains("500")
        || msg.contains("502")
        || msg.contains("503")
        || msg.contains("529")
        || msg.contains("overloaded")
}

/// Estimate token count from text. Rough heuristic: ~4 chars per token.
#[allow(clippy::cast_possible_truncation)]
pub const fn estimate_tokens(text: &str) -> u32 {
    let chars = text.len() as u32;
    chars.div_ceil(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_retryable_recognizes_rate_limit() {
        let err = anyhow::anyhow!("HTTP 429: rate limit exceeded");
        assert!(is_retryable(&err));
    }

    #[test]
    fn is_retryable_recognizes_server_errors() {
        assert!(is_retryable(&anyhow::anyhow!("HTTP 500: internal error")));
        assert!(is_retryable(&anyhow::anyhow!("HTTP 503: service unavailable")));
        assert!(is_retryable(&anyhow::anyhow!("API overloaded")));
    }

    #[test]
    fn is_retryable_rejects_client_errors() {
        assert!(!is_retryable(&anyhow::anyhow!("HTTP 400: bad request")));
        assert!(!is_retryable(&anyhow::anyhow!("HTTP 401: unauthorized")));
        assert!(!is_retryable(&anyhow::anyhow!("invalid API key")));
    }

    #[test]
    fn estimate_tokens_basic() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("hi"), 1);
        assert_eq!(estimate_tokens("hello world"), 3);
        // ~1000 chars -> ~250 tokens
        let long_text = "a".repeat(1000);
        assert_eq!(estimate_tokens(&long_text), 250);
    }

    #[tokio::test]
    async fn with_retry_succeeds_first_try() {
        let result = with_retry(|| async { Ok::<_, anyhow::Error>(42) }).await;
        assert_eq!(result.unwrap(), 42);
    }

    #[tokio::test]
    async fn with_retry_fails_on_non_retryable() {
        let result =
            with_retry(|| async { Err::<i32, _>(anyhow::anyhow!("HTTP 400: bad request")) }).await;
        assert!(result.is_err());
    }
}
