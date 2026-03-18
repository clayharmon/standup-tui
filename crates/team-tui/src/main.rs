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

use crate::{
    actions::parse_command,
    app::App,
    handlers::input::{InputAction, handle_key},
};

const TICK_RATE: Duration = Duration::from_millis(100);

#[cfg_attr(coverage_nightly, coverage(off))]
fn main() -> anyhow::Result<()> {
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

    // Run the app
    let mut app = App::new();
    let result = run_app(&mut terminal, &mut app);

    // Restore terminal
    disable_raw_mode().context("disabling raw mode")?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen).context("leaving alternate screen")?;
    terminal.show_cursor().context("showing cursor")?;

    result
}

#[cfg_attr(coverage_nightly, coverage(off))]
fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> anyhow::Result<()> {
    loop {
        terminal.draw(|f| ui::render(f, app))?;

        if ct_event::poll(TICK_RATE)? {
            if let Event::Key(key) = ct_event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                match handle_key(app, key) {
                    InputAction::Submit(text, mentions) => {
                        // Check for slash commands first
                        if let Some(ref action) = parse_command(&text) {
                            handle_action(app, action);
                        } else {
                            app.push_message("You", &text, true);
                            app.status_message = if mentions.is_empty() {
                                Some("Message sent — awaiting agent responses...".into())
                            } else {
                                let names: Vec<&str> =
                                    mentions.iter().map(|m| m.mention_name()).collect();
                                Some(format!(
                                    "Message sent to {} — awaiting responses...",
                                    names.join(", ")
                                ))
                            };
                            // TODO: wire to orchestrator for routing and agent invocation
                        }
                    }
                    InputAction::Quit => break,
                    InputAction::None => {
                        if app.input.is_empty() {
                            handlers::navigation::handle_scroll(app, key);
                        }
                    }
                }
            }
        } else {
            app.tick_animation();
        }

        if app.should_quit {
            break;
        }
    }

    Ok(())
}

fn handle_action(app: &mut App, action: &actions::Action) {
    match action {
        actions::Action::NextPhase => {
            app.status_message =
                Some(format!("Phase transition: {} — not yet connected to backend", app.phase));
        }
        actions::Action::Export => {
            app.status_message = Some("Export — not yet connected to backend".into());
        }
        actions::Action::Quit => {
            app.should_quit = true;
        }
        actions::Action::None
        | actions::Action::SendMessage { .. }
        | actions::Action::StartSession { .. } => {}
    }
}
