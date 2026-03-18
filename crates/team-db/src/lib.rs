pub mod agent_state;
pub mod artifacts;
pub mod cost_log;
pub mod memories;
pub mod messages;
pub mod sessions;
pub mod work_items;

use std::{path::Path, sync::Once};

use anyhow::Context;
use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

pub static MIGRATIONS: std::sync::LazyLock<Migrations<'static>> = std::sync::LazyLock::new(|| {
    Migrations::new(vec![
        M::up(include_str!("../migrations/001_core.sql")),
        M::up(include_str!("../migrations/002_memory_vectors.sql")),
        M::up(include_str!("../migrations/003_cost_tracking.sql")),
        M::up(include_str!("../migrations/004_vector_index.sql")),
        M::up(include_str!("../migrations/005_work_items.sql")),
        M::up(include_str!("../migrations/006_vector_384.sql")),
    ])
});

static VEC_INIT: Once = Once::new();

/// Register the sqlite-vec extension globally. Safe to call multiple times.
/// This is the ONLY place `unsafe` is permitted in the project.
#[allow(unsafe_code, clippy::missing_transmute_annotations)]
fn register_vec_extension() {
    VEC_INIT.call_once(|| unsafe {
        rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute(
            sqlite_vec::sqlite3_vec_init as *const (),
        )));
    });
}

pub fn open(path: &Path) -> anyhow::Result<Connection> {
    register_vec_extension();
    let mut conn = Connection::open(path).context("opening database")?;
    configure(&conn)?;
    MIGRATIONS.to_latest(&mut conn).context("running database migrations")?;
    Ok(conn)
}

pub fn open_in_memory() -> anyhow::Result<Connection> {
    register_vec_extension();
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
        assert_eq!(mode, "memory");
    }

    #[test]
    fn migrations_validate() {
        register_vec_extension();
        MIGRATIONS.validate().unwrap();
    }

    #[test]
    fn migrations_apply_cleanly() {
        let conn = open_in_memory().unwrap();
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

    #[test]
    fn sqlite_vec_loaded() {
        let conn = open_in_memory().unwrap();
        let version: String = conn.query_row("SELECT vec_version()", [], |row| row.get(0)).unwrap();
        assert!(!version.is_empty());
    }

    #[test]
    fn memory_vectors_table_exists() {
        let conn = open_in_memory().unwrap();
        // The vec0 virtual table won't show in sqlite_master as 'table',
        // but we can verify it works by attempting an insert
        let result = conn.execute(
            "INSERT INTO memory_vectors (memory_id, embedding) VALUES (999, zeroblob(1536))",
            [],
        );
        // This may fail with a constraint error but shouldn't fail with "no such table"
        match result {
            Ok(_) => {} // inserted fine
            Err(e) => {
                let msg = e.to_string();
                assert!(!msg.contains("no such table"), "memory_vectors table not found: {msg}");
            }
        }
    }
}
