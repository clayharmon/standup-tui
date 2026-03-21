use anyhow::Context;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub api: ApiConfig,
    pub models: ModelsConfig,
    pub ui: UiConfig,
    pub session: SessionConfig,
    pub memory: MemoryConfig,
    pub export: ExportConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiConfig {
    pub claude_api_key: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelsConfig {
    pub pm: Option<String>,
    pub ux: Option<String>,
    pub architect: Option<String>,
    pub senior_dev: Option<String>,
    pub jr_dev: Option<String>,
    pub qe: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub animation_enabled: bool,
    pub animation_fps: u32,
    pub panel_split: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionConfig {
    pub max_cost_per_session: f64,
    pub max_tokens_per_response: u32,
    pub memory_retrieval_count: u32,
    pub auto_summarize_after: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryConfig {
    pub embedding_model: String,
    pub embedding_dimensions: u32,
    pub similarity_weight: f64,
    pub recency_weight: f64,
    pub importance_weight: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportConfig {
    pub output_dir: String,
    pub format: String,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self { animation_enabled: true, animation_fps: 10, panel_split: 40 }
    }
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            max_cost_per_session: 5.0,
            max_tokens_per_response: 4096,
            memory_retrieval_count: 8,
            auto_summarize_after: 50,
        }
    }
}

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            embedding_model: "AllMiniLML6V2".to_string(),
            embedding_dimensions: 384,
            similarity_weight: 0.6,
            recency_weight: 0.2,
            importance_weight: 0.2,
        }
    }
}

impl Default for ExportConfig {
    fn default() -> Self {
        Self { output_dir: ".standup/exports".to_string(), format: "markdown".to_string() }
    }
}

impl Config {
    /// Load config from ~/.config/standup/config.toml with env var overrides.
    pub fn load() -> anyhow::Result<Self> {
        let mut config = Self::default();

        if let Some(config_dir) = dirs::config_dir() {
            let path = config_dir.join("standup").join("config.toml");
            if path.exists() {
                let content = std::fs::read_to_string(&path)
                    .with_context(|| format!("reading config: {}", path.display()))?;
                config = toml::from_str(&content)
                    .with_context(|| format!("parsing config: {}", path.display()))?;
            }
        }

        // Environment variable overrides
        if let Ok(key) = std::env::var("ANTHROPIC_API_KEY") {
            config.api.claude_api_key = Some(key);
        }

        config.validate()?;
        Ok(config)
    }

    /// Validate config values are within acceptable ranges.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.ui.animation_fps > 0 && self.ui.animation_fps <= 60,
            "animation_fps must be between 1 and 60"
        );
        anyhow::ensure!(
            self.ui.panel_split > 0 && self.ui.panel_split < 100,
            "panel_split must be between 1 and 99"
        );
        anyhow::ensure!(
            self.session.max_cost_per_session > 0.0,
            "max_cost_per_session must be positive"
        );
        anyhow::ensure!(
            self.session.max_tokens_per_response > 0,
            "max_tokens_per_response must be positive"
        );

        let weight_sum = self.memory.similarity_weight
            + self.memory.recency_weight
            + self.memory.importance_weight;
        anyhow::ensure!(
            (weight_sum - 1.0).abs() < 0.01,
            "memory weights must sum to 1.0 (got {weight_sum})"
        );

        Ok(())
    }

    /// Get the model override for a given agent role, if configured.
    pub fn model_override(&self, role: &crate::agents::AgentRole) -> Option<&str> {
        match role {
            crate::agents::AgentRole::Pm => self.models.pm.as_deref(),
            crate::agents::AgentRole::Ux => self.models.ux.as_deref(),
            crate::agents::AgentRole::Architect => self.models.architect.as_deref(),
            crate::agents::AgentRole::SeniorDev => self.models.senior_dev.as_deref(),
            crate::agents::AgentRole::JrDev => self.models.jr_dev.as_deref(),
            crate::agents::AgentRole::Qe => self.models.qe.as_deref(),
        }
    }

    /// Get the effective model for a role (override or default).
    pub fn effective_model(&self, role: &crate::agents::AgentRole) -> &str {
        self.model_override(role).unwrap_or_else(|| role.model())
    }

    /// Get the per-repo `.standup/` directory, creating it if needed.
    ///
    /// Walks up from the current directory looking for an existing `.standup/` dir.
    /// If none found, creates `.standup/` in the current directory.
    pub fn project_dir() -> anyhow::Result<std::path::PathBuf> {
        let cwd = std::env::current_dir().context("getting current directory")?;

        // Walk up looking for existing .standup/
        let mut dir = cwd.as_path();
        loop {
            let candidate = dir.join(".standup");
            if candidate.is_dir() {
                return Ok(candidate);
            }
            match dir.parent() {
                Some(parent) => dir = parent,
                None => break,
            }
        }

        // Not found — create in cwd
        let project = cwd.join(".standup");
        std::fs::create_dir_all(&project).context("creating .standup directory")?;

        // Ensure .standup/ is in .gitignore (idempotent)
        ensure_gitignore(&cwd);

        Ok(project)
    }

    /// Get the database path (`.standup/standup.db` in the project root).
    pub fn db_path() -> anyhow::Result<std::path::PathBuf> {
        let dir = Self::project_dir()?;
        Ok(dir.join("standup.db"))
    }

    /// Get the global models directory (`~/.local/share/standup/models/`).
    ///
    /// Shared across all projects so the embedding model is only downloaded once.
    pub fn models_dir() -> anyhow::Result<std::path::PathBuf> {
        let base = dirs::data_dir().context("resolving data directory")?;
        let models = base.join("standup").join("models");
        std::fs::create_dir_all(&models).context("creating models directory")?;
        Ok(models)
    }

    /// Get the exports directory (`.standup/exports/` in the project root).
    pub fn exports_dir() -> anyhow::Result<std::path::PathBuf> {
        let dir = Self::project_dir()?;
        let exports = dir.join("exports");
        std::fs::create_dir_all(&exports).context("creating exports directory")?;
        Ok(exports)
    }

    /// Get the ideas directory (`.standup/ideas/` in the project root).
    pub fn ideas_dir() -> anyhow::Result<std::path::PathBuf> {
        let dir = Self::project_dir()?;
        let ideas = dir.join("ideas");
        std::fs::create_dir_all(&ideas).context("creating ideas directory")?;
        Ok(ideas)
    }
}

/// Ensure `.standup/` is listed in the repo's `.gitignore`. Idempotent.
fn ensure_gitignore(repo_root: &std::path::Path) {
    let gitignore_path = repo_root.join(".gitignore");

    // Read existing content (or empty if no .gitignore yet)
    let existing = std::fs::read_to_string(&gitignore_path).unwrap_or_default();

    // Check if .standup/ is already ignored
    let dominated = existing.lines().any(|line| {
        let trimmed = line.trim();
        trimmed == ".standup/"
            || trimmed == ".team"
            || trimmed == "/.standup/"
            || trimmed == "/.team"
    });

    if dominated {
        return;
    }

    // Append .standup/ entry
    let mut content = existing;
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str("\n# Standup AI dev simulation data\n.standup/\n");

    if let Err(e) = std::fs::write(&gitignore_path, content) {
        tracing::warn!("could not update .gitignore: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_validates() {
        Config::default().validate().unwrap();
    }

    #[test]
    fn invalid_animation_fps() {
        let mut config = Config::default();
        config.ui.animation_fps = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn invalid_panel_split() {
        let mut config = Config::default();
        config.ui.panel_split = 100;
        assert!(config.validate().is_err());
    }

    #[test]
    fn invalid_cost_limit() {
        let mut config = Config::default();
        config.session.max_cost_per_session = -1.0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn invalid_weight_sum() {
        let mut config = Config::default();
        config.memory.similarity_weight = 0.5;
        config.memory.recency_weight = 0.5;
        config.memory.importance_weight = 0.5;
        assert!(config.validate().is_err());
    }

    #[test]
    fn toml_roundtrip() {
        let config = Config::default();
        let toml_str = toml::to_string(&config).unwrap();
        let parsed: Config = toml::from_str(&toml_str).unwrap();
        parsed.validate().unwrap();
    }

    #[test]
    fn toml_partial_config_merges_with_defaults() {
        let partial = r"
[session]
max_cost_per_session = 10.0
";
        let config: Config = toml::from_str(partial).unwrap();
        assert!((config.session.max_cost_per_session - 10.0).abs() < f64::EPSILON);
        assert_eq!(config.session.max_tokens_per_response, 4096);
        assert_eq!(config.ui.animation_fps, 10);
    }

    #[test]
    fn model_override_works() {
        let mut config = Config::default();
        config.models.pm = Some("claude-opus-4-20250514".to_string());

        assert_eq!(config.effective_model(&crate::agents::AgentRole::Pm), "claude-opus-4-20250514");
        assert!(config.effective_model(&crate::agents::AgentRole::Ux).contains("sonnet"));
    }

    #[test]
    fn ensure_gitignore_creates_new() {
        let dir = tempfile::tempdir().unwrap();
        ensure_gitignore(dir.path());

        let content = std::fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        assert!(content.contains(".standup/"));
    }

    #[test]
    fn ensure_gitignore_appends_to_existing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".gitignore"), "/target\n").unwrap();

        ensure_gitignore(dir.path());

        let content = std::fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        assert!(content.contains("/target"));
        assert!(content.contains(".standup/"));
    }

    #[test]
    fn ensure_gitignore_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".gitignore"), ".standup/\n").unwrap();

        ensure_gitignore(dir.path());

        let content = std::fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        // Should appear only once
        assert_eq!(content.matches(".standup/").count(), 1);
    }

    #[test]
    fn ensure_gitignore_skips_when_old_team_entry_exists() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".gitignore"), ".team\n").unwrap();

        ensure_gitignore(dir.path());

        let content = std::fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        // Should not add .standup/ since .team already covers it
        assert!(!content.contains(".standup/"));
    }

    #[test]
    fn ensure_gitignore_recognizes_slash_prefixed() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".gitignore"), "/.standup/\n").unwrap();

        ensure_gitignore(dir.path());

        let content = std::fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        assert_eq!(content.matches(".standup/").count(), 1, "Should not duplicate entry");
    }

    #[test]
    fn ensure_gitignore_appends_newline_to_existing_no_trailing_newline() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".gitignore"), "node_modules").unwrap();

        ensure_gitignore(dir.path());

        let content = std::fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        assert!(content.contains("node_modules\n"), "Should add newline before appending");
        assert!(content.contains(".standup/"));
    }

    #[test]
    fn model_override_all_roles() {
        let config = Config::default();
        for role in crate::agents::AgentRole::ALL {
            assert!(
                config.model_override(&role).is_none(),
                "Default config should have no overrides"
            );
        }
    }

    #[test]
    fn effective_model_with_override() {
        let mut config = Config::default();
        config.models.architect = Some("opus".to_string());
        assert_eq!(config.effective_model(&crate::agents::AgentRole::Architect), "opus");
        assert_eq!(config.effective_model(&crate::agents::AgentRole::Pm), "sonnet");
    }

    #[test]
    fn effective_model_all_overrides() {
        let mut config = Config::default();
        config.models.pm = Some("opus".to_string());
        config.models.ux = Some("opus".to_string());
        config.models.architect = Some("opus".to_string());
        config.models.senior_dev = Some("opus".to_string());
        config.models.jr_dev = Some("opus".to_string());
        config.models.qe = Some("opus".to_string());

        for role in crate::agents::AgentRole::ALL {
            assert_eq!(config.effective_model(&role), "opus");
        }
    }

    #[test]
    fn invalid_token_limit() {
        let mut config = Config::default();
        config.session.max_tokens_per_response = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn animation_fps_boundary() {
        let mut config = Config::default();
        config.ui.animation_fps = 61;
        assert!(config.validate().is_err());

        config.ui.animation_fps = 60;
        assert!(config.validate().is_ok());

        config.ui.animation_fps = 1;
        assert!(config.validate().is_ok());
    }

    #[test]
    fn panel_split_boundary() {
        let mut config = Config::default();
        config.ui.panel_split = 0;
        assert!(config.validate().is_err());

        config.ui.panel_split = 99;
        assert!(config.validate().is_ok());
    }
}
