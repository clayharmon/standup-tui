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
        let role_prefix = format!("[{}] ", msg.role);

        // Role prefix on its own line
        lines.push(Line::from(Span::styled(
            role_prefix,
            Style::default().fg(role_color).add_modifier(Modifier::BOLD),
        )));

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
