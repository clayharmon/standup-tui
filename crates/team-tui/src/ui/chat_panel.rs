use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};

use crate::app::{App, FocusPanel};

/// Render the chat panel with message history and streaming indicator.
pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let border_color = if app.focus == FocusPanel::Chat { Color::Cyan } else { Color::DarkGray };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(" Chat ")
        .title_style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 || inner.width == 0 {
        return;
    }

    let mut lines: Vec<Line> = Vec::new();

    // Render completed messages, splitting on newlines
    for msg in &app.messages {
        let role_color = if msg.is_user { Color::White } else { role_color(&msg.role) };
        let role_prefix = format!("[{}] ", msg.role);

        for (i, text_line) in msg.content.split('\n').enumerate() {
            if i == 0 {
                let role_span = Span::styled(
                    role_prefix.clone(),
                    Style::default().fg(role_color).add_modifier(Modifier::BOLD),
                );
                let content_span =
                    Span::styled(text_line.to_string(), Style::default().fg(Color::Gray));
                lines.push(Line::from(vec![role_span, content_span]));
            } else {
                let content_span =
                    Span::styled(text_line.to_string(), Style::default().fg(Color::Gray));
                lines.push(Line::from(content_span));
            }
        }
        lines.push(Line::from(""));
    }

    // Render streaming message
    if let Some(ref streaming) = app.streaming {
        let role_span = Span::styled(
            format!("[{}] ", streaming.agent.display_name()),
            Style::default()
                .fg(role_color(streaming.agent.display_name()))
                .add_modifier(Modifier::BOLD),
        );
        let text_span = Span::styled(&streaming.partial_text, Style::default().fg(Color::Gray));
        let cursor_span =
            Span::styled("_", Style::default().fg(Color::White).add_modifier(Modifier::SLOW_BLINK));
        lines.push(Line::from(vec![role_span, text_span, cursor_span]));
    }

    // Empty state
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "Start a conversation to begin planning...",
            Style::default().fg(Color::DarkGray),
        )));
    }

    // Count visual lines after wrapping to auto-scroll correctly
    let inner_width = inner.width as usize;
    #[allow(clippy::cast_possible_truncation)]
    let visual_lines: u16 = lines
        .iter()
        .map(|line| {
            let char_width: usize = line.spans.iter().map(|s| s.content.len()).sum();
            let w = inner_width.max(1);
            char_width.max(1).div_ceil(w) as u16
        })
        .sum();
    let visible = inner.height;
    let auto_bottom = visual_lines.saturating_sub(visible);
    let scroll = auto_bottom.saturating_sub(app.chat_scroll);

    let paragraph = Paragraph::new(lines).wrap(Wrap { trim: false }).scroll((scroll, 0));
    frame.render_widget(paragraph, inner);
}

fn role_color(role: &str) -> Color {
    match role {
        "PM" => Color::Cyan,
        "UX" => Color::Magenta,
        "Architect" => Color::Blue,
        "Sr. Dev" => Color::Green,
        "Jr. Dev 1" => Color::Yellow,
        "Jr. Dev 2" => Color::Red,
        _ => Color::White,
    }
}
