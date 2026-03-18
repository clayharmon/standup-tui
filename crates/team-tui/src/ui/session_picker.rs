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
