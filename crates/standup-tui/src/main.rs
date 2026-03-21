mod actions;
mod app;
mod backend;
mod event;
mod handlers;
mod sprites;
mod ui;

use std::{io, time::Duration};

use anyhow::Context;
use crossterm::{
    ExecutableCommand,
    event::{self as ct_event, Event, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use tokio::sync::mpsc;

use crate::{
    actions::parse_command,
    app::{App, ArtifactTab},
    event::AppEvent,
    handlers::input::{InputAction, handle_key},
};

const TICK_RATE: Duration = Duration::from_millis(100);

#[cfg_attr(coverage_nightly, coverage(off))]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Set up file-based logging (tail -f .standup/standup.log to debug)
    let project_dir = standup_core::config::Config::project_dir()?;
    let log_file =
        std::fs::File::create(project_dir.join("standup.log")).context("creating log file")?;
    tracing_subscriber::fmt()
        .with_writer(log_file)
        .with_ansi(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("standup=info")),
        )
        .init();

    // Handle `standup ceo` subcommand: run CEO agent in CLI mode (no TUI)
    if std::env::args().nth(1).as_deref() == Some("ceo") {
        let db = backend::open_db().context("opening database")?;
        let embedder = backend::embedder::create_embedder();
        return backend::ceo::run_ceo(&db, embedder.as_ref()).await;
    }

    // Handle --prefetch: download embedding model and exit
    if std::env::args().any(|a| a == "--prefetch") {
        eprintln!("Downloading embedding model...");
        backend::embedder::LocalEmbedder::new().context("downloading embedding model")?;
        eprintln!("Done. Model cached at ~/.local/share/standup/models/");
        return Ok(());
    }

    // Handle --reroll flag
    let reroll = std::env::args().any(|a| a == "--reroll");
    let sprite_theme = compute_sprite_theme(reroll)?;
    tracing::info!(sprite_theme, "standup starting up");

    // Initialize terminal
    enable_raw_mode().context("enabling raw mode")?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen).context("entering alternate screen")?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).context("creating terminal")?;

    // Install panic hook that restores terminal
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = io::stdout().execute(LeaveAlternateScreen);
        original_hook(info);
    }));

    // Open per-repo database at .standup/standup.db
    let db = backend::open_db().context("opening database")?;

    // Initialize embedding model once (shared across all discussions/heartbeats)
    let embedder = backend::embedder::create_embedder();

    // Create event channel for async agent streaming
    let (event_tx, event_rx) = mpsc::unbounded_channel::<AppEvent>();

    // Run the app
    let mut app = App::new(sprite_theme);

    // Show welcome message — session starts on first user message
    app.push_message(
        "System",
        "Welcome! Type your project goal to start a planning session.",
        false,
    );

    let result = run_app(&mut terminal, &mut app, &db, event_tx, event_rx, embedder.as_ref()).await;

    // Restore terminal
    disable_raw_mode().context("disabling raw mode")?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen).context("leaving alternate screen")?;
    terminal.show_cursor().context("showing cursor")?;

    result
}

#[cfg_attr(coverage_nightly, coverage(off))]
async fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    db: &backend::DbConn,
    event_tx: mpsc::UnboundedSender<AppEvent>,
    mut event_rx: mpsc::UnboundedReceiver<AppEvent>,
    embedder: Option<&backend::embedder::LocalEmbedder>,
) -> anyhow::Result<()> {
    loop {
        terminal.draw(|f| ui::render(f, app))?;

        // Poll for terminal events with timeout, or receive async agent events
        tokio::select! {
            // Check for terminal input events
            _ = tokio::task::spawn_blocking(|| ct_event::poll(TICK_RATE)) => {
                // Process all available terminal events
                while ct_event::poll(Duration::ZERO)? {
                    if let Event::Key(key) = ct_event::read()? {
                        if key.kind != KeyEventKind::Press {
                            continue;
                        }

                        if app.show_session_picker {
                            handle_session_picker(app, db, key).await;
                        } else if !app.input_mode {
                            handle_nav_mode(app, key);
                        } else {
                            match handle_key(app, key) {
                                InputAction::Submit(text, mentions) => {
                                    handle_submit(app, db, &event_tx, text, mentions, embedder).await;
                                }
                                InputAction::Quit => return Ok(()),
                                InputAction::None => {
                                    if app.input.is_empty() {
                                        handlers::navigation::handle_scroll(app, key);
                                    }
                                }
                            }
                        }
                    }
                }
                // Animation tick on timeout
                app.tick_animation();
            }
            // Receive async events from agent tasks
            Some(event) = event_rx.recv() => {
                if let Some(req) = handle_app_event(app, event) {
                    let tx = event_tx.clone();
                    let db_clone = db.clone();
                    let beat = app.beat_count;
                    tokio::spawn(backend::heartbeat::run_heartbeat(
                        db_clone, tx, req.session_id, beat, req.interjection,
                        embedder.cloned(),
                    ));
                }
            }
        }

        if app.should_quit {
            break;
        }
    }

    Ok(())
}

fn handle_app_event(app: &mut App, event: AppEvent) -> Option<HeartbeatRequest> {
    match event {
        AppEvent::AgentStreamStart { agent } => {
            app.start_streaming(agent);
        }
        AppEvent::AgentStreamChunk { text, .. } => {
            app.append_stream_chunk(&text);
        }
        AppEvent::AgentStreamEnd { agent, cost } => {
            app.finish_streaming(cost.output_tokens);
            app.session_cost += cost.cost_usd;
            app.status_message = if cost.cost_usd > 0.0001 {
                Some(format!("{} responded (${:.4})", agent.display_name(), cost.cost_usd))
            } else {
                Some(format!("{} responded", agent.display_name()))
            };
        }
        AppEvent::AgentStreamError { agent, error } => {
            app.finish_streaming(0);
            app.push_message(
                "System",
                &format!("Error from {}: {error}", agent.display_name()),
                false,
            );
        }
        AppEvent::PhaseTransition { from, to } => {
            // Capture phase skip: if we're jumping from Discovery, record the starting phase
            if from == standup_core::phases::Phase::Discovery
                && app.starting_phase == standup_core::phases::Phase::Discovery
                && to != standup_core::phases::Phase::Discovery
            {
                app.starting_phase = to;
            }
            app.phase = to;
            app.artifact_tab = ArtifactTab::for_phase(to);
            app.push_message("System", &format!("Advanced to phase: {to}"), false);
        }
        AppEvent::ArtifactUpdated { artifact_type, content } => {
            if let Some(tab) = ArtifactTab::from_artifact_type(&artifact_type) {
                app.artifact_contents[tab.index()] = content;
            }
            app.status_message = Some(format!("Artifact updated: {artifact_type}"));
        }
        AppEvent::HeartbeatComplete => {
            if app.autopilot {
                if let Some(sid) = app.session_id.clone() {
                    app.beat_count += 1;
                    let interjection = app.user_interjection.take();
                    app.status_message = Some(format!("Autopilot beat #{} ...", app.beat_count));
                    return Some(HeartbeatRequest { session_id: sid, interjection });
                }
            }
        }
        AppEvent::AutopilotPaused { reason } => {
            app.autopilot = false;
            app.push_message("System", &format!("Autopilot paused: {reason}"), false);
            app.status_message = Some("Autopilot paused".into());
        }
        AppEvent::ArtifactDrafted { artifact_type, title, content } => {
            if let Some(tab) = ArtifactTab::from_artifact_type(&artifact_type) {
                app.artifact_contents[tab.index()] = content;
            }
            app.push_message(
                "System",
                &format!("Artifact drafted: {artifact_type} \"{title}\""),
                false,
            );
        }
        AppEvent::WorkItemsCreated { count } => {
            app.push_message("System", &format!("{count} work items created"), false);
        }
        AppEvent::SessionCompleted => {
            app.autopilot = false;
            app.push_message(
                "System",
                "Session complete! All planning is done. Type a new goal or /resume a session.",
                false,
            );
            app.status_message = Some("Session complete".into());
        }
        _ => {}
    }
    None
}

/// Request to spawn a heartbeat task (returned from event handler).
struct HeartbeatRequest {
    session_id: String,
    interjection: Option<String>,
}

/// Handle a submitted message or slash command.
#[cfg_attr(coverage_nightly, coverage(off))]
async fn handle_submit(
    app: &mut App,
    db: &backend::DbConn,
    event_tx: &mpsc::UnboundedSender<AppEvent>,
    text: String,
    mentions: Vec<standup_core::agents::AgentRole>,
    embedder: Option<&backend::embedder::LocalEmbedder>,
) {
    match parse_command(&text) {
        Some(actions::Action::Resume) => {
            open_session_picker(app, db).await;
        }
        Some(actions::Action::ToggleAutopilot) => {
            toggle_autopilot(app, db, event_tx, embedder);
        }
        Some(actions::Action::NextPhase) => {
            if let Err(e) = backend::session_manager::advance_phase(db, app).await {
                app.status_message = Some(format!("Error: {e}"));
            }
        }
        Some(actions::Action::Export) => match backend::exports_dir() {
            Ok(dir) => {
                if let Err(e) = backend::session_manager::export_artifacts(db, app, &dir).await {
                    app.status_message = Some(format!("Error: {e}"));
                }
            }
            Err(e) => {
                app.status_message = Some(format!("Error: {e}"));
            }
        },
        Some(actions::Action::Pause) => {
            app.autopilot = false;
            app.status_message = Some("Autopilot paused".into());
        }
        Some(_) => {}
        None => {
            // Auto-start session on first message
            if app.session_id.is_none() {
                let goal = truncate_goal(&text);
                if let Err(e) = backend::session_manager::start_session(db, app, &goal).await {
                    app.status_message = Some(format!("Error: {e}"));
                    return;
                }
                // Auto-enable autopilot on session start
                app.autopilot = true;
                app.beat_count = 0;
            }

            if let Some(sid) = app.session_id.clone() {
                // If autopilot is already running, buffer as interjection
                if app.autopilot && app.beat_count > 0 && !app.messages.is_empty() {
                    app.push_message("You", &text, true);
                    app.user_interjection = Some(text);
                    app.status_message = Some("Message queued for next heartbeat".into());
                } else {
                    app.push_message("You", &text, true);
                    app.status_message = Some("Thinking...".into());

                    let tx = event_tx.clone();
                    let db_clone = db.clone();
                    let phase = app.phase;
                    tokio::spawn(backend::discussion::run_discussion(
                        db_clone,
                        tx,
                        sid,
                        phase,
                        text,
                        mentions,
                        embedder.cloned(),
                    ));
                }
            }
        }
    }
}

/// Toggle autopilot mode. If turning on, spawn the first heartbeat.
fn toggle_autopilot(
    app: &mut App,
    db: &backend::DbConn,
    event_tx: &mpsc::UnboundedSender<AppEvent>,
    embedder: Option<&backend::embedder::LocalEmbedder>,
) {
    if app.autopilot {
        app.autopilot = false;
        app.status_message = Some("Autopilot disabled".into());
    } else if let Some(sid) = app.session_id.clone() {
        app.autopilot = true;
        app.beat_count = 0;
        app.status_message = Some("Autopilot enabled".into());
        app.push_message("System", "Autopilot enabled. The PM will now drive the team.", false);

        // Kick off the first heartbeat
        let tx = event_tx.clone();
        let db_clone = db.clone();
        tokio::spawn(backend::heartbeat::run_heartbeat(
            db_clone,
            tx,
            sid,
            0,
            app.user_interjection.take(),
            embedder.cloned(),
        ));
    } else {
        app.status_message = Some("No active session. Type a goal first.".into());
    }
}

/// Truncate user's first message to use as a session goal.
fn truncate_goal(text: &str) -> String {
    let first_line = text.lines().next().unwrap_or(text);
    if first_line.len() <= 80 {
        first_line.to_string()
    } else {
        format!("{}...", &first_line[..77])
    }
}

/// Compute the sprite theme for today. Reads/writes a seed file in the data dir.
/// `--reroll` randomizes the seed, giving a new theme.
fn compute_sprite_theme(reroll: bool) -> anyhow::Result<usize> {
    use sprites::data::NUM_THEMES;

    let project_dir = standup_core::config::Config::project_dir()?;
    let seed_path = project_dir.join("sprite_seed");

    let seed: u64 = if reroll {
        let new_seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        std::fs::write(&seed_path, new_seed.to_string()).ok();
        new_seed
    } else if let Ok(contents) = std::fs::read_to_string(&seed_path) {
        contents.trim().parse().unwrap_or(0)
    } else {
        0
    };

    // Day number changes every 24 hours
    let day = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86400;

    Ok(((day.wrapping_add(seed)) % NUM_THEMES as u64) as usize)
}

/// Navigation mode: j/k scroll, i/Enter/slash re-enter input mode.
fn handle_nav_mode(app: &mut App, key: crossterm::event::KeyEvent) {
    use crossterm::event::KeyCode;
    match key.code {
        KeyCode::Char('i') | KeyCode::Enter => {
            app.input_mode = true;
        }
        KeyCode::Char('/') => {
            app.input_mode = true;
            app.input.push('/');
            app.cursor_pos = 1;
        }
        KeyCode::Tab => {
            app.focus = match app.focus {
                crate::app::FocusPanel::Chat => crate::app::FocusPanel::Artifacts,
                crate::app::FocusPanel::Artifacts => crate::app::FocusPanel::Chat,
            };
        }
        _ => handlers::navigation::handle_scroll(app, key),
    }
}

/// Open the session picker popup.
async fn open_session_picker(app: &mut App, db: &backend::DbConn) {
    match backend::session_manager::list_sessions(db).await {
        Ok(sessions) => {
            app.session_list = sessions;
            app.session_picker_selected = 0;
            app.show_session_picker = true;
        }
        Err(e) => {
            app.status_message = Some(format!("Error listing sessions: {e}"));
        }
    }
}

/// Handle keys while the session picker is open.
async fn handle_session_picker(
    app: &mut App,
    db: &backend::DbConn,
    key: crossterm::event::KeyEvent,
) {
    use crossterm::event::KeyCode;
    match key.code {
        KeyCode::Esc | KeyCode::Char('q') => {
            app.show_session_picker = false;
        }
        KeyCode::Up | KeyCode::Char('k') => {
            if app.session_picker_selected > 0 {
                app.session_picker_selected -= 1;
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if app.session_picker_selected + 1 < app.session_list.len() {
                app.session_picker_selected += 1;
            }
        }
        KeyCode::Enter => {
            if let Some(entry) = app.session_list.get(app.session_picker_selected) {
                let sid = entry.id.clone();
                app.show_session_picker = false;
                if let Err(e) = backend::session_manager::resume_session(db, app, &sid).await {
                    app.status_message = Some(format!("Error resuming session: {e}"));
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use standup_api::types::CostInfo;
    use standup_core::{agents::AgentRole, phases::Phase};

    use super::*;

    fn test_app() -> App {
        App::default()
    }

    // -- handle_app_event tests --

    #[test]
    fn heartbeat_complete_spawns_next_when_autopilot_on() {
        let mut app = test_app();
        app.session_id = Some("sess-1".into());
        app.autopilot = true;
        app.beat_count = 0;

        let req = handle_app_event(&mut app, AppEvent::HeartbeatComplete);
        assert!(req.is_some());
        let req = req.unwrap();
        assert_eq!(req.session_id, "sess-1");
        assert!(req.interjection.is_none());
        assert_eq!(app.beat_count, 1);
    }

    #[test]
    fn heartbeat_complete_delivers_interjection() {
        let mut app = test_app();
        app.session_id = Some("sess-1".into());
        app.autopilot = true;
        app.beat_count = 2;
        app.user_interjection = Some("what about caching?".into());

        let req = handle_app_event(&mut app, AppEvent::HeartbeatComplete).unwrap();
        assert_eq!(req.interjection.as_deref(), Some("what about caching?"));
        assert!(app.user_interjection.is_none()); // consumed
    }

    #[test]
    fn heartbeat_complete_noop_when_autopilot_off() {
        let mut app = test_app();
        app.session_id = Some("sess-1".into());
        app.autopilot = false;

        let req = handle_app_event(&mut app, AppEvent::HeartbeatComplete);
        assert!(req.is_none());
    }

    #[test]
    fn heartbeat_complete_noop_when_no_session() {
        let mut app = test_app();
        app.autopilot = true;
        app.session_id = None;

        let req = handle_app_event(&mut app, AppEvent::HeartbeatComplete);
        assert!(req.is_none());
    }

    #[test]
    fn autopilot_paused_disables_autopilot() {
        let mut app = test_app();
        app.autopilot = true;

        handle_app_event(&mut app, AppEvent::AutopilotPaused { reason: "need input".into() });
        assert!(!app.autopilot);
        assert!(app.status_message.as_deref().unwrap().contains("paused"));
    }

    #[test]
    fn session_completed_disables_autopilot() {
        let mut app = test_app();
        app.autopilot = true;

        handle_app_event(&mut app, AppEvent::SessionCompleted);
        assert!(!app.autopilot);
        assert!(app.status_message.as_deref().unwrap().contains("complete"));
    }

    #[test]
    fn agent_stream_lifecycle_updates_app() {
        let mut app = test_app();

        handle_app_event(&mut app, AppEvent::AgentStreamStart { agent: AgentRole::Architect });
        assert!(app.streaming.is_some());

        handle_app_event(
            &mut app,
            AppEvent::AgentStreamChunk { agent: AgentRole::Architect, text: "hello".into() },
        );
        assert_eq!(app.streaming.as_ref().unwrap().partial_text, "hello");

        handle_app_event(
            &mut app,
            AppEvent::AgentStreamEnd {
                agent: AgentRole::Architect,
                cost: CostInfo {
                    model: "test".into(),
                    input_tokens: 0,
                    output_tokens: 0,
                    cost_usd: 0.01,
                },
            },
        );
        assert!(app.streaming.is_none());
        assert_eq!(app.messages.len(), 1);
        assert!((app.session_cost - 0.01).abs() < f64::EPSILON);
    }

    #[test]
    fn agent_stream_error_adds_system_message() {
        let mut app = test_app();
        app.start_streaming(AgentRole::Pm);

        handle_app_event(
            &mut app,
            AppEvent::AgentStreamError { agent: AgentRole::Pm, error: "timeout".into() },
        );
        assert!(app.streaming.is_none());
        assert!(app.messages.last().unwrap().content.contains("timeout"));
    }

    #[test]
    fn phase_transition_updates_phase() {
        let mut app = test_app();
        assert_eq!(app.phase, Phase::Discovery);

        handle_app_event(
            &mut app,
            AppEvent::PhaseTransition { from: Phase::Discovery, to: Phase::Rfc },
        );
        assert_eq!(app.phase, Phase::Rfc);
        assert_eq!(app.artifact_tab, ArtifactTab::Rfc);
    }

    #[test]
    fn phase_skip_updates_starting_phase() {
        let mut app = test_app();
        assert_eq!(app.starting_phase, Phase::Discovery);

        // Skipping from Discovery to UserStories
        handle_app_event(
            &mut app,
            AppEvent::PhaseTransition { from: Phase::Discovery, to: Phase::UserStories },
        );
        assert_eq!(app.phase, Phase::UserStories);
        assert_eq!(app.starting_phase, Phase::UserStories);
        assert_eq!(app.artifact_tab, ArtifactTab::Stories);
    }

    #[test]
    fn normal_phase_transition_does_not_update_starting_phase() {
        let mut app = test_app();
        // Simulate normal flow: Discovery → Rfc (not a skip, but normal advance)
        // First set starting_phase to Rfc to simulate a prior skip
        app.starting_phase = Phase::Rfc;
        app.phase = Phase::Rfc;

        // Normal advance from Rfc → UserStories should NOT change starting_phase
        handle_app_event(
            &mut app,
            AppEvent::PhaseTransition { from: Phase::Rfc, to: Phase::UserStories },
        );
        assert_eq!(app.phase, Phase::UserStories);
        assert_eq!(app.starting_phase, Phase::Rfc); // unchanged
    }

    #[test]
    fn phase_skip_to_rfc_updates_correctly() {
        let mut app = test_app();
        assert_eq!(app.starting_phase, Phase::Discovery);

        handle_app_event(
            &mut app,
            AppEvent::PhaseTransition { from: Phase::Discovery, to: Phase::Rfc },
        );
        assert_eq!(app.phase, Phase::Rfc);
        assert_eq!(app.starting_phase, Phase::Rfc);
        assert_eq!(app.artifact_tab, ArtifactTab::Rfc);
    }

    #[test]
    fn work_items_created_adds_message() {
        let mut app = test_app();
        handle_app_event(&mut app, AppEvent::WorkItemsCreated { count: 5 });
        assert!(app.messages.last().unwrap().content.contains("5 work items"));
    }

    #[test]
    fn artifact_drafted_adds_message() {
        let mut app = test_app();
        handle_app_event(
            &mut app,
            AppEvent::ArtifactDrafted {
                artifact_type: "rfc".into(),
                title: "Auth RFC".into(),
                content: "RFC content".into(),
            },
        );
        assert!(app.messages.last().unwrap().content.contains("Auth RFC"));
    }

    #[test]
    fn artifact_drafted_populates_tab_content() {
        let mut app = test_app();
        handle_app_event(
            &mut app,
            AppEvent::ArtifactDrafted {
                artifact_type: "prd".into(),
                title: "My PRD".into(),
                content: "PRD body text".into(),
            },
        );
        assert_eq!(app.artifact_contents[ArtifactTab::Prd.index()], "PRD body text");
        // Other tabs remain empty
        assert!(app.artifact_contents[ArtifactTab::Rfc.index()].is_empty());
    }

    #[test]
    fn artifact_updated_replaces_tab_content() {
        let mut app = test_app();
        app.artifact_contents[ArtifactTab::Rfc.index()] = "old rfc".into();
        handle_app_event(
            &mut app,
            AppEvent::ArtifactUpdated {
                artifact_type: "rfc".into(),
                content: "revised rfc".into(),
            },
        );
        assert_eq!(app.artifact_contents[ArtifactTab::Rfc.index()], "revised rfc");
    }

    #[test]
    fn artifact_event_unknown_type_no_panic() {
        let mut app = test_app();
        handle_app_event(
            &mut app,
            AppEvent::ArtifactDrafted {
                artifact_type: "unknown".into(),
                title: "x".into(),
                content: "y".into(),
            },
        );
        // All tabs remain empty
        for content in &app.artifact_contents {
            assert!(content.is_empty());
        }
    }

    // -- handle_submit tests --

    #[tokio::test]
    async fn submit_export_no_session_shows_error() {
        let db = backend::open_db_in_memory().unwrap();
        let (tx, _rx) = mpsc::unbounded_channel::<AppEvent>();
        let mut app = test_app();

        handle_submit(&mut app, &db, &tx, "/export".into(), vec![], None).await;
        assert!(app.status_message.as_deref().unwrap().contains("Error"));
    }

    #[tokio::test]
    async fn submit_export_with_session_exports() {
        let db = backend::open_db_in_memory().unwrap();
        let (tx, _rx) = mpsc::unbounded_channel::<AppEvent>();
        let mut app = test_app();

        backend::session_manager::start_session(&db, &mut app, "test").await.unwrap();
        let session_id = app.session_id.clone().unwrap();

        // Create an artifact to export
        {
            let conn = db.lock().await;
            standup_db::artifacts::create(
                &conn,
                &standup_db::artifacts::NewArtifact {
                    session_id: &session_id,
                    artifact_type: "prd",
                    title: "Test PRD",
                    content: "# PRD",
                    phase: "discovery",
                    created_by: "pm",
                    work_item_id: None,
                },
            )
            .unwrap();
        }

        handle_submit(&mut app, &db, &tx, "/export".into(), vec![], None).await;
        assert!(app.status_message.as_deref().unwrap().contains("Exported 1"));
    }

    #[tokio::test]
    async fn submit_next_phase_no_session_shows_error() {
        let db = backend::open_db_in_memory().unwrap();
        let (tx, _rx) = mpsc::unbounded_channel::<AppEvent>();
        let mut app = test_app();

        handle_submit(&mut app, &db, &tx, "/next-phase".into(), vec![], None).await;
        assert!(app.status_message.as_deref().unwrap().contains("Error"));
    }

    #[tokio::test]
    async fn submit_pause_disables_autopilot() {
        let db = backend::open_db_in_memory().unwrap();
        let (tx, _rx) = mpsc::unbounded_channel::<AppEvent>();
        let mut app = test_app();
        app.autopilot = true;

        handle_submit(&mut app, &db, &tx, "/pause".into(), vec![], None).await;
        assert!(!app.autopilot);
        assert!(app.status_message.as_deref().unwrap().contains("paused"));
    }

    // -- truncate_goal tests --

    #[test]
    fn truncate_goal_short_text() {
        assert_eq!(truncate_goal("Build a TUI"), "Build a TUI");
    }

    #[test]
    fn truncate_goal_exactly_80() {
        let text = "a".repeat(80);
        assert_eq!(truncate_goal(&text), text);
    }

    #[test]
    fn truncate_goal_over_80() {
        let text = "a".repeat(100);
        let result = truncate_goal(&text);
        assert_eq!(result.len(), 80);
        assert!(result.ends_with("..."));
    }

    #[test]
    fn truncate_goal_multiline() {
        let text = "First line\nSecond line with more detail";
        assert_eq!(truncate_goal(text), "First line");
    }

    // -- handle_nav_mode tests --

    #[test]
    fn nav_mode_i_enters_input() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut app = test_app();
        app.input_mode = false;
        handle_nav_mode(&mut app, KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        assert!(app.input_mode);
    }

    #[test]
    fn nav_mode_enter_enters_input() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut app = test_app();
        app.input_mode = false;
        handle_nav_mode(&mut app, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.input_mode);
    }

    #[test]
    fn nav_mode_slash_enters_input_with_slash() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut app = test_app();
        app.input_mode = false;
        handle_nav_mode(&mut app, KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
        assert!(app.input_mode);
        assert_eq!(app.input, "/");
        assert_eq!(app.cursor_pos, 1);
    }

    #[test]
    fn nav_mode_tab_switches_focus() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut app = test_app();
        app.input_mode = false;
        assert_eq!(app.focus, crate::app::FocusPanel::Chat);
        handle_nav_mode(&mut app, KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert_eq!(app.focus, crate::app::FocusPanel::Artifacts);
        handle_nav_mode(&mut app, KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert_eq!(app.focus, crate::app::FocusPanel::Chat);
    }

    // -- handle_app_event: additional coverage --

    #[test]
    fn agent_stream_end_zero_cost_message() {
        let mut app = test_app();
        app.start_streaming(AgentRole::Pm);
        app.append_stream_chunk("response");

        handle_app_event(
            &mut app,
            AppEvent::AgentStreamEnd {
                agent: AgentRole::Pm,
                cost: CostInfo {
                    model: "test".into(),
                    input_tokens: 0,
                    output_tokens: 0,
                    cost_usd: 0.0,
                },
            },
        );
        // Zero-cost should use the simpler message format
        let msg = app.status_message.as_deref().unwrap();
        assert!(msg.contains("responded"));
        assert!(!msg.contains('$'));
    }

    #[test]
    fn agent_stream_end_with_cost_shows_amount() {
        let mut app = test_app();
        app.start_streaming(AgentRole::Architect);
        app.append_stream_chunk("text");

        handle_app_event(
            &mut app,
            AppEvent::AgentStreamEnd {
                agent: AgentRole::Architect,
                cost: CostInfo {
                    model: "test".into(),
                    input_tokens: 0,
                    output_tokens: 50,
                    cost_usd: 0.005,
                },
            },
        );
        let msg = app.status_message.as_deref().unwrap();
        assert!(msg.contains("$0.005"));
    }

    // -- toggle_autopilot tests --

    #[tokio::test]
    async fn toggle_autopilot_enable_without_session() {
        let db = backend::open_db_in_memory().unwrap();
        let (tx, _rx) = mpsc::unbounded_channel::<AppEvent>();
        let mut app = test_app();
        app.autopilot = false;

        toggle_autopilot(&mut app, &db, &tx, None);
        assert!(!app.autopilot, "Should not enable without session");
        assert!(app.status_message.as_deref().unwrap().contains("No active session"));
    }

    #[tokio::test]
    async fn toggle_autopilot_disable() {
        let db = backend::open_db_in_memory().unwrap();
        let (tx, _rx) = mpsc::unbounded_channel::<AppEvent>();
        let mut app = test_app();
        app.autopilot = true;

        toggle_autopilot(&mut app, &db, &tx, None);
        assert!(!app.autopilot);
        assert!(app.status_message.as_deref().unwrap().contains("disabled"));
    }

    // -- open_session_picker tests --

    #[tokio::test]
    async fn open_session_picker_empty() {
        let db = backend::open_db_in_memory().unwrap();
        let mut app = test_app();

        open_session_picker(&mut app, &db).await;
        assert!(app.show_session_picker);
        assert!(app.session_list.is_empty());
    }

    // -- handle_session_picker tests --

    #[tokio::test]
    async fn session_picker_esc_closes() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let db = backend::open_db_in_memory().unwrap();
        let mut app = test_app();
        app.show_session_picker = true;

        handle_session_picker(&mut app, &db, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)).await;
        assert!(!app.show_session_picker);
    }

    #[tokio::test]
    async fn session_picker_navigation() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let db = backend::open_db_in_memory().unwrap();
        let mut app = test_app();
        app.show_session_picker = true;
        app.session_list = vec![
            crate::app::SessionEntry {
                id: "s1".into(),
                goal: "Goal 1".into(),
                phase: "Discovery".into(),
                updated_at: "2026-01-01".into(),
            },
            crate::app::SessionEntry {
                id: "s2".into(),
                goal: "Goal 2".into(),
                phase: "RFC".into(),
                updated_at: "2026-01-02".into(),
            },
        ];
        app.session_picker_selected = 0;

        // Move down
        handle_session_picker(&mut app, &db, KeyEvent::new(KeyCode::Down, KeyModifiers::NONE))
            .await;
        assert_eq!(app.session_picker_selected, 1);

        // Move down again — should stay at end
        handle_session_picker(&mut app, &db, KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE))
            .await;
        assert_eq!(app.session_picker_selected, 1);

        // Move up
        handle_session_picker(&mut app, &db, KeyEvent::new(KeyCode::Up, KeyModifiers::NONE)).await;
        assert_eq!(app.session_picker_selected, 0);

        // Move up again — should stay at 0
        handle_session_picker(&mut app, &db, KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE))
            .await;
        assert_eq!(app.session_picker_selected, 0);
    }

    // -- Wildcard arm test --

    #[test]
    fn unhandled_event_ignored() {
        let mut app = test_app();
        let req = handle_app_event(
            &mut app,
            AppEvent::RoutingDecision { speakers: vec![], pm_commentary: None },
        );
        assert!(req.is_none());
    }
}
