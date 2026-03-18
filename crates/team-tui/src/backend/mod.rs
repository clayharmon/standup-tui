pub mod discussion;
#[allow(clippy::significant_drop_tightening)]
pub mod session_manager;

use std::{path::PathBuf, sync::Arc};

use anyhow::Context;
use tokio::sync::Mutex;

/// Shared database connection wrapped for async access.
#[allow(dead_code)]
pub type DbConn = Arc<Mutex<rusqlite::Connection>>;

/// Open or create the database at the standard location.
#[allow(dead_code)]
pub fn open_db() -> anyhow::Result<DbConn> {
    let path = team_core::config::Config::db_path()?;
    let conn = team_db::open(&path).context("opening database")?;
    Ok(Arc::new(Mutex::new(conn)))
}

/// Open an in-memory database (for testing or first-run without config).
#[allow(dead_code)]
pub fn open_db_in_memory() -> anyhow::Result<DbConn> {
    let conn = team_db::open_in_memory().context("opening in-memory database")?;
    Ok(Arc::new(Mutex::new(conn)))
}

/// Get the export directory from config, creating it if needed.
#[allow(dead_code)]
pub fn export_dir(config: &team_core::config::Config) -> anyhow::Result<PathBuf> {
    let dir = PathBuf::from(&config.export.output_dir);
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("creating export directory: {}", dir.display()))?;
    Ok(dir)
}
