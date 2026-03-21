mod artifact_panel;
mod chat_panel;
pub mod input_bar;
mod session_picker;
mod status_bar;
mod top_bar;

use ratatui::{
    Frame,
    layout::{Constraint, Layout},
};

use crate::app::App;

/// Render the entire application UI.
pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let input_h = input_bar::input_height(app.input.len(), area.width);

    // Main vertical layout: top bar | content | input bar | status bar
    let chunks = Layout::vertical([
        Constraint::Length(9), // agent avatars (12px tall sprites = 6 rows + border + title)
        Constraint::Min(8),    // main content
        Constraint::Length(input_h), // input bar (grows with text wrapping)
        Constraint::Length(1), // status bar
    ])
    .split(area);

    // Top bar with agent avatars
    top_bar::render(frame, app, chunks[0]);

    // Main content: artifacts (left) | chat (right)
    let content_chunks =
        Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)])
            .split(chunks[1]);

    artifact_panel::render(frame, app, content_chunks[0]);
    chat_panel::render(frame, app, content_chunks[1]);

    // Input bar
    input_bar::render(frame, app, chunks[2]);

    // Status bar
    status_bar::render(frame, app, chunks[3]);

    // Session picker overlay (rendered on top of everything)
    if app.show_session_picker {
        session_picker::render(frame, app);
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};

    use super::*;

    #[test]
    fn full_render_does_not_panic() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::default();

        terminal
            .draw(|frame| {
                render(frame, &app);
            })
            .unwrap();
    }

    #[test]
    fn full_render_with_session_picker() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.show_session_picker = true;

        terminal
            .draw(|frame| {
                render(frame, &app);
            })
            .unwrap();
    }

    #[test]
    fn full_render_small_terminal() {
        let backend = TestBackend::new(40, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::default();

        terminal
            .draw(|frame| {
                render(frame, &app);
            })
            .unwrap();
    }
}
