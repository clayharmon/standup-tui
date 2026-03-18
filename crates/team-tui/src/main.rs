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

    // Handle --reroll flag
    let reroll = std::env::args().any(|a| a == "--reroll");
    let sprite_theme = compute_sprite_theme(reroll)?;
    tracing::info!(sprite_theme, "team starting up");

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
    let mut app = App::new(sprite_theme);

    // Show welcome message — session starts on first user message
    app.push_message(
        "System",
        "Welcome! Type your project goal to start a planning session.",
        false,
    );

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

                        if app.show_session_picker {
                            handle_session_picker(app, db, key).await;
                        } else if !app.input_mode {
                            handle_nav_mode(app, key);
                        } else {
                            match handle_key(app, key) {
                                InputAction::Submit(text, mentions) => {
                                    match parse_command(&text) {
                                        Some(actions::Action::Resume) => {
                                            open_session_picker(app, db).await;
                                        }
                                        Some(_action) => {
                                            handle_action(app);
                                        }
                                        None => {
                                            // Auto-start session on first message
                                            if app.session_id.is_none() {
                                                let goal = truncate_goal(&text);
                                                if let Err(e) =
                                                    backend::session_manager::start_session(
                                                        db, app, &goal,
                                                    )
                                                    .await
                                                {
                                                    app.status_message =
                                                        Some(format!("Error: {e}"));
                                                    continue;
                                                }
                                            }

                                            if let Some(sid) = app.session_id.clone() {
                                                app.push_message("You", &text, true);
                                                app.status_message =
                                                    Some("Thinking...".into());

                                                let tx = event_tx.clone();
                                                let db_clone = db.clone();
                                                let phase = app.phase;
                                                tokio::spawn(
                                                    backend::discussion::run_discussion(
                                                        db_clone, tx, sid, phase, text,
                                                        mentions,
                                                    ),
                                                );
                                            }
                                        }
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

    let project_dir = team_core::config::Config::project_dir()?;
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
