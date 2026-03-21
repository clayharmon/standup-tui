use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use standup_core::phases::Phase;

use crate::app::App;

/// Render the status bar with phase breadcrumb and cost.
pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let mut spans = Vec::new();

    // Phase breadcrumb
    spans.push(Span::styled(" ", Style::default()));
    for (i, phase) in Phase::ALL.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" > ", Style::default().fg(Color::DarkGray)));
        }

        let style = if *phase == app.phase {
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
        } else if *phase < app.starting_phase {
            // Skipped phase
            Style::default().fg(Color::DarkGray).add_modifier(Modifier::CROSSED_OUT)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        spans.push(Span::styled(phase.display_name(), style));
    }

    // Cost display (right-aligned)
    let cost_str = format!("${:.2}", app.session_cost);
    let cost_width = cost_str.len() + 2; // padding
    let breadcrumb_width: usize = spans.iter().map(|s| s.content.len()).sum();
    #[allow(clippy::cast_possible_truncation)]
    let gap = area.width.saturating_sub(breadcrumb_width as u16 + cost_width as u16);
    if gap > 0 {
        spans.push(Span::styled(" ".repeat(gap as usize), Style::default()));
    }
    spans.push(Span::styled(format!(" {cost_str} "), Style::default().fg(Color::Green)));

    // Status message if present
    if let Some(ref msg) = app.status_message {
        spans.clear();
        spans.push(Span::styled(format!(" {msg}"), Style::default().fg(Color::Yellow)));
    }

    let line = Line::from(spans);
    let paragraph = Paragraph::new(line);
    frame.render_widget(paragraph, area);
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};

    use super::*;

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        let buf = terminal.backend().buffer().clone();
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn status_bar_shows_phase_breadcrumb() {
        let backend = TestBackend::new(80, 1);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::default(); // Discovery phase

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("Discovery"), "Should show Discovery phase");
        assert!(content.contains("RFC"), "Should show RFC phase");
        assert!(content.contains("User Stories"), "Should show User Stories phase");
        assert!(content.contains("Implementation Plan"), "Should show Implementation Plan phase");
    }

    #[test]
    fn status_bar_shows_cost() {
        let backend = TestBackend::new(80, 1);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.session_cost = 1.23;

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("$1.23"), "Should show formatted cost");
    }

    #[test]
    fn status_bar_current_phase_is_cyan() {
        let backend = TestBackend::new(80, 1);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::default(); // Discovery is current

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        // Find a cell in the "Discovery" text area — the first non-space content after leading space
        let buf = terminal.backend().buffer();
        // Discovery starts after the leading space " "
        let cell = &buf[(1, 0)];
        assert_eq!(cell.fg, Color::Cyan, "Current phase should be Cyan");
    }

    #[test]
    fn status_bar_skipped_phase_is_crossed_out() {
        let backend = TestBackend::new(80, 1);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.phase = Phase::Rfc;
        app.starting_phase = Phase::Rfc;

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        // Discovery should be crossed out (DarkGray + CROSSED_OUT)
        let buf = terminal.backend().buffer();
        let cell = &buf[(1, 0)]; // "D" of "Discovery"
        assert_eq!(cell.fg, Color::DarkGray);
        assert!(
            cell.modifier.contains(Modifier::CROSSED_OUT),
            "Skipped phase should be crossed out"
        );
    }

    #[test]
    fn status_message_replaces_breadcrumb() {
        let backend = TestBackend::new(80, 1);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.status_message = Some("Session exported!".to_string());

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("Session exported!"), "Should show status message");
        assert!(!content.contains("Discovery"), "Breadcrumb should be replaced");
    }
}
