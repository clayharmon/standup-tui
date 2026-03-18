use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use team_core::agents::AgentRole;

use crate::app::{App, SpriteState, agent_index};

/// Render the top bar with 6 agent avatar boxes.
pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::horizontal([Constraint::Ratio(1, 6); 6]).split(area);

    for (i, role) in AgentRole::ALL.iter().enumerate() {
        let state = app.sprite_states[agent_index(*role)];
        render_agent_box(frame, *role, state, app.animation_frame, chunks[i]);
    }
}

fn render_agent_box(
    frame: &mut Frame,
    role: AgentRole,
    state: SpriteState,
    animation_frame: usize,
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

    // Simple ASCII sprite with animation
    let sprite = sprite_frame(role, state, animation_frame);
    let lines: Vec<Line> =
        sprite.iter().map(|s| Line::from(Span::styled(*s, sprite_style(role)))).collect();

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

/// Get the sprite frame for the current animation state.
fn sprite_frame(role: AgentRole, state: SpriteState, frame: usize) -> Vec<&'static str> {
    let bounce = (frame / 3) % 2 == 0;

    match state {
        SpriteState::Thinking => {
            let dots = match frame % 4 {
                0 => ".  ",
                1 => ".. ",
                2 => "...",
                _ => "   ",
            };
            vec![idle_char(role), dots]
        }
        SpriteState::Speaking => {
            let mouth = if frame % 2 == 0 { " o " } else { " - " };
            vec![idle_char(role), mouth]
        }
        SpriteState::Idle => {
            if bounce {
                vec![idle_char(role), "   "]
            } else {
                vec![" ", idle_char(role)]
            }
        }
    }
}

const fn idle_char(role: AgentRole) -> &'static str {
    match role {
        AgentRole::Pm => " @>",
        AgentRole::Ux => " @~",
        AgentRole::Architect => " @#",
        AgentRole::SeniorDev => " @*",
        AgentRole::JuniorDev1 => " @?",
        AgentRole::JuniorDev2 => " @!",
    }
}

fn sprite_style(role: AgentRole) -> Style {
    let color = match role {
        AgentRole::Pm => Color::Cyan,
        AgentRole::Ux => Color::Magenta,
        AgentRole::Architect => Color::Blue,
        AgentRole::SeniorDev => Color::Green,
        AgentRole::JuniorDev1 => Color::Yellow,
        AgentRole::JuniorDev2 => Color::Red,
    };
    Style::default().fg(color)
}
