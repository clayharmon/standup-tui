pub mod agent_state;
pub mod artifacts;
pub mod cost_log;
pub mod memories;
pub mod messages;
pub mod sessions;

use std::path::Path;

use anyhow::Context;
use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

pub static MIGRATIONS: std::sync::LazyLock<Migrations<'static>> = std::sync::LazyLock::new(|| {
    Migrations::new(vec![
        M::up(include_str!("../migrations/001_core.sql")),
        M::up(include_str!("../migrations/002_memory_vectors.sql")),
        M::up(include_str!("../migrations/003_cost_tracking.sql")),
    ])
});

pub fn open(path: &Path) -> anyhow::Result<Connection> {
    let mut conn = Connection::open(path).context("opening database")?;
    configure(&conn)?;
    MIGRATIONS.to_latest(&mut conn).context("running database migrations")?;
    Ok(conn)
}

pub fn open_in_memory() -> anyhow::Result<Connection> {
    let mut conn = Connection::open_in_memory().context("opening in-memory database")?;
    configure(&conn)?;
    MIGRATIONS.to_latest(&mut conn).context("running database migrations")?;
    Ok(conn)
}

fn configure(conn: &Connection) -> anyhow::Result<()> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "busy_timeout", "5000")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_in_memory_succeeds() {
        let conn = open_in_memory().unwrap();
        let mode: String = conn.pragma_query_value(None, "journal_mode", |row| row.get(0)).unwrap();
        // in-memory databases use "memory" journal mode, not WAL
        assert_eq!(mode, "memory");
    }

    #[test]
    fn migrations_validate() {
        MIGRATIONS.validate().unwrap();
    }

    #[test]
    fn migrations_apply_cleanly() {
        let conn = open_in_memory().unwrap();
        // Verify core tables exist
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(tables.contains(&"sessions".to_string()));
        assert!(tables.contains(&"messages".to_string()));
        assert!(tables.contains(&"artifacts".to_string()));
        assert!(tables.contains(&"agent_sessions".to_string()));
        assert!(tables.contains(&"memories".to_string()));
        assert!(tables.contains(&"cost_log".to_string()));
    }

    #[test]
    fn foreign_keys_enabled() {
        let conn = open_in_memory().unwrap();
        let fk: i32 = conn.pragma_query_value(None, "foreign_keys", |row| row.get(0)).unwrap();
        assert_eq!(fk, 1);
    }
}
