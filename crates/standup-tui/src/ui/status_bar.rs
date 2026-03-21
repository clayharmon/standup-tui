use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use standup_core::phases::Phase;

use crate::app::App;

/// Render the status bar with phase breadcrumb and cost.
pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let mut spans = Vec::new();

    // Phase breadcrumb
    spans.push(Span::styled(" ", Style::default()));
    for (i, phase) in Phase::ALL.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" > ", Style::default().fg(Color::DarkGray)));
        }

        let style = if *phase == app.phase {
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
        } else if *phase < app.starting_phase {
            // Skipped phase
            Style::default().fg(Color::DarkGray).add_modifier(Modifier::CROSSED_OUT)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        spans.push(Span::styled(phase.display_name(), style));
    }

    // Cost display (right-aligned)
    let cost_str = format!("${:.2}", app.session_cost);
    let cost_width = cost_str.len() + 2; // padding
    let breadcrumb_width: usize = spans.iter().map(|s| s.content.len()).sum();
    #[allow(clippy::cast_possible_truncation)]
    let gap = area.width.saturating_sub(breadcrumb_width as u16 + cost_width as u16);
    if gap > 0 {
        spans.push(Span::styled(" ".repeat(gap as usize), Style::default()));
    }
    spans.push(Span::styled(format!(" {cost_str} "), Style::default().fg(Color::Green)));

    // Status message if present
    if let Some(ref msg) = app.status_message {
        spans.clear();
        spans.push(Span::styled(format!(" {msg}"), Style::default().fg(Color::Yellow)));
    }

    let line = Line::from(spans);
    let paragraph = Paragraph::new(line);
    frame.render_widget(paragraph, area);
}
