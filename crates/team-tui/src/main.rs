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
    app::App,
    event::AppEvent,
    handlers::input::{InputAction, handle_key},
};

const TICK_RATE: Duration = Duration::from_millis(100);

#[cfg_attr(coverage_nightly, coverage(off))]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Set up file-based logging (tail -f .team/team.log to debug)
    let project_dir = team_core::config::Config::project_dir()?;
    let log_file =
        std::fs::File::create(project_dir.join("team.log")).context("creating log file")?;
    tracing_subscriber::fmt()
        .with_writer(log_file)
        .with_ansi(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("team=info")),
        )
        .init();

    tracing::info!("team starting up");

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

    // Open per-repo database at .team/team.db
    let db = backend::open_db().context("opening database")?;

    // Create event channel for async agent streaming
    let (event_tx, event_rx) = mpsc::unbounded_channel::<AppEvent>();

    // Run the app
    let mut app = App::new();

    // Auto-start a session
    backend::session_manager::start_session(&db, &mut app, "New planning session")
        .await
        .context("starting initial session")?;

    let result = run_app(&mut terminal, &mut app, &db, event_tx, event_rx).await;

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

                        match handle_key(app, key) {
                            InputAction::Submit(text, mentions) => {
                                if let Some(ref action) = parse_command(&text) {
                                    handle_action(app);
                                    let _ = action;
                                } else if let Some(sid) = app.session_id.clone() {
                                    app.push_message("You", &text, true);
                                    app.status_message = Some("Thinking...".into());

                                    // Spawn background discussion task
                                    let tx = event_tx.clone();
                                    let db_clone = db.clone();
                                    let phase = app.phase;
                                    tokio::spawn(backend::discussion::run_discussion(
                                        db_clone, tx, sid, phase, text, mentions,
                                    ));
                                } else {
                                    app.status_message = Some("No active session".into());
                                }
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
                // Animation tick on timeout
                app.tick_animation();
            }
            // Receive async events from agent tasks
            Some(event) = event_rx.recv() => {
                handle_app_event(app, event);
            }
        }

        if app.should_quit {
            break;
        }
    }

    Ok(())
}

fn handle_app_event(app: &mut App, event: AppEvent) {
    match event {
        AppEvent::AgentStreamStart { agent } => {
            app.start_streaming(agent);
        }
        AppEvent::AgentStreamChunk { text, .. } => {
            app.append_stream_chunk(&text);
        }
        AppEvent::AgentStreamEnd { agent, cost } => {
            app.finish_streaming();
            app.session_cost += cost.cost_usd;
            app.status_message = if cost.cost_usd > 0.0001 {
                Some(format!("{} responded (${:.4})", agent.display_name(), cost.cost_usd))
            } else {
                Some(format!("{} responded", agent.display_name()))
            };
        }
        AppEvent::AgentStreamError { agent, error } => {
            app.finish_streaming();
            app.push_message(
                "System",
                &format!("Error from {}: {error}", agent.display_name()),
                false,
            );
        }
        AppEvent::PhaseTransition { to, .. } => {
            app.phase = to;
            app.push_message("System", &format!("Advanced to phase: {to}"), false);
        }
        AppEvent::ArtifactUpdated { artifact_type } => {
            app.status_message = Some(format!("Artifact updated: {artifact_type}"));
        }
        _ => {}
    }
}

fn handle_action(app: &mut App) {
    app.status_message = Some("Command received".into());
}
