use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};
use standup_core::agents::AgentRole;

use crate::app::App;

const MAX_INPUT_LINES: u16 = 8;
const BORDER_ROWS: u16 = 2;

/// Calculate the height needed for the input bar based on content length.
pub fn input_height(input_len: usize, area_width: u16) -> u16 {
    let inner_width = area_width.saturating_sub(BORDER_ROWS).max(1) as usize;
    // +1 accounts for the cursor block character at end of input
    let char_count = input_len + 1;
    #[allow(clippy::cast_possible_truncation)]
    let lines = char_count.div_ceil(inner_width).min(MAX_INPUT_LINES as usize) as u16;
    lines + BORDER_ROWS
}

/// Render the input bar with text input and optional autocomplete popup.
pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let border_color = if app.input_mode { Color::Cyan } else { Color::DarkGray };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(if app.input_mode { " > " } else { " [i] insert " })
        .title_style(Style::default().fg(border_color).add_modifier(Modifier::BOLD));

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

    // Scroll to keep cursor visible when input exceeds max visible lines
    let inner_width = inner.width as usize;
    #[allow(clippy::cast_possible_truncation)]
    let cursor_row = if inner_width > 0 { (app.cursor_pos / inner_width) as u16 } else { 0 };
    let scroll = cursor_row.saturating_sub(inner.height - 1);

    let paragraph = Paragraph::new(line).wrap(Wrap { trim: false }).scroll((scroll, 0));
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
    if app.show_slash_autocomplete {
        render_slash_autocomplete(frame, app, area);
    }
}

fn render_slash_autocomplete(frame: &mut Frame, app: &App, input_area: Rect) {
    let filtered = crate::actions::filter_slash_commands(&app.input);
    if filtered.is_empty() {
        return;
    }

    #[allow(clippy::cast_possible_truncation)]
    let popup_height = filtered.len() as u16 + 2;
    let popup_width = 36u16;

    let popup_area = Rect {
        x: input_area.x + 1,
        y: input_area.y.saturating_sub(popup_height),
        width: popup_width.min(input_area.width),
        height: popup_height,
    };

    frame.render_widget(Clear, popup_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Yellow))
        .title(" Commands ");

    let inner = block.inner(popup_area);
    frame.render_widget(block, popup_area);

    let lines: Vec<Line> = filtered
        .iter()
        .enumerate()
        .map(|(i, cmd)| {
            let style = if i == app.slash_autocomplete_selected {
                Style::default().fg(Color::Black).bg(Color::Yellow)
            } else {
                Style::default().fg(Color::White)
            };
            Line::from(Span::styled(format!(" {:<10} {}", cmd.name, cmd.description), style))
        })
        .collect();

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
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
    fn input_height_single_line() {
        assert_eq!(input_height(5, 80), 3); // 1 line + 2 border rows
    }

    #[test]
    fn input_height_wraps() {
        // inner_width = 80 - 2 = 78, char_count = 200+1 = 201, ceil(201/78) = 3
        assert_eq!(input_height(200, 80), 5); // 3 lines + 2 border
    }

    #[test]
    fn input_height_capped_at_max() {
        assert_eq!(input_height(10000, 80), MAX_INPUT_LINES + BORDER_ROWS);
    }

    #[test]
    fn input_height_zero_width() {
        // inner_width = max(0.saturating_sub(2), 1) = 1, char_count = 11
        // ceil(11/1) = 11, min(8) = 8, + 2 = 10
        assert_eq!(input_height(10, 0), MAX_INPUT_LINES + BORDER_ROWS);
    }

    #[test]
    fn render_empty_input() {
        let backend = TestBackend::new(40, 5);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::default();

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains('>'), "Should show input mode indicator");
    }

    #[test]
    fn render_with_text_shows_content() {
        let backend = TestBackend::new(40, 5);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.input = "hello world".to_string();
        app.cursor_pos = 5;

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("hello"), "Should show input text");
    }

    #[test]
    fn render_with_mentions_shows_badge() {
        let backend = TestBackend::new(60, 5);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.input = "hello".to_string();
        app.cursor_pos = 5;
        app.mentions = vec![AgentRole::Pm];

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("@pm"), "Should show mention badge");
    }

    #[test]
    fn render_autocomplete_popup_visible() {
        let backend = TestBackend::new(40, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.input = "@".to_string();
        app.cursor_pos = 1;
        app.show_autocomplete = true;
        app.autocomplete_selected = 0;

        terminal
            .draw(|frame| {
                let area = Rect { x: 0, y: 12, width: 40, height: 5 };
                render(frame, &app, area);
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("Mention"), "Should show Mention popup title");
        assert!(content.contains("@pm"), "Should show @pm option");
    }

    #[test]
    fn render_slash_autocomplete_popup_visible() {
        let backend = TestBackend::new(50, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.input = "/".to_string();
        app.cursor_pos = 1;
        app.show_slash_autocomplete = true;
        app.slash_autocomplete_selected = 0;

        terminal
            .draw(|frame| {
                let area = Rect { x: 0, y: 12, width: 50, height: 5 };
                render(frame, &app, area);
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("Commands"), "Should show Commands popup title");
    }

    #[test]
    fn render_not_input_mode_shows_insert_hint() {
        let backend = TestBackend::new(40, 5);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.input_mode = false;

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("[i] insert"), "Should show insert hint when not in input mode");
    }

    #[test]
    fn render_tiny_area_does_not_panic() {
        let backend = TestBackend::new(5, 3);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::default();

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();
    }
}
