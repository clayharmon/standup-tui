use std::fmt::Write;

use anyhow::Context;
use rusqlite::Connection;

use crate::orchestrator::actions::WorkItemSpec;

/// Create multiple work items as children of a parent (or top-level if `parent_id` is `None`).
pub fn create_work_items(
    conn: &Connection,
    session_id: &str,
    parent_id: Option<i64>,
    specs: &[WorkItemSpec],
) -> anyhow::Result<Vec<i64>> {
    let mut ids = Vec::with_capacity(specs.len());
    for (i, spec) in specs.iter().enumerate() {
        let id = team_db::work_items::create(
            conn,
            &team_db::work_items::NewWorkItem {
                session_id,
                parent_id,
                title: &spec.title,
                description: &spec.description,
                phase: "rfc",
                sort_order: i64::try_from(i).unwrap_or(0),
            },
        )
        .with_context(|| format!("creating work item '{}'", spec.title))?;
        ids.push(id);
    }
    Ok(ids)
}

/// Activate the next pending work item for a session, returning it.
/// Picks the first pending item in sort order.
pub fn activate_next(conn: &Connection, session_id: &str) -> anyhow::Result<Option<i64>> {
    let items = team_db::work_items::list_by_session(conn, session_id)?;
    for item in items {
        if item.status == "pending" {
            team_db::work_items::update_status(conn, item.id, "active")?;
            return Ok(Some(item.id));
        }
    }
    Ok(None)
}

/// Mark a work item as completed.
pub fn complete_work_item(conn: &Connection, id: i64) -> anyhow::Result<()> {
    team_db::work_items::update_status(conn, id, "completed").context("completing work item")
}

/// Check if all work items for a session are completed.
pub fn all_complete(conn: &Connection, session_id: &str) -> anyhow::Result<bool> {
    let items = team_db::work_items::list_by_session(conn, session_id)?;
    if items.is_empty() {
        return Ok(false);
    }
    Ok(items.iter().all(|item| item.status == "completed"))
}

/// Render the work item tree as indented text for prompt injection.
pub fn summary_for_prompt(conn: &Connection, session_id: &str) -> anyhow::Result<String> {
    let items = team_db::work_items::list_by_session(conn, session_id)?;
    if items.is_empty() {
        return Ok("No work items yet. The PRD needs to be drafted and approved first.".into());
    }

    let mut output = String::new();
    // Render top-level items (parent_id = None) with their children indented
    for item in &items {
        if item.parent_id.is_none() {
            render_item(&mut output, item, &items, 0);
        }
    }
    Ok(output)
}

fn render_item(
    output: &mut String,
    item: &team_db::work_items::WorkItem,
    all_items: &[team_db::work_items::WorkItem],
    depth: usize,
) {
    let indent = "  ".repeat(depth);
    let status_icon = match item.status.as_str() {
        "completed" => "[x]",
        "active" => "[>]",
        _ => "[ ]",
    };
    let _ = writeln!(
        output,
        "{indent}{status_icon} #{} {} (phase: {}, status: {})",
        item.id, item.title, item.phase, item.status,
    );
    if !item.description.is_empty() {
        let _ = writeln!(output, "{indent}    {}", item.description);
    }

    // Render children
    for child in all_items {
        if child.parent_id == Some(item.id) {
            render_item(output, child, all_items, depth + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Connection {
        let conn = team_db::open_in_memory().unwrap();
        team_db::sessions::create(&conn, "s1", "test goal").unwrap();
        conn
    }

    #[test]
    fn create_work_items_returns_ids() {
        let conn = setup();
        let specs = vec![
            WorkItemSpec { title: "Auth".into(), description: "Login system".into() },
            WorkItemSpec { title: "API".into(), description: "REST endpoints".into() },
        ];

        let ids = create_work_items(&conn, "s1", None, &specs).unwrap();
        assert_eq!(ids.len(), 2);

        let item = team_db::work_items::get(&conn, ids[0]).unwrap().unwrap();
        assert_eq!(item.title, "Auth");
        assert_eq!(item.sort_order, 0);

        let item2 = team_db::work_items::get(&conn, ids[1]).unwrap().unwrap();
        assert_eq!(item2.sort_order, 1);
    }

    #[test]
    fn create_work_items_with_parent() {
        let conn = setup();
        let parent_specs = vec![WorkItemSpec { title: "Auth".into(), description: String::new() }];
        let parent_ids = create_work_items(&conn, "s1", None, &parent_specs).unwrap();

        let child_specs = vec![
            WorkItemSpec { title: "Login".into(), description: "Login endpoint".into() },
            WorkItemSpec { title: "Signup".into(), description: "Registration".into() },
        ];
        let child_ids = create_work_items(&conn, "s1", Some(parent_ids[0]), &child_specs).unwrap();
        assert_eq!(child_ids.len(), 2);

        let children = team_db::work_items::get_children(&conn, parent_ids[0]).unwrap();
        assert_eq!(children.len(), 2);
    }

    #[test]
    fn activate_next_picks_first_pending() {
        let conn = setup();
        let specs = vec![
            WorkItemSpec { title: "First".into(), description: String::new() },
            WorkItemSpec { title: "Second".into(), description: String::new() },
        ];
        let ids = create_work_items(&conn, "s1", None, &specs).unwrap();

        let activated = activate_next(&conn, "s1").unwrap();
        assert_eq!(activated, Some(ids[0]));

        let item = team_db::work_items::get(&conn, ids[0]).unwrap().unwrap();
        assert_eq!(item.status, "active");
    }

    #[test]
    fn activate_next_returns_none_when_all_done() {
        let conn = setup();
        let specs = vec![WorkItemSpec { title: "Only".into(), description: String::new() }];
        let ids = create_work_items(&conn, "s1", None, &specs).unwrap();
        complete_work_item(&conn, ids[0]).unwrap();

        assert!(activate_next(&conn, "s1").unwrap().is_none());
    }

    #[test]
    fn all_complete_checks_all_items() {
        let conn = setup();
        let specs = vec![
            WorkItemSpec { title: "A".into(), description: String::new() },
            WorkItemSpec { title: "B".into(), description: String::new() },
        ];
        let ids = create_work_items(&conn, "s1", None, &specs).unwrap();

        assert!(!all_complete(&conn, "s1").unwrap());

        complete_work_item(&conn, ids[0]).unwrap();
        assert!(!all_complete(&conn, "s1").unwrap());

        complete_work_item(&conn, ids[1]).unwrap();
        assert!(all_complete(&conn, "s1").unwrap());
    }

    #[test]
    fn all_complete_empty_is_false() {
        let conn = setup();
        assert!(!all_complete(&conn, "s1").unwrap());
    }

    #[test]
    fn summary_for_prompt_empty() {
        let conn = setup();
        let summary = summary_for_prompt(&conn, "s1").unwrap();
        assert!(summary.contains("No work items"));
    }

    #[test]
    fn summary_for_prompt_with_tree() {
        let conn = setup();
        let parent_specs = vec![
            WorkItemSpec { title: "Auth".into(), description: "User auth".into() },
            WorkItemSpec { title: "API".into(), description: "REST API".into() },
        ];
        let ids = create_work_items(&conn, "s1", None, &parent_specs).unwrap();
        team_db::work_items::update_status(&conn, ids[0], "active").unwrap();

        let child_specs = vec![WorkItemSpec { title: "Login".into(), description: String::new() }];
        create_work_items(&conn, "s1", Some(ids[0]), &child_specs).unwrap();

        let summary = summary_for_prompt(&conn, "s1").unwrap();
        assert!(summary.contains("[>] #"));
        assert!(summary.contains("Auth"));
        assert!(summary.contains("API"));
        assert!(summary.contains("Login"));
        assert!(summary.contains("User auth"));
    }
}
