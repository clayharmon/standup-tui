-- Work items: tree-structured breakdown of session work.
-- PRD features become top-level work items, each progressing through
-- RFC -> UserStories -> ImplPlan phases independently.
CREATE TABLE work_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    parent_id INTEGER REFERENCES work_items(id),
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    phase TEXT NOT NULL DEFAULT 'rfc',
    status TEXT NOT NULL DEFAULT 'pending',
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    completed_at TEXT
);

CREATE INDEX idx_work_items_session ON work_items(session_id);
CREATE INDEX idx_work_items_parent ON work_items(parent_id);
CREATE INDEX idx_work_items_status ON work_items(status);

-- Link artifacts to work items (nullable for session-level artifacts like PRD)
ALTER TABLE artifacts ADD COLUMN work_item_id INTEGER REFERENCES work_items(id);
CREATE INDEX idx_artifacts_work_item ON artifacts(work_item_id);
