pub mod ceo;
pub mod discussion;
pub mod embedder;
pub mod heartbeat;
#[allow(clippy::significant_drop_tightening)]
pub mod session_manager;

use std::{path::PathBuf, sync::Arc};

use anyhow::Context;
use tokio::sync::Mutex;

/// Shared database connection wrapped for async access.
pub type DbConn = Arc<Mutex<rusqlite::Connection>>;

/// Open or create the per-repo database at `.standup/standup.db`.
pub fn open_db() -> anyhow::Result<DbConn> {
    let path = standup_core::config::Config::db_path()?;
    tracing::info!("Database: {}", path.display());
    let conn = standup_db::open(&path).context("opening database")?;
    Ok(Arc::new(Mutex::new(conn)))
}

/// Open an in-memory database (for testing).
#[allow(dead_code)]
pub fn open_db_in_memory() -> anyhow::Result<DbConn> {
    let conn = standup_db::open_in_memory().context("opening in-memory database")?;
    Ok(Arc::new(Mutex::new(conn)))
}

/// Get the per-repo exports directory (`.standup/exports/`).
#[allow(dead_code)]
pub fn exports_dir() -> anyhow::Result<PathBuf> {
    standup_core::config::Config::exports_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_db_in_memory_works() {
        let db = open_db_in_memory().unwrap();
        let count: i64 = db
            .blocking_lock()
            .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }
}
