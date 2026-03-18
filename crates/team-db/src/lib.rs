use std::path::Path;

use anyhow::Context;
use rusqlite::Connection;
use rusqlite_migration::Migrations;

pub static MIGRATIONS: std::sync::LazyLock<Migrations<'static>> =
    std::sync::LazyLock::new(|| Migrations::new(vec![]));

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
}
