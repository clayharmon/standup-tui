use chrono::Local;
use ratatui::style::Color;
use standup_core::{agents::AgentRole, phases::Phase};

/// Which panel currently has focus for scrolling/input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPanel {
    Chat,
    Artifacts,
}

/// The animation state of an agent's sprite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpriteState {
    Idle,
    #[allow(dead_code)]
    Thinking,
    #[allow(dead_code)]
    Speaking,
}

/// A chat message displayed in the chat panel.
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    pub is_user: bool,
    /// Wall-clock timestamp when the message was created (HH:MM).
    pub timestamp: String,
    /// Output token count for this message (0 for user messages).
    pub output_tokens: u32,
}

/// A message currently being streamed from an agent.
#[derive(Debug, Clone)]
pub struct StreamingMessage {
    pub agent: AgentRole,
    pub partial_text: String,
}

/// The active artifact tab in the artifacts panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactTab {
    Prd,
    Rfc,
    Stories,
    Plan,
}

impl ArtifactTab {
    pub const ALL: [Self; 4] = [Self::Prd, Self::Rfc, Self::Stories, Self::Plan];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Prd => "PRD",
            Self::Rfc => "RFC",
            Self::Stories => "Stories",
            Self::Plan => "Plan",
        }
    }

    #[allow(dead_code)]
    pub const fn artifact_type(self) -> &'static str {
        match self {
            Self::Prd => "prd",
            Self::Rfc => "rfc",
            Self::Stories => "user_story",
            Self::Plan => "impl_plan",
        }
    }

    pub fn from_artifact_type(s: &str) -> Option<Self> {
        match s {
            "prd" => Some(Self::Prd),
            "rfc" => Some(Self::Rfc),
            "user_story" => Some(Self::Stories),
            "impl_plan" => Some(Self::Plan),
            _ => None,
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Prd => 0,
            Self::Rfc => 1,
            Self::Stories => 2,
            Self::Plan => 3,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Prd => Self::Rfc,
            Self::Rfc => Self::Stories,
            Self::Stories => Self::Plan,
            Self::Plan => Self::Prd,
        }
    }

    pub const fn for_phase(phase: Phase) -> Self {
        match phase {
            Phase::Discovery => Self::Prd,
            Phase::Rfc => Self::Rfc,
            Phase::UserStories => Self::Stories,
            Phase::ImplPlan => Self::Plan,
        }
    }

    pub const fn prev(self) -> Self {
        match self {
            Self::Prd => Self::Plan,
            Self::Rfc => Self::Prd,
            Self::Stories => Self::Rfc,
            Self::Plan => Self::Stories,
        }
    }
}

/// An entry in the session picker list.
#[derive(Debug, Clone)]
pub struct SessionEntry {
    pub id: String,
    pub goal: String,
    pub phase: String,
    pub updated_at: String,
}

/// Full application state.
#[allow(clippy::struct_excessive_bools)]
pub struct App {
    pub should_quit: bool,
    #[allow(dead_code)]
    pub session_id: Option<String>,
    pub phase: Phase,
    /// The phase this session actually started at (for skipped-phase display).
    pub starting_phase: Phase,
    pub focus: FocusPanel,

    // Chat state
    pub messages: Vec<ChatMessage>,
    pub streaming: Option<StreamingMessage>,
    pub chat_scroll: u16,

    // Input state
    pub input: String,
    pub cursor_pos: usize,
    pub input_mode: bool,
    pub mentions: Vec<AgentRole>,
    pub show_autocomplete: bool,
    pub autocomplete_selected: usize,
    pub show_slash_autocomplete: bool,
    pub slash_autocomplete_selected: usize,

    // Session picker state
    pub show_session_picker: bool,
    pub session_list: Vec<SessionEntry>,
    pub session_picker_selected: usize,

    // Artifact state
    pub artifact_tab: ArtifactTab,
    pub artifact_contents: [String; 4],
    pub artifact_scroll: u16,

    // Agent sprites
    pub sprite_states: [SpriteState; 6],
    pub animation_frame: usize,
    /// Themed sprite pixel data: 6 agents × 2 frames each.
    pub themed_sprites: Vec<[Vec<Vec<Option<Color>>>; 2]>,

    // Cost tracking
    pub session_cost: f64,

    // Status messages
    pub status_message: Option<String>,

    // Autopilot state
    pub autopilot: bool,
    pub user_interjection: Option<String>,
    pub beat_count: u32,
}

impl App {
    pub fn new(sprite_theme: usize) -> Self {
        Self {
            should_quit: false,
            session_id: None,
            phase: Phase::Discovery,
            starting_phase: Phase::Discovery,
            focus: FocusPanel::Chat,

            messages: Vec::new(),
            streaming: None,
            chat_scroll: 0,

            input: String::new(),
            cursor_pos: 0,
            input_mode: true,
            mentions: Vec::new(),
            show_autocomplete: false,
            autocomplete_selected: 0,
            show_slash_autocomplete: false,
            slash_autocomplete_selected: 0,

            show_session_picker: false,
            session_list: Vec::new(),
            session_picker_selected: 0,

            artifact_tab: ArtifactTab::Prd,
            artifact_contents: Default::default(),
            artifact_scroll: 0,

            sprite_states: [SpriteState::Idle; 6],
            animation_frame: 0,
            themed_sprites: crate::sprites::data::generate_themed_sprites(sprite_theme),

            session_cost: 0.0,

            status_message: None,

            autopilot: false,
            user_interjection: None,
            beat_count: 0,
        }
    }

    /// Advance the animation frame counter.
    pub const fn tick_animation(&mut self) {
        self.animation_frame = self.animation_frame.wrapping_add(1);
    }

    /// Add a completed message to the chat. Resets scroll to auto-scroll to bottom.
    pub fn push_message(&mut self, role: &str, content: &str, is_user: bool) {
        self.messages.push(ChatMessage {
            role: role.to_string(),
            content: content.to_string(),
            is_user,
            timestamp: Local::now().format("%H:%M").to_string(),
            output_tokens: 0,
        });
        self.chat_scroll = 0;
    }

    /// Start streaming a response from an agent.
    #[allow(dead_code)]
    pub fn start_streaming(&mut self, agent: AgentRole) {
        let idx = agent_index(agent);
        self.sprite_states[idx] = SpriteState::Thinking;
        self.streaming = Some(StreamingMessage { agent, partial_text: String::new() });
    }

    /// Append a text chunk to the current streaming message.
    #[allow(dead_code)]
    pub fn append_stream_chunk(&mut self, text: &str) {
        if let Some(ref mut streaming) = self.streaming {
            streaming.partial_text.push_str(text);
            let idx = agent_index(streaming.agent);
            self.sprite_states[idx] = SpriteState::Speaking;
        }
    }

    /// Finish streaming and convert to a permanent message.
    #[allow(dead_code)]
    pub fn finish_streaming(&mut self, output_tokens: u32) {
        if let Some(streaming) = self.streaming.take() {
            let idx = agent_index(streaming.agent);
            self.sprite_states[idx] = SpriteState::Idle;
            self.messages.push(ChatMessage {
                role: streaming.agent.display_name().to_string(),
                content: streaming.partial_text,
                is_user: false,
                timestamp: Local::now().format("%H:%M").to_string(),
                output_tokens,
            });
            self.chat_scroll = 0;
        }
    }

    /// Set all sprites to idle.
    #[allow(dead_code)]
    pub const fn reset_sprites(&mut self) {
        self.sprite_states = [SpriteState::Idle; 6];
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Map an `AgentRole` to its index in the sprite array (0-5).
pub const fn agent_index(role: AgentRole) -> usize {
    match role {
        AgentRole::Pm => 0,
        AgentRole::Ux => 1,
        AgentRole::Architect => 2,
        AgentRole::SeniorDev => 3,
        AgentRole::JrDev => 4,
        AgentRole::Qe => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_default_state() {
        let app = App::default();
        assert!(!app.should_quit);
        assert_eq!(app.phase, Phase::Discovery);
        assert_eq!(app.focus, FocusPanel::Chat);
        assert!(app.messages.is_empty());
        assert!(app.input.is_empty());
    }

    #[test]
    fn push_message_has_timestamp() {
        let mut app = App::default();
        app.push_message("PM", "Hello team", false);
        assert_eq!(app.messages.len(), 1);
        assert_eq!(app.messages[0].role, "PM");
        // Timestamp should be HH:MM format
        assert_eq!(app.messages[0].timestamp.len(), 5);
        assert!(app.messages[0].timestamp.contains(':'));
        // User messages have 0 output_tokens
        assert_eq!(app.messages[0].output_tokens, 0);
    }

    #[test]
    fn streaming_lifecycle_preserves_tokens() {
        let mut app = App::default();

        app.start_streaming(AgentRole::Architect);
        assert_eq!(app.sprite_states[2], SpriteState::Thinking);
        assert!(app.streaming.is_some());

        app.append_stream_chunk("Hello ");
        assert_eq!(app.sprite_states[2], SpriteState::Speaking);

        app.append_stream_chunk("world");
        assert_eq!(app.streaming.as_ref().unwrap().partial_text, "Hello world");

        app.finish_streaming(42);
        assert!(app.streaming.is_none());
        assert_eq!(app.sprite_states[2], SpriteState::Idle);
        assert_eq!(app.messages.len(), 1);
        assert_eq!(app.messages[0].content, "Hello world");
        assert_eq!(app.messages[0].output_tokens, 42);
        assert!(!app.messages[0].timestamp.is_empty());
    }

    #[test]
    fn finish_streaming_zero_tokens_on_error() {
        let mut app = App::default();
        app.start_streaming(AgentRole::Pm);
        app.append_stream_chunk("partial");
        app.finish_streaming(0);
        assert_eq!(app.messages[0].output_tokens, 0);
    }

    #[test]
    fn artifact_tab_cycle() {
        let tab = ArtifactTab::Prd;
        assert_eq!(tab.next(), ArtifactTab::Rfc);
        assert_eq!(tab.next().next(), ArtifactTab::Stories);
        assert_eq!(ArtifactTab::Plan.next(), ArtifactTab::Prd);
        assert_eq!(ArtifactTab::Prd.prev(), ArtifactTab::Plan);
    }

    #[test]
    fn artifact_tab_from_artifact_type() {
        assert_eq!(ArtifactTab::from_artifact_type("prd"), Some(ArtifactTab::Prd));
        assert_eq!(ArtifactTab::from_artifact_type("rfc"), Some(ArtifactTab::Rfc));
        assert_eq!(ArtifactTab::from_artifact_type("user_story"), Some(ArtifactTab::Stories));
        assert_eq!(ArtifactTab::from_artifact_type("impl_plan"), Some(ArtifactTab::Plan));
        assert_eq!(ArtifactTab::from_artifact_type("bogus"), None);
    }

    #[test]
    fn artifact_tab_for_phase() {
        assert_eq!(ArtifactTab::for_phase(Phase::Discovery), ArtifactTab::Prd);
        assert_eq!(ArtifactTab::for_phase(Phase::Rfc), ArtifactTab::Rfc);
        assert_eq!(ArtifactTab::for_phase(Phase::UserStories), ArtifactTab::Stories);
        assert_eq!(ArtifactTab::for_phase(Phase::ImplPlan), ArtifactTab::Plan);
    }

    #[test]
    fn app_starting_phase_defaults_to_discovery() {
        let app = App::default();
        assert_eq!(app.starting_phase, Phase::Discovery);
    }

    #[test]
    fn artifact_tab_index_unique() {
        let indices: Vec<usize> = ArtifactTab::ALL.iter().map(|t| t.index()).collect();
        assert_eq!(indices, vec![0, 1, 2, 3]);
    }

    #[test]
    fn agent_index_mapping() {
        assert_eq!(agent_index(AgentRole::Pm), 0);
        assert_eq!(agent_index(AgentRole::Qe), 5);
    }

    #[test]
    fn tick_animation_wraps() {
        let mut app = App::new(0);
        app.animation_frame = usize::MAX;
        app.tick_animation();
        assert_eq!(app.animation_frame, 0);
    }
}
