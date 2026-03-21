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
    fn artifact_panel_shows_tabs() {
        let backend = TestBackend::new(50, 15);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::default();

        terminal.draw(|frame| render(frame, &app, frame.area())).unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("PRD"), "Should show PRD tab");
        assert!(content.contains("RFC"), "Should show RFC tab");
        assert!(content.contains("Stories"), "Should show Stories tab");
        assert!(content.contains("Plan"), "Should show Plan tab");
    }

    #[test]
    fn artifact_panel_shows_placeholder_when_empty() {
        let backend = TestBackend::new(50, 15);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::default();

        terminal.draw(|frame| render(frame, &app, frame.area())).unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("No PRD yet"), "Should show placeholder for empty PRD");
    }

    #[test]
    fn artifact_panel_shows_content_when_present() {
        let backend = TestBackend::new(50, 15);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::default();
        app.artifact_contents[ArtifactTab::Prd.index()] = "My PRD content here".to_string();

        terminal.draw(|frame| render(frame, &app, frame.area())).unwrap();

        let content = buffer_text(&terminal);
        assert!(content.contains("My PRD content here"), "Should show artifact content");
        assert!(!content.contains("No PRD yet"), "Should not show placeholder");
    }

    #[test]
    fn artifact_panel_focused_has_cyan_border() {
        let backend = TestBackend::new(50, 15);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App { focus: FocusPanel::Artifacts, ..App::default() };

        terminal.draw(|frame| render(frame, &app, frame.area())).unwrap();

        let cell = &terminal.backend().buffer()[(0, 0)];
        assert_eq!(cell.fg, Color::Cyan, "Focused panel should have Cyan border");
    }

    #[test]
    fn artifact_panel_unfocused_has_dark_border() {
        let backend = TestBackend::new(50, 15);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::default();

        terminal.draw(|frame| render(frame, &app, frame.area())).unwrap();

        let cell = &terminal.backend().buffer()[(0, 0)];
        assert_eq!(cell.fg, Color::DarkGray, "Unfocused panel should have DarkGray border");
    }

    #[test]
    fn artifact_panel_tiny_area_does_not_panic() {
        let backend = TestBackend::new(5, 3);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::default();

        terminal.draw(|frame| render(frame, &app, frame.area())).unwrap();
    }
}
