use standup_core::agents::AgentRole;

/// High-level actions that the TUI dispatches in response to events.
/// These are processed by the main loop to coordinate between UI and backend.
#[derive(Debug)]
#[allow(dead_code)]
pub enum Action {
    /// User submitted a message with optional @ mentions.
    SendMessage { text: String, mentions: Vec<AgentRole> },

    /// Start a new planning session with the given goal.
    StartSession { goal: String },

    /// Advance to the next phase.
    NextPhase,

    /// Export artifacts to disk.
    Export,

    /// Resume a previous session (show session picker).
    Resume,

    /// Toggle autopilot mode.
    ToggleAutopilot,

    /// Pause autopilot.
    Pause,

    /// Quit the application.
    Quit,

    /// No action needed.
    None,
}

/// A slash command with its canonical name and description for autocomplete display.
pub struct SlashCommand {
    pub name: &'static str,
    pub description: &'static str,
}

/// All available slash commands, in display order.
pub const SLASH_COMMANDS: &[SlashCommand] = &[
    SlashCommand { name: "/auto", description: "Toggle autopilot mode" },
    SlashCommand { name: "/pause", description: "Pause autopilot" },
    SlashCommand { name: "/next", description: "Advance to next phase" },
    SlashCommand { name: "/export", description: "Export artifacts to disk" },
    SlashCommand { name: "/resume", description: "Resume a previous session" },
    SlashCommand { name: "/quit", description: "Exit the application" },
];

/// Return slash commands whose name starts with the given prefix.
pub fn filter_slash_commands(prefix: &str) -> Vec<&'static SlashCommand> {
    let lower = prefix.to_ascii_lowercase();
    SLASH_COMMANDS.iter().filter(|cmd| cmd.name.starts_with(&lower)).collect()
}

/// Parse slash commands from user input.
/// Returns `Some(Action)` if the input is a recognized command, `None` otherwise.
pub fn parse_command(input: &str) -> Option<Action> {
    let trimmed = input.trim();

    if trimmed.eq_ignore_ascii_case("/next-phase") || trimmed.eq_ignore_ascii_case("/next") {
        return Some(Action::NextPhase);
    }

    if trimmed.eq_ignore_ascii_case("/export") {
        return Some(Action::Export);
    }

    if trimmed.eq_ignore_ascii_case("/resume") {
        return Some(Action::Resume);
    }

    if trimmed.eq_ignore_ascii_case("/auto") || trimmed.eq_ignore_ascii_case("/autopilot") {
        return Some(Action::ToggleAutopilot);
    }

    if trimmed.eq_ignore_ascii_case("/pause") {
        return Some(Action::Pause);
    }

    if trimmed.eq_ignore_ascii_case("/quit") || trimmed.eq_ignore_ascii_case("/q") {
        return Some(Action::Quit);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_next_phase() {
        assert!(matches!(parse_command("/next-phase"), Some(Action::NextPhase)));
        assert!(matches!(parse_command("/next"), Some(Action::NextPhase)));
        assert!(matches!(parse_command("/NEXT-PHASE"), Some(Action::NextPhase)));
    }

    #[test]
    fn parse_export() {
        assert!(matches!(parse_command("/export"), Some(Action::Export)));
    }

    #[test]
    fn parse_resume() {
        assert!(matches!(parse_command("/resume"), Some(Action::Resume)));
        assert!(matches!(parse_command("/RESUME"), Some(Action::Resume)));
    }

    #[test]
    fn parse_quit() {
        assert!(matches!(parse_command("/quit"), Some(Action::Quit)));
        assert!(matches!(parse_command("/q"), Some(Action::Quit)));
    }

    #[test]
    fn parse_auto() {
        assert!(matches!(parse_command("/auto"), Some(Action::ToggleAutopilot)));
        assert!(matches!(parse_command("/autopilot"), Some(Action::ToggleAutopilot)));
        assert!(matches!(parse_command("/AUTO"), Some(Action::ToggleAutopilot)));
    }

    #[test]
    fn parse_pause() {
        assert!(matches!(parse_command("/pause"), Some(Action::Pause)));
        assert!(matches!(parse_command("/PAUSE"), Some(Action::Pause)));
    }

    #[test]
    fn parse_unknown_returns_none() {
        assert!(parse_command("hello").is_none());
        assert!(parse_command("/unknown").is_none());
        assert!(parse_command("").is_none());
    }

    #[test]
    fn parse_with_whitespace() {
        assert!(matches!(parse_command("  /next-phase  "), Some(Action::NextPhase)));
    }

    #[test]
    fn filter_slash_commands_all() {
        let all = filter_slash_commands("/");
        assert_eq!(all.len(), SLASH_COMMANDS.len());
    }

    #[test]
    fn filter_slash_commands_prefix() {
        let filtered = filter_slash_commands("/au");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "/auto");
    }

    #[test]
    fn filter_slash_commands_partial() {
        let filtered = filter_slash_commands("/pa");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "/pause");
    }

    #[test]
    fn filter_slash_commands_no_match() {
        let filtered = filter_slash_commands("/zzz");
        assert!(filtered.is_empty());
    }

    #[test]
    fn filter_slash_commands_case_insensitive() {
        let filtered = filter_slash_commands("/AU");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "/auto");
    }
}
