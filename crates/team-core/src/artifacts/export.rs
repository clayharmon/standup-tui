use std::path::Path;

use anyhow::Context;
use rusqlite::Connection;

/// Export all artifacts from a session to markdown files.
pub fn export_session_artifacts(
    conn: &Connection,
    session_id: &str,
    output_dir: &Path,
) -> anyhow::Result<Vec<String>> {
    std::fs::create_dir_all(output_dir)
        .with_context(|| format!("creating output directory: {}", output_dir.display()))?;

    let artifacts = team_db::artifacts::list_by_session(conn, session_id)?;

    // Deduplicate: keep latest version of each type
    let mut latest: std::collections::HashMap<String, &team_db::artifacts::Artifact> =
        std::collections::HashMap::new();
    for artifact in &artifacts {
        latest
            .entry(artifact.artifact_type.clone())
            .and_modify(|existing| {
                if artifact.version > existing.version {
                    *existing = artifact;
                }
            })
            .or_insert(artifact);
    }

    let mut exported = Vec::new();
    for artifact in latest.values() {
        let filename = format!("{}.md", artifact.artifact_type);
        let path = output_dir.join(&filename);
        std::fs::write(&path, &artifact.content)
            .with_context(|| format!("writing artifact: {}", path.display()))?;
        exported.push(filename);
    }

    exported.sort();
    Ok(exported)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Connection {
        let conn = team_db::open_in_memory().unwrap();
        team_db::sessions::create(&conn, "s1", "test").unwrap();
        conn
    }

    #[test]
    fn export_writes_files() {
        let conn = setup();
        crate::artifacts::create_artifact(
            &conn,
            "s1",
            "prd",
            "PRD",
            "# PRD\nContent",
            "discovery",
            "pm",
        )
        .unwrap();
        crate::artifacts::create_artifact(
            &conn,
            "s1",
            "rfc",
            "RFC",
            "# RFC\nDesign",
            "rfc",
            "architect",
        )
        .unwrap();

        let dir = tempfile::tempdir().unwrap();
        let exported = export_session_artifacts(&conn, "s1", dir.path()).unwrap();

        assert_eq!(exported.len(), 2);
        assert!(exported.contains(&"prd.md".to_string()));
        assert!(exported.contains(&"rfc.md".to_string()));

        let prd_content = std::fs::read_to_string(dir.path().join("prd.md")).unwrap();
        assert_eq!(prd_content, "# PRD\nContent");
    }

    #[test]
    fn export_empty_session() {
        let conn = setup();
        let dir = tempfile::tempdir().unwrap();
        let exported = export_session_artifacts(&conn, "s1", dir.path()).unwrap();
        assert!(exported.is_empty());
    }

    #[test]
    fn export_takes_latest_version() {
        let conn = setup();
        let v1 = crate::artifacts::create_artifact(
            &conn,
            "s1",
            "prd",
            "PRD",
            "v1 content",
            "discovery",
            "pm",
        )
        .unwrap();
        crate::artifacts::revise_artifact(&conn, v1, "v2 content", "pm").unwrap();

        let dir = tempfile::tempdir().unwrap();
        export_session_artifacts(&conn, "s1", dir.path()).unwrap();

        let content = std::fs::read_to_string(dir.path().join("prd.md")).unwrap();
        assert_eq!(content, "v2 content");
    }
}
