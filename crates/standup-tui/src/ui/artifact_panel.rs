use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Tabs, Wrap},
};

use crate::app::{App, ArtifactTab, FocusPanel};

/// Render the artifact panel with tabs and content.
pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let border_color =
        if app.focus == FocusPanel::Artifacts { Color::Cyan } else { Color::DarkGray };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(" Artifacts ")
        .title_style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 || inner.width == 0 {
        return;
    }

    // Split inner area: tabs (1 row) + content (rest)
    let tab_area = Rect { height: 1, ..inner };
    let content_area = Rect { y: inner.y + 1, height: inner.height.saturating_sub(1), ..inner };

    // Render tabs
    let tab_titles: Vec<Line> = ArtifactTab::ALL
        .iter()
        .map(|t| {
            let style = if *t == app.artifact_tab {
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::DarkGray)
            };
            Line::from(Span::styled(t.label(), style))
        })
        .collect();

    let selected = ArtifactTab::ALL.iter().position(|t| *t == app.artifact_tab).unwrap_or(0);
    let tabs = Tabs::new(tab_titles)
        .select(selected)
        .highlight_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        .divider(Span::styled(" | ", Style::default().fg(Color::DarkGray)));
    frame.render_widget(tabs, tab_area);

    // Render content
    let content = &app.artifact_contents[app.artifact_tab.index()];
    if content.is_empty() {
        let placeholder = Paragraph::new(Line::from(Span::styled(
            format!("No {} yet", app.artifact_tab.label()),
            Style::default().fg(Color::DarkGray),
        )));
        frame.render_widget(placeholder, content_area);
    } else {
        let paragraph = Paragraph::new(content.as_str())
            .wrap(Wrap { trim: false })
            .scroll((app.artifact_scroll, 0))
            .style(Style::default().fg(Color::Gray));
        frame.render_widget(paragraph, content_area);
    }
}
