pub mod discussion;
pub mod heartbeat;
#[allow(clippy::significant_drop_tightening)]
pub mod session_manager;

use std::{path::PathBuf, sync::Arc};

use anyhow::Context;
use tokio::sync::Mutex;

/// Shared database connection wrapped for async access.
pub type DbConn = Arc<Mutex<rusqlite::Connection>>;

/// Open or create the per-repo database at `.team/team.db`.
pub fn open_db() -> anyhow::Result<DbConn> {
    let path = team_core::config::Config::db_path()?;
    tracing::info!("Database: {}", path.display());
    let conn = team_db::open(&path).context("opening database")?;
    Ok(Arc::new(Mutex::new(conn)))
}

/// Open an in-memory database (for testing).
#[allow(dead_code)]
pub fn open_db_in_memory() -> anyhow::Result<DbConn> {
    let conn = team_db::open_in_memory().context("opening in-memory database")?;
    Ok(Arc::new(Mutex::new(conn)))
}

/// Get the per-repo exports directory (`.team/exports/`).
#[allow(dead_code)]
pub fn exports_dir() -> anyhow::Result<PathBuf> {
    team_core::config::Config::exports_dir()
}

/// Create a Voyage embedding client if `VOYAGE_API_KEY` is set.
///
/// Returns `None` when the key is missing — memory storage/retrieval will
/// gracefully fall back to text-only mode.
pub fn create_voyage_client() -> Option<team_api::embeddings::RealVoyageClient> {
    let api_key = std::env::var("VOYAGE_API_KEY").ok()?;
    Some(team_api::embeddings::RealVoyageClient::new(api_key, "voyage-3".to_string()))
}
