use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Row, Table},
};

use crate::app::App;

/// Render the session picker overlay centered on screen.
pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let popup_width = (area.width * 3 / 4).clamp(40, 80);
    #[allow(clippy::cast_possible_truncation)]
    let popup_height = (app.session_list.len() as u16 + 4).clamp(5, area.height.saturating_sub(4));

    let popup_area = centered_rect(popup_width, popup_height, area);

    frame.render_widget(Clear, popup_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Cyan))
        .title(" Resume Session ")
        .title_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD));

    if app.session_list.is_empty() {
        let inner = block.inner(popup_area);
        frame.render_widget(block, popup_area);
        let msg = Paragraph::new(Line::from(Span::styled(
            "No sessions found",
            Style::default().fg(Color::DarkGray),
        )));
        frame.render_widget(msg, inner);
        return;
    }

    let inner = block.inner(popup_area);
    frame.render_widget(block, popup_area);

    let header = Row::new(vec!["", "Goal", "Phase", "Updated"])
        .style(Style::default().fg(Color::DarkGray).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = app
        .session_list
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let marker = if i == app.session_picker_selected { ">" } else { " " };
            let style = if i == app.session_picker_selected {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default().fg(Color::White)
            };
            Row::new(vec![
                marker.to_string(),
                truncate(&entry.goal, 40),
                entry.phase.clone(),
                format_timestamp(&entry.updated_at),
            ])
            .style(style)
        })
        .collect();

    let widths = [
        Constraint::Length(1),
        Constraint::Min(20),
        Constraint::Length(12),
        Constraint::Length(12),
    ];

    let table = Table::new(rows, widths).header(header);
    frame.render_widget(table, inner);
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect { x, y, width: width.min(area.width), height: height.min(area.height) }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max { s.to_string() } else { format!("{}...", &s[..max - 3]) }
}

fn format_timestamp(ts: &str) -> String {
    // Timestamps are "YYYY-MM-DD HH:MM:SS", show just the date part
    ts.split(' ').next().unwrap_or(ts).to_string()
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};

    use super::*;
    use crate::app::SessionEntry;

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
    fn session_picker_empty_shows_no_sessions() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.show_session_picker = true;
        app.session_list = vec![];

        terminal
            .draw(|frame| {
                render(frame, &app);
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("No sessions found"), "Should show empty message");
    }

    #[test]
    fn session_picker_shows_sessions() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.show_session_picker = true;
        app.session_list = vec![
            SessionEntry {
                id: "s1".to_string(),
                goal: "Build a widget".to_string(),
                phase: "Discovery".to_string(),
                updated_at: "2026-03-20 10:30:00".to_string(),
            },
            SessionEntry {
                id: "s2".to_string(),
                goal: "Fix the bug".to_string(),
                phase: "RFC".to_string(),
                updated_at: "2026-03-19 14:00:00".to_string(),
            },
        ];
        app.session_picker_selected = 0;

        terminal
            .draw(|frame| {
                render(frame, &app);
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("Build a widget"), "Should show first session goal");
        assert!(content.contains("Fix the bug"), "Should show second session goal");
        assert!(content.contains("Discovery"), "Should show phase");
        assert!(content.contains("2026-03-20"), "Should show formatted date");
    }

    #[test]
    fn session_picker_selected_has_marker() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.show_session_picker = true;
        app.session_list = vec![SessionEntry {
            id: "s1".to_string(),
            goal: "Build a widget".to_string(),
            phase: "Discovery".to_string(),
            updated_at: "2026-03-20 10:30:00".to_string(),
        }];
        app.session_picker_selected = 0;

        terminal
            .draw(|frame| {
                render(frame, &app);
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains('>'), "Selected row should have > marker");
    }

    #[test]
    fn centered_rect_stays_in_bounds() {
        let area = Rect { x: 0, y: 0, width: 80, height: 24 };
        let r = centered_rect(40, 10, area);
        assert_eq!(r.width, 40);
        assert_eq!(r.height, 10);
        assert_eq!(r.x, 20); // centered
        assert_eq!(r.y, 7); // centered
    }

    #[test]
    fn centered_rect_clamps_to_area() {
        let area = Rect { x: 0, y: 0, width: 20, height: 10 };
        let r = centered_rect(40, 20, area);
        assert_eq!(r.width, 20); // clamped
        assert_eq!(r.height, 10); // clamped
    }

    #[test]
    fn truncate_short_string() {
        assert_eq!(truncate("hello", 10), "hello");
    }

    #[test]
    fn truncate_long_string() {
        assert_eq!(truncate("hello world this is long", 10), "hello w...");
    }

    #[test]
    fn format_timestamp_extracts_date() {
        assert_eq!(format_timestamp("2026-03-20 10:30:00"), "2026-03-20");
    }

    #[test]
    fn format_timestamp_no_space() {
        assert_eq!(format_timestamp("2026-03-20"), "2026-03-20");
    }
}
