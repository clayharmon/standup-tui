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

    // Use ratatui's own line_count to match its word-wrapping exactly
    let paragraph = Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false });
    #[allow(clippy::cast_possible_truncation)]
    let visual_lines = paragraph.line_count(inner.width) as u16;
    let visible = inner.height;
    let auto_bottom = visual_lines.saturating_sub(visible);
    let scroll = auto_bottom.saturating_sub(app.chat_scroll);

    let paragraph = paragraph.scroll((scroll, 0));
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

    #[test]
    fn long_wrapped_message_bottom_visible() {
        // Use a narrow terminal so word-wrap produces more lines than naive byte/width division.
        // With width 30 (inner ~28), short words wrap inefficiently: "word1 word2 word3..."
        // produces more visual lines than ceil(byte_count / width).
        let backend = TestBackend::new(30, 15);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();

        // Build a message with many short words that word-wrap poorly
        let words: Vec<&str> = (0..30).map(|_| "word").collect();
        let long_text = words.join(" ");
        app.messages.push(crate::app::ChatMessage {
            role: "Architect".to_string(),
            content: long_text,
            is_user: false,
            timestamp: "15:00".to_string(),
            output_tokens: 100,
        });

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        let buffer = terminal.backend().buffer().clone();
        // Extract the last few visible lines (above the bottom border)
        let last_lines: String = ((buffer.area.height - 4)..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        // The bottom padding should be visible, meaning the message content
        // ends above it (i.e., we scrolled far enough to show the bottom).
        // If scrolling is broken, the bottom padding never appears and
        // content is cut off mid-message.
        // With correct scrolling, the last visible lines should be the
        // padding area (empty) rather than still showing "word" content.
        let visible_words = last_lines.matches("word").count();
        assert!(
            visible_words <= 4,
            "Bottom of chat should show padding, not still be mid-message ({visible_words} 'word' occurrences in last 4 rows)"
        );
    }

    #[test]
    fn chat_empty_shows_placeholder() {
        let backend = TestBackend::new(60, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::default();

        terminal.draw(|frame| render(frame, &app, frame.area())).unwrap();

        let buf = terminal.backend().buffer().clone();
        let content = (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(content.contains("Start a conversation"), "Should show empty state");
    }

    #[test]
    fn chat_renders_streaming_indicator() {
        let backend = TestBackend::new(60, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.streaming = Some(crate::app::StreamingMessage {
            agent: standup_core::agents::AgentRole::Architect,
            partial_text: "Working on it".to_string(),
        });

        terminal.draw(|frame| render(frame, &app, frame.area())).unwrap();

        let buf = terminal.backend().buffer().clone();
        let content = (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(content.contains("[Architect]"), "Should show streaming agent name");
        assert!(content.contains("Working on it"), "Should show partial text");
    }

    #[test]
    fn render_markdown_headings() {
        let lines = render_markdown("# H1\n## H2\n### H3");
        assert!(!lines.is_empty(), "Should produce lines for headings");
    }

    #[test]
    fn render_markdown_bold_and_italic() {
        let lines = render_markdown("**bold** and *italic*");
        assert!(!lines.is_empty());
        // Check that bold span exists
        let spans: Vec<&Span> = lines.iter().flat_map(|l| l.spans.iter()).collect();
        let has_bold = spans.iter().any(|s| s.style.add_modifier.contains(Modifier::BOLD));
        assert!(has_bold, "Should have bold text");
    }

    #[test]
    fn render_markdown_code() {
        let lines = render_markdown("Use `foo()` here");
        let text: String =
            lines.iter().flat_map(|l| l.spans.iter()).map(|s| s.content.to_string()).collect();
        assert!(text.contains("`foo()`"), "Should render inline code");
    }

    #[test]
    fn render_markdown_code_block() {
        let lines = render_markdown("```\nfn main() {}\n```");
        assert!(!lines.is_empty());
        let has_green =
            lines.iter().flat_map(|l| l.spans.iter()).any(|s| s.style.fg == Some(Color::Green));
        assert!(has_green, "Code block should be green");
    }

    #[test]
    fn render_markdown_list_items() {
        let lines = render_markdown("- item one\n- item two");
        let text: String =
            lines.iter().flat_map(|l| l.spans.iter()).map(|s| s.content.to_string()).collect();
        assert!(text.contains("•"), "Should render bullet points");
    }

    #[test]
    fn role_color_mapping() {
        assert_eq!(role_color("PM"), Color::Cyan);
        assert_eq!(role_color("UX"), Color::Magenta);
        assert_eq!(role_color("Architect"), Color::Blue);
        assert_eq!(role_color("Sr. Dev"), Color::Green);
        assert_eq!(role_color("Jr. Dev"), Color::Yellow);
        assert_eq!(role_color("QE"), Color::Red);
        assert_eq!(role_color("Unknown"), Color::White);
    }
}
