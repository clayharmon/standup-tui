use anyhow::Context;
use rusqlite::{Connection, params};

#[derive(Debug, Clone)]
pub struct Artifact {
    pub id: i64,
    pub session_id: String,
    pub artifact_type: String,
    pub title: String,
    pub content: String,
    pub version: i64,
    pub phase: String,
    pub status: String,
    pub created_by: String,
    pub created_at: String,
    pub updated_at: String,
    pub parent_id: Option<i64>,
    pub metadata: String,
    pub work_item_id: Option<i64>,
}

pub struct NewArtifact<'a> {
    pub session_id: &'a str,
    pub artifact_type: &'a str,
    pub title: &'a str,
    pub content: &'a str,
    pub phase: &'a str,
    pub created_by: &'a str,
    pub work_item_id: Option<i64>,
}

pub fn create(conn: &Connection, artifact: &NewArtifact<'_>) -> anyhow::Result<i64> {
    conn.execute(
        "INSERT INTO artifacts (session_id, artifact_type, title, content, phase, created_by, work_item_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            artifact.session_id,
            artifact.artifact_type,
            artifact.title,
            artifact.content,
            artifact.phase,
            artifact.created_by,
            artifact.work_item_id,
        ],
    )
    .context("inserting artifact")?;
    Ok(conn.last_insert_rowid())
}

pub fn create_revision(
    conn: &Connection,
    parent_id: i64,
    content: &str,
    created_by: &str,
) -> anyhow::Result<i64> {
    let parent = get(conn, parent_id)?
        .ok_or_else(|| anyhow::anyhow!("parent artifact not found: {parent_id}"))?;

    conn.execute(
        "INSERT INTO artifacts (session_id, artifact_type, title, content, version, phase, created_by, parent_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            parent.session_id,
            parent.artifact_type,
            parent.title,
            content,
            parent.version + 1,
            parent.phase,
            created_by,
            parent_id,
        ],
    )
    .context("inserting artifact revision")?;
    Ok(conn.last_insert_rowid())
}

pub fn get(conn: &Connection, id: i64) -> anyhow::Result<Option<Artifact>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, artifact_type, title, content, version, phase, status,
                    created_by, created_at, updated_at, parent_id, metadata, work_item_id
             FROM artifacts WHERE id = ?1",
        )
        .context("preparing artifact select")?;

    let mut rows = stmt.query_map(params![id], row_to_artifact).context("querying artifact")?;

    match rows.next() {
        Some(row) => Ok(Some(row.context("reading artifact row")?)),
        None => Ok(None),
    }
}

pub fn get_latest_by_type(
    conn: &Connection,
    session_id: &str,
    artifact_type: &str,
) -> anyhow::Result<Option<Artifact>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, artifact_type, title, content, version, phase, status,
                    created_by, created_at, updated_at, parent_id, metadata, work_item_id
             FROM artifacts WHERE session_id = ?1 AND artifact_type = ?2
             ORDER BY version DESC LIMIT 1",
        )
        .context("preparing latest artifact query")?;

    let mut rows = stmt
        .query_map(params![session_id, artifact_type], row_to_artifact)
        .context("querying latest artifact")?;

    match rows.next() {
        Some(row) => Ok(Some(row.context("reading latest artifact row")?)),
        None => Ok(None),
    }
}

pub fn list_by_session(conn: &Connection, session_id: &str) -> anyhow::Result<Vec<Artifact>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, artifact_type, title, content, version, phase, status,
                    created_by, created_at, updated_at, parent_id, metadata, work_item_id
             FROM artifacts WHERE session_id = ?1 ORDER BY id ASC",
        )
        .context("preparing artifacts list query")?;

    let rows =
        stmt.query_map(params![session_id], row_to_artifact).context("querying artifacts")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting artifacts")
}

pub fn update_status(conn: &Connection, id: i64, status: &str) -> anyhow::Result<()> {
    let updated = conn
        .execute(
            "UPDATE artifacts SET status = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![status, id],
        )
        .context("updating artifact status")?;
    anyhow::ensure!(updated == 1, "artifact not found: {id}");
    Ok(())
}

/// Deduplicate a list of artifacts, keeping only the latest version of each type.
pub fn latest_by_type(artifacts: &[Artifact]) -> std::collections::HashMap<&str, &Artifact> {
    let mut latest: std::collections::HashMap<&str, &Artifact> = std::collections::HashMap::new();
    for artifact in artifacts {
        latest
            .entry(&artifact.artifact_type)
            .and_modify(|existing| {
                if artifact.version > existing.version {
                    *existing = artifact;
                }
            })
            .or_insert(artifact);
    }
    latest
}

fn row_to_artifact(row: &rusqlite::Row<'_>) -> rusqlite::Result<Artifact> {
    Ok(Artifact {
        id: row.get(0)?,
        session_id: row.get(1)?,
        artifact_type: row.get(2)?,
        title: row.get(3)?,
        content: row.get(4)?,
        version: row.get(5)?,
        phase: row.get(6)?,
        status: row.get(7)?,
        created_by: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
        parent_id: row.get(11)?,
        metadata: row.get(12)?,
        work_item_id: row.get(13)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open_in_memory;

    fn setup() -> Connection {
        let conn = open_in_memory().unwrap();
        crate::sessions::create(&conn, "s1", "test").unwrap();
        conn
    }

    fn new_artifact<'a>() -> NewArtifact<'a> {
        NewArtifact {
            session_id: "s1",
            artifact_type: "prd",
            title: "Feature PRD",
            content: "# PRD\n\nContent here",
            phase: "discovery",
            created_by: "pm",
            work_item_id: None,
        }
    }

    #[test]
    fn create_and_get() {
        let conn = setup();
        let id = create(&conn, &new_artifact()).unwrap();

        let artifact = get(&conn, id).unwrap().unwrap();
        assert_eq!(artifact.title, "Feature PRD");
        assert_eq!(artifact.version, 1);
        assert_eq!(artifact.status, "draft");
        assert!(artifact.parent_id.is_none());
    }

    #[test]
    fn create_revision_increments_version() {
        let conn = setup();
        let v1_id = create(&conn, &new_artifact()).unwrap();
        let v2_id = create_revision(&conn, v1_id, "# PRD v2\n\nUpdated", "architect").unwrap();

        let v2 = get(&conn, v2_id).unwrap().unwrap();
        assert_eq!(v2.version, 2);
        assert_eq!(v2.parent_id, Some(v1_id));
        assert_eq!(v2.created_by, "architect");
    }

    #[test]
    fn get_latest_by_type_returns_newest_version() {
        let conn = setup();
        let v1_id = create(&conn, &new_artifact()).unwrap();
        create_revision(&conn, v1_id, "v2 content", "pm").unwrap();

        let latest = get_latest_by_type(&conn, "s1", "prd").unwrap().unwrap();
        assert_eq!(latest.version, 2);
        assert_eq!(latest.content, "v2 content");
    }

    #[test]
    fn get_latest_by_type_returns_none_for_missing() {
        let conn = setup();
        assert!(get_latest_by_type(&conn, "s1", "rfc").unwrap().is_none());
    }

    #[test]
    fn list_by_session_returns_all() {
        let conn = setup();
        create(&conn, &new_artifact()).unwrap();
        create(
            &conn,
            &NewArtifact {
                artifact_type: "rfc",
                title: "RFC",
                content: "rfc content",
                ..new_artifact()
            },
        )
        .unwrap();

        let artifacts = super::list_by_session(&conn, "s1").unwrap();
        assert_eq!(artifacts.len(), 2);
    }

    #[test]
    fn update_status_works() {
        let conn = setup();
        let id = create(&conn, &new_artifact()).unwrap();
        update_status(&conn, id, "approved").unwrap();

        let artifact = get(&conn, id).unwrap().unwrap();
        assert_eq!(artifact.status, "approved");
    }

    #[test]
    fn update_status_nonexistent_fails() {
        let conn = setup();
        assert!(update_status(&conn, 999, "approved").is_err());
    }

    #[test]
    fn latest_by_type_keeps_highest_version() {
        let conn = setup();
        let v1_id = create(&conn, &new_artifact()).unwrap();
        create_revision(&conn, v1_id, "v2", "pm").unwrap();
        create(
            &conn,
            &NewArtifact {
                artifact_type: "rfc",
                title: "RFC",
                content: "rfc v1",
                ..new_artifact()
            },
        )
        .unwrap();

        let all = list_by_session(&conn, "s1").unwrap();
        let latest = latest_by_type(&all);

        assert_eq!(latest.len(), 2);
        assert_eq!(latest["prd"].version, 2);
        assert_eq!(latest["rfc"].version, 1);
    }

    #[test]
    fn latest_by_type_empty_input() {
        let latest = latest_by_type(&[]);
        assert!(latest.is_empty());
    }
}
