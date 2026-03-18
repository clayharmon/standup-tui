use std::path::Path;

use anyhow::Context;
use serde::{Deserialize, Serialize};

/// TOML frontmatter for an idea file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdeaFrontmatter {
    pub number: u32,
    pub title: String,
    pub priority: String,
    pub status: String,
    pub created_at: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Lightweight summary of an idea for prompt injection.
#[derive(Debug, Clone)]
pub struct IdeaSummary {
    pub number: u32,
    pub title: String,
    pub status: String,
}

/// Scan the ideas directory and return the next sequential idea number.
///
/// Looks for files matching `NNN-*.md` where NNN is a zero-padded number.
/// Returns `max(existing) + 1`, or 1 if no ideas exist.
pub fn next_idea_number(ideas_dir: &Path) -> anyhow::Result<u32> {
    let max = max_idea_number(ideas_dir)?;
    Ok(max + 1)
}

/// List all ideas in the directory, sorted by number ascending.
pub fn list_ideas(ideas_dir: &Path) -> anyhow::Result<Vec<IdeaSummary>> {
    if !ideas_dir.exists() {
        return Ok(Vec::new());
    }

    let mut ideas = Vec::new();
    let entries =
        std::fs::read_dir(ideas_dir).with_context(|| format!("reading {}", ideas_dir.display()))?;

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }

        let Some(num) = parse_number_from_filename(&path) else {
            continue;
        };

        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;

        if let Ok(fm) = parse_frontmatter(&content) {
            ideas.push(IdeaSummary { number: num, title: fm.title, status: fm.status });
        }
    }

    ideas.sort_by_key(|i| i.number);
    Ok(ideas)
}

/// Parse `+++`-delimited TOML frontmatter from file content.
pub fn parse_frontmatter(content: &str) -> anyhow::Result<IdeaFrontmatter> {
    let trimmed = content.trim_start();

    anyhow::ensure!(trimmed.starts_with("+++"), "missing opening +++ delimiter");

    let after_open = &trimmed[3..];
    let end = after_open.find("+++").context("missing closing +++ delimiter")?;
    let toml_block = after_open[..end].trim();

    toml::from_str(toml_block).context("parsing idea TOML frontmatter")
}

/// Generate a filename like `003-add-websocket-support.md` from a number and title.
pub fn idea_filename(number: u32, title: &str) -> String {
    let slug: String =
        title.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();

    // Collapse runs of dashes and trim edges
    let slug = slug.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");

    // Truncate long slugs
    let slug = if slug.len() > 60 { slug[..60].trim_end_matches('-').to_string() } else { slug };

    format!("{number:03}-{slug}.md")
}

/// Find the highest idea number in the directory, or 0 if empty.
fn max_idea_number(ideas_dir: &Path) -> anyhow::Result<u32> {
    if !ideas_dir.exists() {
        return Ok(0);
    }

    let mut max = 0u32;
    let entries =
        std::fs::read_dir(ideas_dir).with_context(|| format!("reading {}", ideas_dir.display()))?;

    for entry in entries {
        let entry = entry?;
        if let Some(num) = parse_number_from_filename(&entry.path()) {
            max = max.max(num);
        }
    }

    Ok(max)
}

/// Extract the leading NNN number from a filename like `003-foo.md`.
fn parse_number_from_filename(path: &Path) -> Option<u32> {
    let name = path.file_name()?.to_str()?;
    let dash_pos = name.find('-')?;
    name[..dash_pos].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_frontmatter() {
        let content = r#"+++
number = 1
title = "Add WebSocket Support"
priority = "high"
status = "proposed"
created_at = "2026-03-18T14:30:00Z"
tags = ["feature", "networking"]
+++

# Add WebSocket Support

## Problem
Real-time updates are needed.
"#;
        let fm = parse_frontmatter(content).unwrap();
        assert_eq!(fm.number, 1);
        assert_eq!(fm.title, "Add WebSocket Support");
        assert_eq!(fm.priority, "high");
        assert_eq!(fm.status, "proposed");
        assert_eq!(fm.tags, vec!["feature", "networking"]);
    }

    #[test]
    fn parse_frontmatter_without_tags() {
        let content = r#"+++
number = 2
title = "Fix logging"
priority = "low"
status = "proposed"
created_at = "2026-03-18T14:30:00Z"
+++

# Fix Logging
"#;
        let fm = parse_frontmatter(content).unwrap();
        assert_eq!(fm.number, 2);
        assert!(fm.tags.is_empty());
    }

    #[test]
    fn parse_frontmatter_missing_delimiter() {
        let content = "# No frontmatter here";
        assert!(parse_frontmatter(content).is_err());
    }

    #[test]
    fn parse_frontmatter_missing_closing() {
        let content = "+++\nnumber = 1\ntitle = \"X\"\n";
        assert!(parse_frontmatter(content).is_err());
    }

    #[test]
    fn parse_frontmatter_missing_required_field() {
        let content = "+++\nnumber = 1\n+++\n";
        assert!(parse_frontmatter(content).is_err());
    }

    #[test]
    fn idea_filename_basic() {
        assert_eq!(idea_filename(3, "Add WebSocket Support"), "003-add-websocket-support.md");
    }

    #[test]
    fn idea_filename_with_special_chars() {
        assert_eq!(
            idea_filename(1, "Fix: error handling (phase 2)"),
            "001-fix-error-handling-phase-2.md"
        );
    }

    #[test]
    fn idea_filename_large_number() {
        assert_eq!(idea_filename(42, "Simple"), "042-simple.md");
    }

    #[test]
    fn next_idea_number_empty_dir() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(next_idea_number(dir.path()).unwrap(), 1);
    }

    #[test]
    fn next_idea_number_with_existing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("001-foo.md"), "+++\nnumber = 1\n+++").unwrap();
        std::fs::write(dir.path().join("002-bar.md"), "+++\nnumber = 2\n+++").unwrap();
        assert_eq!(next_idea_number(dir.path()).unwrap(), 3);
    }

    #[test]
    fn next_idea_number_with_gaps() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("001-foo.md"), "").unwrap();
        std::fs::write(dir.path().join("005-bar.md"), "").unwrap();
        assert_eq!(next_idea_number(dir.path()).unwrap(), 6);
    }

    #[test]
    fn next_idea_number_nonexistent_dir() {
        let path = std::path::PathBuf::from("/tmp/nonexistent-ideas-dir-12345");
        assert_eq!(next_idea_number(&path).unwrap(), 1);
    }

    #[test]
    fn list_ideas_sorted() {
        let dir = tempfile::tempdir().unwrap();

        let content_1 = r#"+++
number = 1
title = "First Idea"
priority = "high"
status = "proposed"
created_at = "2026-03-18T14:00:00Z"
+++
"#;
        let content_2 = r#"+++
number = 2
title = "Second Idea"
priority = "medium"
status = "accepted"
created_at = "2026-03-18T15:00:00Z"
+++
"#;

        std::fs::write(dir.path().join("002-second-idea.md"), content_2).unwrap();
        std::fs::write(dir.path().join("001-first-idea.md"), content_1).unwrap();

        let results = list_ideas(dir.path()).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].number, 1);
        assert_eq!(results[0].title, "First Idea");
        assert_eq!(results[1].number, 2);
        assert_eq!(results[1].status, "accepted");
    }

    #[test]
    fn list_ideas_skips_non_matching_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("README.md"), "# README").unwrap();
        std::fs::write(dir.path().join("notes.txt"), "notes").unwrap();

        let ideas = list_ideas(dir.path()).unwrap();
        assert!(ideas.is_empty());
    }

    #[test]
    fn list_ideas_empty_dir() {
        let dir = tempfile::tempdir().unwrap();
        let ideas = list_ideas(dir.path()).unwrap();
        assert!(ideas.is_empty());
    }

    #[test]
    fn list_ideas_nonexistent_dir() {
        let path = std::path::PathBuf::from("/tmp/nonexistent-ideas-dir-67890");
        let ideas = list_ideas(&path).unwrap();
        assert!(ideas.is_empty());
    }

    #[test]
    fn parse_number_from_filename_valid() {
        assert_eq!(parse_number_from_filename(Path::new("003-foo.md")), Some(3));
        assert_eq!(parse_number_from_filename(Path::new("042-bar-baz.md")), Some(42));
    }

    #[test]
    fn parse_number_from_filename_invalid() {
        assert_eq!(parse_number_from_filename(Path::new("README.md")), None);
        assert_eq!(parse_number_from_filename(Path::new("abc-foo.md")), None);
    }

    #[test]
    fn frontmatter_roundtrip() {
        let fm = IdeaFrontmatter {
            number: 7,
            title: "Roundtrip Test".into(),
            priority: "medium".into(),
            status: "proposed".into(),
            created_at: "2026-03-18T14:30:00Z".into(),
            tags: vec!["test".into()],
        };

        let toml_str = toml::to_string(&fm).unwrap();
        let parsed: IdeaFrontmatter = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed.number, 7);
        assert_eq!(parsed.title, "Roundtrip Test");
        assert_eq!(parsed.tags, vec!["test"]);
    }
}
