use crossterm::event::{KeyCode, KeyEvent};

use crate::app::{App, FocusPanel};

/// Handle navigation keys when focused on a scrollable panel.
pub fn handle_scroll(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('j') | KeyCode::Down => scroll_down(app),
        KeyCode::Char('k') | KeyCode::Up => scroll_up(app),
        KeyCode::Char('h') | KeyCode::Left => {
            if app.focus == FocusPanel::Artifacts {
                app.artifact_tab = app.artifact_tab.prev();
                app.artifact_scroll = 0;
            }
        }
        KeyCode::Char('l') | KeyCode::Right => {
            if app.focus == FocusPanel::Artifacts {
                app.artifact_tab = app.artifact_tab.next();
                app.artifact_scroll = 0;
            }
        }
        _ => {}
    }
}

const fn scroll_down(app: &mut App) {
    match app.focus {
        // chat_scroll is offset from bottom, so "down" means closer to bottom
        FocusPanel::Chat => {
            app.chat_scroll = app.chat_scroll.saturating_sub(1);
        }
        FocusPanel::Artifacts => {
            app.artifact_scroll = app.artifact_scroll.saturating_add(1);
        }
    }
}

const fn scroll_up(app: &mut App) {
    match app.focus {
        // chat_scroll is offset from bottom, so "up" means further from bottom
        FocusPanel::Chat => {
            app.chat_scroll = app.chat_scroll.saturating_add(1);
        }
        FocusPanel::Artifacts => {
            app.artifact_scroll = app.artifact_scroll.saturating_sub(1);
        }
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use crossterm::event::{KeyEvent, KeyModifiers};

    use super::*;
    use crate::app::ArtifactTab;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn scroll_chat_up_and_down() {
        let mut app = App::default();
        app.focus = FocusPanel::Chat;

        // k (up) increases offset from bottom
        handle_scroll(&mut app, key(KeyCode::Char('k')));
        assert_eq!(app.chat_scroll, 1);

        // j (down) decreases offset toward bottom
        handle_scroll(&mut app, key(KeyCode::Char('j')));
        assert_eq!(app.chat_scroll, 0);

        // Should not underflow past bottom
        handle_scroll(&mut app, key(KeyCode::Char('j')));
        assert_eq!(app.chat_scroll, 0);
    }

    #[test]
    fn scroll_artifacts() {
        let mut app = App::default();
        app.focus = FocusPanel::Artifacts;

        handle_scroll(&mut app, key(KeyCode::Down));
        assert_eq!(app.artifact_scroll, 1);
    }

    #[test]
    fn tab_switching_in_artifacts() {
        let mut app = App::default();
        app.focus = FocusPanel::Artifacts;
        assert_eq!(app.artifact_tab, ArtifactTab::Prd);

        handle_scroll(&mut app, key(KeyCode::Char('l')));
        assert_eq!(app.artifact_tab, ArtifactTab::Rfc);

        handle_scroll(&mut app, key(KeyCode::Char('h')));
        assert_eq!(app.artifact_tab, ArtifactTab::Prd);
    }

    #[test]
    fn tab_switch_resets_scroll() {
        let mut app = App::default();
        app.focus = FocusPanel::Artifacts;
        app.artifact_scroll = 10;

        handle_scroll(&mut app, key(KeyCode::Char('l')));
        assert_eq!(app.artifact_scroll, 0);
    }
}
