use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};
use team_core::agents::AgentRole;

use crate::app::App;

/// Render the input bar with text input and optional autocomplete popup.
pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Cyan))
        .title(" > ")
        .title_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 || inner.width == 0 {
        return;
    }

    // Render input text with cursor
    let before_cursor = &app.input[..app.cursor_pos];
    let cursor_char = app.input.get(app.cursor_pos..=app.cursor_pos).unwrap_or(" ");
    let after_cursor =
        if app.cursor_pos < app.input.len() { &app.input[app.cursor_pos + 1..] } else { "" };

    let line = Line::from(vec![
        Span::styled(before_cursor, Style::default().fg(Color::White)),
        Span::styled(cursor_char, Style::default().fg(Color::Black).bg(Color::White)),
        Span::styled(after_cursor, Style::default().fg(Color::White)),
    ]);

    let paragraph = Paragraph::new(line);
    frame.render_widget(paragraph, inner);

    // Render mention badges
    if !app.mentions.is_empty() {
        let mentions_str: String = app
            .mentions
            .iter()
            .map(|r| format!("@{}", r.mention_name()))
            .collect::<Vec<_>>()
            .join(" ");
        #[allow(clippy::cast_possible_truncation)]
        let badge_width = mentions_str.len() as u16 + 2;
        if inner.width > badge_width {
            let badge_area = Rect {
                x: inner.x + inner.width - badge_width,
                y: inner.y,
                width: badge_width,
                height: 1,
            };
            let badge = Paragraph::new(Span::styled(
                format!(" {mentions_str} "),
                Style::default().fg(Color::Cyan).add_modifier(Modifier::DIM),
            ));
            frame.render_widget(badge, badge_area);
        }
    }

    // Render autocomplete popup above the input bar
    if app.show_autocomplete {
        render_autocomplete(frame, app, area);
    }
}

fn render_autocomplete(frame: &mut Frame, app: &App, input_area: Rect) {
    let options = AgentRole::all_mention_names();
    #[allow(clippy::cast_possible_truncation)]
    let popup_height = options.len() as u16 + 2; // +2 for border
    let popup_width = 20u16;

    // Position popup above the input bar
    let popup_area = Rect {
        x: input_area.x + 1,
        y: input_area.y.saturating_sub(popup_height),
        width: popup_width.min(input_area.width),
        height: popup_height,
    };

    // Clear the area behind the popup
    frame.render_widget(Clear, popup_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Cyan))
        .title(" Mention ");

    let inner = block.inner(popup_area);
    frame.render_widget(block, popup_area);

    let lines: Vec<Line> = options
        .iter()
        .enumerate()
        .map(|(i, (role, name))| {
            let style = if i == app.autocomplete_selected {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default().fg(Color::White)
            };
            Line::from(Span::styled(format!(" @{name:<8} {}", role.display_name()), style))
        })
        .collect();

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}
