use standup_api::types::CostInfo;
use standup_core::{agents::AgentRole, phases::Phase};

/// All events that flow through the TUI application.
#[allow(dead_code)]
#[derive(Debug)]
pub enum AppEvent {
    // Terminal events
    Key(crossterm::event::KeyEvent),
    Resize(u16, u16),

    // Animation tick (fires every ~100ms)
    AnimationTick,

    // Agent events (from background tasks)
    AgentStreamStart { agent: AgentRole },
    AgentStreamChunk { agent: AgentRole, text: String },
    AgentStreamEnd { agent: AgentRole, cost: CostInfo },
    AgentStreamError { agent: AgentRole, error: String },

    // Orchestrator events
    RoutingDecision { speakers: Vec<AgentRole>, pm_commentary: Option<String> },

    // Phase events
    PhaseTransition { from: Phase, to: Phase },

    // Artifact events
    ArtifactUpdated { artifact_type: String, content: String },

    // Heartbeat / autopilot events
    HeartbeatComplete,
    AutopilotPaused { reason: String },
    ArtifactDrafted { artifact_type: String, title: String, content: String },
    WorkItemsCreated { count: usize },
    SessionCompleted,
}
