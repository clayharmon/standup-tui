use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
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

    // Render completed messages with markdown support
    for msg in &app.messages {
        let role_color = if msg.is_user { Color::White } else { role_color(&msg.role) };

        // Role prefix + timestamp + token count on one line
        let mut header_spans = vec![Span::styled(
            format!("[{}] ", msg.role),
            Style::default().fg(role_color).add_modifier(Modifier::BOLD),
        )];
        header_spans.push(Span::styled(&msg.timestamp, Style::default().fg(Color::DarkGray)));
        if msg.output_tokens > 0 {
            header_spans.push(Span::styled(
                format!("  {}tok", msg.output_tokens),
                Style::default().fg(Color::DarkGray),
            ));
        }
        lines.push(Line::from(header_spans));

        // Render markdown content
        let md_lines = render_markdown(&msg.content);
        lines.extend(md_lines);
        lines.push(Line::from(""));
    }

    // Render streaming message (no markdown — it's still arriving)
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

    // Add padding at the bottom so the last message sits visibly above the input bar.
    // We use half the visible height so new messages land near the middle of the panel.
    let pad = (inner.height / 2).max(3);
    for _ in 0..pad {
        lines.push(Line::from(""));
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

    let paragraph =
        Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false }).scroll((scroll, 0));
    frame.render_widget(paragraph, inner);
}

/// Parse markdown text into styled ratatui Lines.
fn render_markdown(text: &str) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut current_spans: Vec<Span<'static>> = Vec::new();
    let mut style_stack: Vec<Style> = vec![Style::default().fg(Color::Gray)];

    let parser = Parser::new_ext(text, Options::all());

    for event in parser {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    flush_line(&mut lines, &mut current_spans);
                    let color = match level {
                        pulldown_cmark::HeadingLevel::H1 => Color::White,
                        pulldown_cmark::HeadingLevel::H2 => Color::Cyan,
                        _ => Color::Blue,
                    };
                    style_stack.push(Style::default().fg(color).add_modifier(Modifier::BOLD));
                }
                Tag::Strong => {
                    let base = current_style(&style_stack);
                    style_stack.push(base.add_modifier(Modifier::BOLD));
                }
                Tag::Emphasis => {
                    let base = current_style(&style_stack);
                    style_stack.push(base.add_modifier(Modifier::ITALIC));
                }
                Tag::CodeBlock(_) => {
                    flush_line(&mut lines, &mut current_spans);
                    style_stack.push(Style::default().fg(Color::Green));
                }
                Tag::Item => {
                    flush_line(&mut lines, &mut current_spans);
                    current_spans.push(Span::styled("  • ", Style::default().fg(Color::DarkGray)));
                }
                Tag::Paragraph => {
                    flush_line(&mut lines, &mut current_spans);
                }
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Heading(_) | TagEnd::CodeBlock => {
                    style_stack.pop();
                    flush_line(&mut lines, &mut current_spans);
                }
                TagEnd::Strong | TagEnd::Emphasis => {
                    style_stack.pop();
                }
                TagEnd::Paragraph => {
                    flush_line(&mut lines, &mut current_spans);
                }
                _ => {}
            },
            Event::Text(t) => {
                let style = current_style(&style_stack);
                // Split text on newlines to preserve line breaks
                for (i, part) in t.split('\n').enumerate() {
                    if i > 0 {
                        flush_line(&mut lines, &mut current_spans);
                    }
                    if !part.is_empty() {
                        current_spans.push(Span::styled(part.to_string(), style));
                    }
                }
            }
            Event::Code(code) => {
                current_spans
                    .push(Span::styled(format!("`{code}`"), Style::default().fg(Color::Green)));
            }
            Event::SoftBreak => {
                current_spans.push(Span::raw(" "));
            }
            Event::HardBreak => {
                flush_line(&mut lines, &mut current_spans);
            }
            _ => {}
        }
    }

    flush_line(&mut lines, &mut current_spans);
    lines
}

fn current_style(stack: &[Style]) -> Style {
    stack.last().copied().unwrap_or_default()
}

fn flush_line(lines: &mut Vec<Line<'static>>, spans: &mut Vec<Span<'static>>) {
    if !spans.is_empty() {
        lines.push(Line::from(std::mem::take(spans)));
    }
}

fn role_color(role: &str) -> Color {
    match role {
        "PM" => Color::Cyan,
        "UX" => Color::Magenta,
        "Architect" => Color::Blue,
        "Sr. Dev" => Color::Green,
        "Jr. Dev" => Color::Yellow,
        "QE" => Color::Red,
        _ => Color::White,
    }
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};

    use super::*;

    #[test]
    fn chat_renders_timestamp_and_tokens() {
        let backend = TestBackend::new(60, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.messages.push(crate::app::ChatMessage {
            role: "PM".to_string(),
            content: "Hello team".to_string(),
            is_user: false,
            timestamp: "14:30".to_string(),
            output_tokens: 256,
        });

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        let buffer = terminal.backend().buffer().clone();
        let content = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        assert!(content.contains("[PM]"), "Missing role prefix");
        assert!(content.contains("14:30"), "Missing timestamp");
        assert!(content.contains("256tok"), "Missing token count");
        assert!(content.contains("Hello team"), "Missing message content");
    }

    #[test]
    fn chat_hides_tokens_for_user_messages() {
        let backend = TestBackend::new(60, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.messages.push(crate::app::ChatMessage {
            role: "You".to_string(),
            content: "My message".to_string(),
            is_user: true,
            timestamp: "14:31".to_string(),
            output_tokens: 0,
        });

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        let buffer = terminal.backend().buffer().clone();
        let content = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        assert!(content.contains("14:31"), "Missing timestamp on user message");
        assert!(!content.contains("tok"), "User messages should not show token count");
    }
}
