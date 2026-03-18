use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use standup_core::agents::AgentRole;

use crate::{
    app::{App, SpriteState, agent_index},
    sprites,
};

/// Render the top bar with 6 agent avatar boxes.
pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::horizontal([Constraint::Ratio(1, 6); 6]).split(area);

    for (i, role) in AgentRole::ALL.iter().enumerate() {
        let state = app.sprite_states[agent_index(*role)];
        render_agent_box(frame, *role, state, app.animation_frame, &app.themed_sprites, chunks[i]);
    }
}

fn render_agent_box(
    frame: &mut Frame,
    role: AgentRole,
    state: SpriteState,
    animation_frame: usize,
    themed_sprites: &[[Vec<Vec<Option<ratatui::style::Color>>>; 2]],
    area: Rect,
) {
    let border_color = match state {
        SpriteState::Idle => Color::DarkGray,
        SpriteState::Thinking => Color::Yellow,
        SpriteState::Speaking => Color::Green,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(role.display_name())
        .title_style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 || inner.width == 0 {
        return;
    }

    // Get the sprite frame and render it
    let tick = animation_frame / 3; // slow down: change frame every 3 ticks (~300ms)
    let agent_idx = crate::app::agent_index(role);
    let frame_idx = tick % 2;
    let halfblocks = sprites::render_halfblock_pixels(&themed_sprites[agent_idx][frame_idx]);

    // Center the sprite in the available space (all sprites are 10px wide)
    let sprite_width = 10_usize;
    let available_width = inner.width as usize;
    let x_offset =
        if available_width > sprite_width { (available_width - sprite_width) / 2 } else { 0 };

    let lines: Vec<Line> = halfblocks
        .iter()
        .map(|row| {
            let mut spans = Vec::new();
            if x_offset > 0 {
                spans.push(Span::raw(" ".repeat(x_offset)));
            }
            for &(ch, fg, bg) in row {
                let mut style = Style::default();
                if let Some(fg_color) = fg {
                    style = style.fg(fg_color);
                }
                if let Some(bg_color) = bg {
                    style = style.bg(bg_color);
                }
                spans.push(Span::styled(String::from(ch), style));
            }
            Line::from(spans)
        })
        .collect();

    // Add speech bubble above/beside sprite when speaking, thinking dots when thinking
    let mut all_lines = lines;
    match state {
        SpriteState::Speaking => {
            // Insert a speech bubble at the top: "╭───╮" / "│...│" / "╰─┬─╯"
            let bubble_lines = vec![
                Line::from(vec![
                    Span::raw(" ".repeat(x_offset)),
                    Span::styled("╭───╮", Style::default().fg(Color::Green)),
                ]),
                Line::from(vec![
                    Span::raw(" ".repeat(x_offset)),
                    Span::styled("│", Style::default().fg(Color::Green)),
                    Span::styled("...", Style::default().fg(Color::White)),
                    Span::styled("│", Style::default().fg(Color::Green)),
                ]),
                Line::from(vec![
                    Span::raw(" ".repeat(x_offset)),
                    Span::styled("╰─┬─╯", Style::default().fg(Color::Green)),
                ]),
            ];
            // Prepend bubble before sprite
            all_lines.splice(0..0, bubble_lines);
        }
        SpriteState::Thinking => {
            let dots = match animation_frame % 4 {
                0 => ".  ",
                1 => ".. ",
                2 => "...",
                _ => "   ",
            };
            let padding = " ".repeat(x_offset);
            all_lines.push(Line::from(Span::styled(
                format!("{padding}{dots}"),
                Style::default().fg(Color::Yellow),
            )));
        }
        SpriteState::Idle => {}
    }

    let paragraph = Paragraph::new(all_lines);
    frame.render_widget(paragraph, inner);
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};

    use super::*;

    fn make_app_with_state(role: AgentRole, state: SpriteState) -> App {
        let mut app = App::default();
        let idx = agent_index(role);
        app.sprite_states[idx] = state;
        app
    }

    #[test]
    fn speaking_agent_renders_speech_bubble() {
        let backend = TestBackend::new(80, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = make_app_with_state(AgentRole::Architect, SpriteState::Speaking);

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

        // Speech bubble chars should appear somewhere in the architect's column
        assert!(content.contains("╭───╮"), "Missing speech bubble top");
        assert!(content.contains("..."), "Missing speech bubble dots");
        assert!(content.contains("╰─┬─╯"), "Missing speech bubble bottom");
    }

    #[test]
    fn speaking_agent_has_green_border() {
        let backend = TestBackend::new(80, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = make_app_with_state(AgentRole::Pm, SpriteState::Speaking);

        terminal
            .draw(|frame| {
                render(frame, &app, frame.area());
            })
            .unwrap();

        // The PM box is the first column. Check that border color is green.
        let cell = &terminal.backend().buffer()[(0, 0)];
        assert_eq!(cell.fg, Color::Green);
    }

    #[test]
    fn idle_agent_has_no_bubble() {
        let backend = TestBackend::new(80, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = make_app_with_state(AgentRole::Architect, SpriteState::Idle);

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

        assert!(!content.contains("╭───╮"), "Idle agent should not have speech bubble");
    }
}
