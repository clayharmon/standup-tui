use std::fmt::Write;

use anyhow::Context;
use rusqlite::Connection;

use crate::orchestrator::actions::WorkItemSpec;

/// Map work item tree depth to the phase it belongs to.
///
/// - Depth 0 (top-level, from PRD breakdown): RFC phase
/// - Depth 1 (children of RFC items): User Stories phase
/// - Depth 2+ (grandchildren): Implementation Plan phase
pub const fn phase_for_depth(depth: u32) -> &'static str {
    match depth {
        0 => "rfc",
        1 => "user_stories",
        _ => "impl_plan",
    }
}

/// Map work item tree depth to the artifact type it should produce.
pub const fn expected_artifact_type(depth: u32) -> &'static str {
    match depth {
        0 => "rfc",
        1 => "user_story",
        _ => "impl_plan",
    }
}

/// Compute the tree depth of a work item (0 = top-level, no parent).
pub fn compute_depth(conn: &Connection, item_id: i64) -> anyhow::Result<u32> {
    let item = standup_db::work_items::get(conn, item_id)?
        .ok_or_else(|| anyhow::anyhow!("work item not found: {item_id}"))?;
    let mut depth = 0u32;
    let mut current_parent = item.parent_id;
    while let Some(pid) = current_parent {
        depth += 1;
        let parent = standup_db::work_items::get(conn, pid)?
            .ok_or_else(|| anyhow::anyhow!("parent work item not found: {pid}"))?;
        current_parent = parent.parent_id;
    }
    Ok(depth)
}

/// Get the expected artifact type for a work item based on its tree depth.
pub fn expected_artifact_for_work_item(
    conn: &Connection,
    work_item_id: i64,
) -> anyhow::Result<&'static str> {
    let depth = compute_depth(conn, work_item_id)?;
    Ok(expected_artifact_type(depth))
}

/// Create multiple work items as children of a parent (or top-level if `parent_id` is `None`).
///
/// Phase is derived from tree depth (see [`phase_for_depth`]).
pub fn create_work_items(
    conn: &Connection,
    session_id: &str,
    parent_id: Option<i64>,
    specs: &[WorkItemSpec],
) -> anyhow::Result<Vec<i64>> {
    let child_depth = match parent_id {
        None => 0,
        Some(pid) => compute_depth(conn, pid)? + 1,
    };
    let phase = phase_for_depth(child_depth);

    let mut ids = Vec::with_capacity(specs.len());
    for (i, spec) in specs.iter().enumerate() {
        let id = standup_db::work_items::create(
            conn,
            &standup_db::work_items::NewWorkItem {
                session_id,
                parent_id,
                title: &spec.title,
                description: &spec.description,
                phase,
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
    let items = standup_db::work_items::list_by_session(conn, session_id)?;
    for item in items {
        if item.status == "pending" {
            standup_db::work_items::update_status(conn, item.id, "active")?;
            return Ok(Some(item.id));
        }
    }
    Ok(None)
}

/// Mark a work item as completed.
pub fn complete_work_item(conn: &Connection, id: i64) -> anyhow::Result<()> {
    standup_db::work_items::update_status(conn, id, "completed").context("completing work item")
}

/// Check if all work items for a session are completed.
pub fn all_complete(conn: &Connection, session_id: &str) -> anyhow::Result<bool> {
    let items = standup_db::work_items::list_by_session(conn, session_id)?;
    if items.is_empty() {
        return Ok(false);
    }
    Ok(items.iter().all(|item| item.status == "completed"))
}

/// Render the work item tree as indented text for prompt injection.
pub fn summary_for_prompt(conn: &Connection, session_id: &str) -> anyhow::Result<String> {
    let items = standup_db::work_items::list_by_session(conn, session_id)?;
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
    item: &standup_db::work_items::WorkItem,
    all_items: &[standup_db::work_items::WorkItem],
    depth: usize,
) {
    let indent = "  ".repeat(depth);
    let status_icon = match item.status.as_str() {
        "completed" => "[x]",
        "active" => "[>]",
        _ => "[ ]",
    };
    let artifact = expected_artifact_type(u32::try_from(depth).unwrap_or(2));
    let _ = writeln!(
        output,
        "{indent}{status_icon} #{} {} (needs: {}, status: {})",
        item.id, item.title, artifact, item.status,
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
        let conn = standup_db::open_in_memory().unwrap();
        standup_db::sessions::create(&conn, "s1", "test goal").unwrap();
        conn
    }

    #[test]
    fn phase_for_depth_maps_correctly() {
        assert_eq!(phase_for_depth(0), "rfc");
        assert_eq!(phase_for_depth(1), "user_stories");
        assert_eq!(phase_for_depth(2), "impl_plan");
        assert_eq!(phase_for_depth(3), "impl_plan");
    }

    #[test]
    fn expected_artifact_type_maps_correctly() {
        assert_eq!(expected_artifact_type(0), "rfc");
        assert_eq!(expected_artifact_type(1), "user_story");
        assert_eq!(expected_artifact_type(2), "impl_plan");
        assert_eq!(expected_artifact_type(3), "impl_plan");
    }

    #[test]
    fn compute_depth_top_level() {
        let conn = setup();
        let ids = create_work_items(
            &conn,
            "s1",
            None,
            &[WorkItemSpec { title: "Feature".into(), description: String::new() }],
        )
        .unwrap();
        assert_eq!(compute_depth(&conn, ids[0]).unwrap(), 0);
    }

    #[test]
    fn compute_depth_nested() {
        let conn = setup();
        let top = create_work_items(
            &conn,
            "s1",
            None,
            &[WorkItemSpec { title: "Feature".into(), description: String::new() }],
        )
        .unwrap();
        let mid = create_work_items(
            &conn,
            "s1",
            Some(top[0]),
            &[WorkItemSpec { title: "Story".into(), description: String::new() }],
        )
        .unwrap();
        let leaf = create_work_items(
            &conn,
            "s1",
            Some(mid[0]),
            &[WorkItemSpec { title: "Task".into(), description: String::new() }],
        )
        .unwrap();

        assert_eq!(compute_depth(&conn, top[0]).unwrap(), 0);
        assert_eq!(compute_depth(&conn, mid[0]).unwrap(), 1);
        assert_eq!(compute_depth(&conn, leaf[0]).unwrap(), 2);
    }

    #[test]
    fn create_work_items_top_level_gets_rfc_phase() {
        let conn = setup();
        let specs = vec![
            WorkItemSpec { title: "Auth".into(), description: "Login system".into() },
            WorkItemSpec { title: "API".into(), description: "REST endpoints".into() },
        ];

        let ids = create_work_items(&conn, "s1", None, &specs).unwrap();
        assert_eq!(ids.len(), 2);

        let item = standup_db::work_items::get(&conn, ids[0]).unwrap().unwrap();
        assert_eq!(item.title, "Auth");
        assert_eq!(item.phase, "rfc");
        assert_eq!(item.sort_order, 0);

        let item2 = standup_db::work_items::get(&conn, ids[1]).unwrap().unwrap();
        assert_eq!(item2.phase, "rfc");
        assert_eq!(item2.sort_order, 1);
    }

    #[test]
    fn create_work_items_children_get_user_stories_phase() {
        let conn = setup();
        let parent_specs = vec![WorkItemSpec { title: "Auth".into(), description: String::new() }];
        let parent_ids = create_work_items(&conn, "s1", None, &parent_specs).unwrap();

        let child_specs = vec![
            WorkItemSpec { title: "Login".into(), description: "Login endpoint".into() },
            WorkItemSpec { title: "Signup".into(), description: "Registration".into() },
        ];
        let child_ids = create_work_items(&conn, "s1", Some(parent_ids[0]), &child_specs).unwrap();
        assert_eq!(child_ids.len(), 2);

        let child = standup_db::work_items::get(&conn, child_ids[0]).unwrap().unwrap();
        assert_eq!(child.phase, "user_stories");

        let children = standup_db::work_items::get_children(&conn, parent_ids[0]).unwrap();
        assert_eq!(children.len(), 2);
    }

    #[test]
    fn create_work_items_grandchildren_get_impl_plan_phase() {
        let conn = setup();
        let top = create_work_items(
            &conn,
            "s1",
            None,
            &[WorkItemSpec { title: "Auth".into(), description: String::new() }],
        )
        .unwrap();
        let mid = create_work_items(
            &conn,
            "s1",
            Some(top[0]),
            &[WorkItemSpec { title: "Login story".into(), description: String::new() }],
        )
        .unwrap();
        let leaf = create_work_items(
            &conn,
            "s1",
            Some(mid[0]),
            &[WorkItemSpec { title: "Add login route".into(), description: String::new() }],
        )
        .unwrap();

        let item = standup_db::work_items::get(&conn, leaf[0]).unwrap().unwrap();
        assert_eq!(item.phase, "impl_plan");
    }

    #[test]
    fn expected_artifact_for_work_item_matches_depth() {
        let conn = setup();
        let top = create_work_items(
            &conn,
            "s1",
            None,
            &[WorkItemSpec { title: "Feature".into(), description: String::new() }],
        )
        .unwrap();
        let mid = create_work_items(
            &conn,
            "s1",
            Some(top[0]),
            &[WorkItemSpec { title: "Story".into(), description: String::new() }],
        )
        .unwrap();

        assert_eq!(expected_artifact_for_work_item(&conn, top[0]).unwrap(), "rfc");
        assert_eq!(expected_artifact_for_work_item(&conn, mid[0]).unwrap(), "user_story");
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

        let item = standup_db::work_items::get(&conn, ids[0]).unwrap().unwrap();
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
    fn summary_shows_expected_artifact_types() {
        let conn = setup();
        let top = create_work_items(
            &conn,
            "s1",
            None,
            &[
                WorkItemSpec { title: "Auth".into(), description: "User auth".into() },
                WorkItemSpec { title: "API".into(), description: "REST API".into() },
            ],
        )
        .unwrap();
        standup_db::work_items::update_status(&conn, top[0], "active").unwrap();

        let child_specs = vec![WorkItemSpec { title: "Login".into(), description: String::new() }];
        create_work_items(&conn, "s1", Some(top[0]), &child_specs).unwrap();

        let summary = summary_for_prompt(&conn, "s1").unwrap();
        assert!(summary.contains("[>] #"));
        assert!(summary.contains("Auth"));
        assert!(summary.contains("API"));
        assert!(summary.contains("Login"));
        assert!(summary.contains("User auth"));
        // Top-level items show "needs: rfc", children show "needs: user_story"
        assert!(summary.contains("needs: rfc"));
        assert!(summary.contains("needs: user_story"));
    }

    /// Verify that child depth maps to the correct session phase for advancement.
    /// This mirrors the heartbeat logic: after `CreateWorkItems`, session phase is set
    /// to `phase_for_depth(child_depth)`.
    #[test]
    fn create_children_advances_phase_correctly() {
        let conn = setup();

        // Create top-level items (depth 0 → rfc phase)
        let top = create_work_items(
            &conn,
            "s1",
            None,
            &[WorkItemSpec { title: "Auth".into(), description: String::new() }],
        )
        .unwrap();
        let depth = compute_depth(&conn, top[0]).unwrap();
        let phase = phase_for_depth(depth);
        standup_db::sessions::update_phase(&conn, "s1", phase).unwrap();
        let session = standup_db::sessions::get(&conn, "s1").unwrap().unwrap();
        assert_eq!(session.phase, "rfc");

        // Create children (depth 1 → user_stories phase)
        let mid = create_work_items(
            &conn,
            "s1",
            Some(top[0]),
            &[WorkItemSpec { title: "Login story".into(), description: String::new() }],
        )
        .unwrap();
        let depth = compute_depth(&conn, mid[0]).unwrap();
        let phase = phase_for_depth(depth);
        standup_db::sessions::update_phase(&conn, "s1", phase).unwrap();
        let session = standup_db::sessions::get(&conn, "s1").unwrap().unwrap();
        assert_eq!(session.phase, "user_stories");

        // Create grandchildren (depth 2 → impl_plan phase)
        let leaf = create_work_items(
            &conn,
            "s1",
            Some(mid[0]),
            &[WorkItemSpec { title: "Add route".into(), description: String::new() }],
        )
        .unwrap();
        let depth = compute_depth(&conn, leaf[0]).unwrap();
        let phase = phase_for_depth(depth);
        standup_db::sessions::update_phase(&conn, "s1", phase).unwrap();
        let session = standup_db::sessions::get(&conn, "s1").unwrap().unwrap();
        assert_eq!(session.phase, "impl_plan");
    }
}
