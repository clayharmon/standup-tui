use anyhow::Context;
use rusqlite::{Connection, params};

#[derive(Debug, Clone)]
pub struct WorkItem {
    pub id: i64,
    pub session_id: String,
    pub parent_id: Option<i64>,
    pub title: String,
    pub description: String,
    pub phase: String,
    pub status: String,
    pub sort_order: i64,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
}

pub struct NewWorkItem<'a> {
    pub session_id: &'a str,
    pub parent_id: Option<i64>,
    pub title: &'a str,
    pub description: &'a str,
    pub phase: &'a str,
    pub sort_order: i64,
}

pub fn create(conn: &Connection, item: &NewWorkItem<'_>) -> anyhow::Result<i64> {
    conn.execute(
        "INSERT INTO work_items (session_id, parent_id, title, description, phase, sort_order)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            item.session_id,
            item.parent_id,
            item.title,
            item.description,
            item.phase,
            item.sort_order,
        ],
    )
    .context("inserting work item")?;
    Ok(conn.last_insert_rowid())
}

pub fn get(conn: &Connection, id: i64) -> anyhow::Result<Option<WorkItem>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, parent_id, title, description, phase, status,
                    sort_order, created_at, updated_at, completed_at
             FROM work_items WHERE id = ?1",
        )
        .context("preparing work item select")?;

    let mut rows = stmt.query_map(params![id], row_to_work_item).context("querying work item")?;

    match rows.next() {
        Some(row) => Ok(Some(row.context("reading work item row")?)),
        None => Ok(None),
    }
}

pub fn list_by_session(conn: &Connection, session_id: &str) -> anyhow::Result<Vec<WorkItem>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, parent_id, title, description, phase, status,
                    sort_order, created_at, updated_at, completed_at
             FROM work_items WHERE session_id = ?1
             ORDER BY sort_order ASC, id ASC",
        )
        .context("preparing work items list query")?;

    let rows =
        stmt.query_map(params![session_id], row_to_work_item).context("querying work items")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting work items")
}

pub fn list_active(conn: &Connection, session_id: &str) -> anyhow::Result<Vec<WorkItem>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, parent_id, title, description, phase, status,
                    sort_order, created_at, updated_at, completed_at
             FROM work_items WHERE session_id = ?1 AND status = 'active'
             ORDER BY sort_order ASC, id ASC",
        )
        .context("preparing active work items query")?;

    let rows = stmt
        .query_map(params![session_id], row_to_work_item)
        .context("querying active work items")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting active work items")
}

pub fn get_children(conn: &Connection, parent_id: i64) -> anyhow::Result<Vec<WorkItem>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, parent_id, title, description, phase, status,
                    sort_order, created_at, updated_at, completed_at
             FROM work_items WHERE parent_id = ?1
             ORDER BY sort_order ASC, id ASC",
        )
        .context("preparing children query")?;

    let rows = stmt.query_map(params![parent_id], row_to_work_item).context("querying children")?;

    rows.collect::<Result<Vec<_>, _>>().context("collecting children")
}

pub fn update_phase(conn: &Connection, id: i64, phase: &str) -> anyhow::Result<()> {
    let updated = conn
        .execute(
            "UPDATE work_items SET phase = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![phase, id],
        )
        .context("updating work item phase")?;
    anyhow::ensure!(updated == 1, "work item not found: {id}");
    Ok(())
}

pub fn update_status(conn: &Connection, id: i64, status: &str) -> anyhow::Result<()> {
    let completed_clause =
        if status == "completed" { ", completed_at = datetime('now')" } else { "" };
    let sql = format!(
        "UPDATE work_items SET status = ?1, updated_at = datetime('now'){completed_clause} WHERE id = ?2"
    );
    let updated = conn.execute(&sql, params![status, id]).context("updating work item status")?;
    anyhow::ensure!(updated == 1, "work item not found: {id}");
    Ok(())
}

pub fn count_by_status(
    conn: &Connection,
    session_id: &str,
    parent_id: Option<i64>,
) -> anyhow::Result<(i64, i64, i64)> {
    let (sql, result) = if let Some(pid) = parent_id {
        let mut stmt = conn
            .prepare(
                "SELECT
                     SUM(CASE WHEN status = 'pending' THEN 1 ELSE 0 END),
                     SUM(CASE WHEN status = 'active' THEN 1 ELSE 0 END),
                     SUM(CASE WHEN status = 'completed' THEN 1 ELSE 0 END)
                 FROM work_items WHERE session_id = ?1 AND parent_id = ?2",
            )
            .context("preparing count by status")?;
        let row = stmt
            .query_row(params![session_id, pid], |row| {
                Ok((
                    row.get::<_, Option<i64>>(0)?.unwrap_or(0),
                    row.get::<_, Option<i64>>(1)?.unwrap_or(0),
                    row.get::<_, Option<i64>>(2)?.unwrap_or(0),
                ))
            })
            .context("querying status counts")?;
        (String::new(), row)
    } else {
        let mut stmt = conn
            .prepare(
                "SELECT
                     SUM(CASE WHEN status = 'pending' THEN 1 ELSE 0 END),
                     SUM(CASE WHEN status = 'active' THEN 1 ELSE 0 END),
                     SUM(CASE WHEN status = 'completed' THEN 1 ELSE 0 END)
                 FROM work_items WHERE session_id = ?1 AND parent_id IS NULL",
            )
            .context("preparing count by status (top-level)")?;
        let row = stmt
            .query_row(params![session_id], |row| {
                Ok((
                    row.get::<_, Option<i64>>(0)?.unwrap_or(0),
                    row.get::<_, Option<i64>>(1)?.unwrap_or(0),
                    row.get::<_, Option<i64>>(2)?.unwrap_or(0),
                ))
            })
            .context("querying status counts (top-level)")?;
        (String::new(), row)
    };
    let _ = sql; // suppress unused warning — both branches use inline prepare
    Ok(result)
}

fn row_to_work_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<WorkItem> {
    Ok(WorkItem {
        id: row.get(0)?,
        session_id: row.get(1)?,
        parent_id: row.get(2)?,
        title: row.get(3)?,
        description: row.get(4)?,
        phase: row.get(5)?,
        status: row.get(6)?,
        sort_order: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
        completed_at: row.get(10)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open_in_memory;

    fn setup() -> Connection {
        let conn = open_in_memory().unwrap();
        crate::sessions::create(&conn, "s1", "test goal").unwrap();
        conn
    }

    fn new_item<'a>() -> NewWorkItem<'a> {
        NewWorkItem {
            session_id: "s1",
            parent_id: None,
            title: "Auth system",
            description: "Implement user authentication",
            phase: "rfc",
            sort_order: 0,
        }
    }

    #[test]
    fn create_and_get() {
        let conn = setup();
        let id = create(&conn, &new_item()).unwrap();

        let item = get(&conn, id).unwrap().unwrap();
        assert_eq!(item.title, "Auth system");
        assert_eq!(item.phase, "rfc");
        assert_eq!(item.status, "pending");
        assert!(item.parent_id.is_none());
        assert!(item.completed_at.is_none());
    }

    #[test]
    fn get_nonexistent_returns_none() {
        let conn = setup();
        assert!(get(&conn, 999).unwrap().is_none());
    }

    #[test]
    fn list_by_session_ordered() {
        let conn = setup();
        create(&conn, &NewWorkItem { title: "Second", sort_order: 1, ..new_item() }).unwrap();
        create(&conn, &NewWorkItem { title: "First", sort_order: 0, ..new_item() }).unwrap();

        let items = list_by_session(&conn, "s1").unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "First");
        assert_eq!(items[1].title, "Second");
    }

    #[test]
    fn list_active_filters() {
        let conn = setup();
        let id1 = create(&conn, &new_item()).unwrap();
        create(&conn, &NewWorkItem { title: "Other", ..new_item() }).unwrap();
        update_status(&conn, id1, "active").unwrap();

        let active = list_active(&conn, "s1").unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, id1);
    }

    #[test]
    fn parent_child_relationship() {
        let conn = setup();
        let parent_id = create(&conn, &new_item()).unwrap();
        let child_id = create(
            &conn,
            &NewWorkItem {
                parent_id: Some(parent_id),
                title: "Login endpoint",
                description: "REST endpoint for login",
                ..new_item()
            },
        )
        .unwrap();

        let children = get_children(&conn, parent_id).unwrap();
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].id, child_id);
        assert_eq!(children[0].parent_id, Some(parent_id));
    }

    #[test]
    fn update_phase_succeeds() {
        let conn = setup();
        let id = create(&conn, &new_item()).unwrap();
        update_phase(&conn, id, "user_stories").unwrap();

        let item = get(&conn, id).unwrap().unwrap();
        assert_eq!(item.phase, "user_stories");
    }

    #[test]
    fn update_phase_nonexistent_fails() {
        let conn = setup();
        assert!(update_phase(&conn, 999, "rfc").is_err());
    }

    #[test]
    fn update_status_to_active() {
        let conn = setup();
        let id = create(&conn, &new_item()).unwrap();
        update_status(&conn, id, "active").unwrap();

        let item = get(&conn, id).unwrap().unwrap();
        assert_eq!(item.status, "active");
        assert!(item.completed_at.is_none());
    }

    #[test]
    fn update_status_to_completed() {
        let conn = setup();
        let id = create(&conn, &new_item()).unwrap();
        update_status(&conn, id, "completed").unwrap();

        let item = get(&conn, id).unwrap().unwrap();
        assert_eq!(item.status, "completed");
        assert!(item.completed_at.is_some());
    }

    #[test]
    fn update_status_nonexistent_fails() {
        let conn = setup();
        assert!(update_status(&conn, 999, "active").is_err());
    }

    #[test]
    fn count_by_status_top_level() {
        let conn = setup();
        let id1 = create(&conn, &new_item()).unwrap();
        create(&conn, &NewWorkItem { title: "B", ..new_item() }).unwrap();
        create(&conn, &NewWorkItem { title: "C", ..new_item() }).unwrap();
        update_status(&conn, id1, "completed").unwrap();

        let (pending, active, completed) = count_by_status(&conn, "s1", None).unwrap();
        assert_eq!(pending, 2);
        assert_eq!(active, 0);
        assert_eq!(completed, 1);
    }

    #[test]
    fn count_by_status_with_parent() {
        let conn = setup();
        let parent_id = create(&conn, &new_item()).unwrap();
        let child_id = create(
            &conn,
            &NewWorkItem { parent_id: Some(parent_id), title: "Child 1", ..new_item() },
        )
        .unwrap();
        create(&conn, &NewWorkItem { parent_id: Some(parent_id), title: "Child 2", ..new_item() })
            .unwrap();
        update_status(&conn, child_id, "active").unwrap();

        let (pending, active, completed) = count_by_status(&conn, "s1", Some(parent_id)).unwrap();
        assert_eq!(pending, 1);
        assert_eq!(active, 1);
        assert_eq!(completed, 0);
    }
}
