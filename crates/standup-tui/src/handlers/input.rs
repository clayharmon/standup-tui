use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use standup_core::agents::AgentRole;

use crate::{
    actions::filter_slash_commands,
    app::{App, FocusPanel},
};

/// Result of handling a key event.
pub enum InputAction {
    None,
    Submit(String, Vec<AgentRole>),
    Quit,
}

/// Handle a key event, mutating app state and returning any action needed.
pub fn handle_key(app: &mut App, key: KeyEvent) -> InputAction {
    // Global shortcuts
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return InputAction::Quit;
    }

    // Autocomplete handling
    if app.show_autocomplete {
        return handle_autocomplete(app, key);
    }
    if app.show_slash_autocomplete {
        return handle_slash_autocomplete(app, key);
    }

    match key.code {
        KeyCode::Enter => handle_enter(app),
        KeyCode::Backspace => {
            handle_backspace(app);
            InputAction::None
        }
        KeyCode::Left => {
            if app.cursor_pos > 0 {
                app.cursor_pos -= 1;
            }
            InputAction::None
        }
        KeyCode::Right => {
            if app.cursor_pos < app.input.len() {
                app.cursor_pos += 1;
            }
            InputAction::None
        }
        KeyCode::Tab => {
            app.focus = match app.focus {
                FocusPanel::Chat => FocusPanel::Artifacts,
                FocusPanel::Artifacts => FocusPanel::Chat,
            };
            InputAction::None
        }
        KeyCode::Esc => {
            app.input_mode = false;
            InputAction::None
        }
        KeyCode::Char(c) => {
            app.input.insert(app.cursor_pos, c);
            app.cursor_pos += 1;

            // Trigger @ mention autocomplete
            if c == '@' {
                app.show_autocomplete = true;
                app.autocomplete_selected = 0;
            }

            // Trigger / command autocomplete when '/' is at position 0
            if c == '/' && app.cursor_pos == 1 {
                app.show_slash_autocomplete = true;
                app.slash_autocomplete_selected = 0;
            }

            // Update slash autocomplete filtering as user types
            if app.show_slash_autocomplete {
                let filtered = filter_slash_commands(&app.input);
                if filtered.is_empty() {
                    app.show_slash_autocomplete = false;
                } else {
                    app.slash_autocomplete_selected =
                        app.slash_autocomplete_selected.min(filtered.len() - 1);
                }
            }

            InputAction::None
        }
        _ => InputAction::None,
    }
}

fn handle_enter(app: &mut App) -> InputAction {
    let text = app.input.trim().to_string();
    if text.is_empty() {
        return InputAction::None;
    }

    let mentions = app.mentions.clone();
    app.input.clear();
    app.cursor_pos = 0;
    app.mentions.clear();
    app.show_autocomplete = false;
    app.show_slash_autocomplete = false;

    InputAction::Submit(text, mentions)
}

fn handle_backspace(app: &mut App) {
    if app.cursor_pos > 0 {
        app.cursor_pos -= 1;
        app.input.remove(app.cursor_pos);

        // Close slash autocomplete if we deleted back past '/'
        if app.show_slash_autocomplete {
            if app.input.is_empty() || !app.input.starts_with('/') {
                app.show_slash_autocomplete = false;
            } else {
                let filtered = filter_slash_commands(&app.input);
                if filtered.is_empty() {
                    app.show_slash_autocomplete = false;
                } else {
                    app.slash_autocomplete_selected =
                        app.slash_autocomplete_selected.min(filtered.len() - 1);
                }
            }
        }
    }
}

fn handle_slash_autocomplete(app: &mut App, key: KeyEvent) -> InputAction {
    let filtered = filter_slash_commands(&app.input);
    if filtered.is_empty() {
        app.show_slash_autocomplete = false;
        return handle_key(app, key);
    }

    match key.code {
        KeyCode::Up => {
            if app.slash_autocomplete_selected > 0 {
                app.slash_autocomplete_selected -= 1;
            } else {
                app.slash_autocomplete_selected = filtered.len() - 1;
            }
            InputAction::None
        }
        KeyCode::Down => {
            app.slash_autocomplete_selected =
                (app.slash_autocomplete_selected + 1) % filtered.len();
            InputAction::None
        }
        KeyCode::Enter | KeyCode::Tab => {
            if let Some(cmd) = filtered.get(app.slash_autocomplete_selected) {
                app.input = cmd.name.to_string();
                app.cursor_pos = app.input.len();
            }
            app.show_slash_autocomplete = false;
            if key.code == KeyCode::Enter {
                // Submit the command immediately
                handle_enter(app)
            } else {
                InputAction::None
            }
        }
        KeyCode::Esc => {
            app.show_slash_autocomplete = false;
            InputAction::None
        }
        KeyCode::Char(c) => {
            // Keep typing into the input and re-filter
            app.show_slash_autocomplete = false;
            app.input.insert(app.cursor_pos, c);
            app.cursor_pos += 1;

            let new_filtered = filter_slash_commands(&app.input);
            if !new_filtered.is_empty() {
                app.show_slash_autocomplete = true;
                app.slash_autocomplete_selected =
                    app.slash_autocomplete_selected.min(new_filtered.len() - 1);
            }
            InputAction::None
        }
        KeyCode::Backspace => {
            app.show_slash_autocomplete = false;
            handle_backspace(app);
            InputAction::None
        }
        _ => {
            app.show_slash_autocomplete = false;
            handle_key(app, key)
        }
    }
}

fn handle_autocomplete(app: &mut App, key: KeyEvent) -> InputAction {
    let options = AgentRole::all_mention_names();
    match key.code {
        KeyCode::Up => {
            if app.autocomplete_selected > 0 {
                app.autocomplete_selected -= 1;
            } else {
                app.autocomplete_selected = options.len() - 1;
            }
            InputAction::None
        }
        KeyCode::Down => {
            app.autocomplete_selected = (app.autocomplete_selected + 1) % options.len();
            InputAction::None
        }
        KeyCode::Enter | KeyCode::Tab => {
            if let Some((role, name)) = options.get(app.autocomplete_selected) {
                // Replace the '@' trigger with the full mention
                if let Some(at_pos) = app.input[..app.cursor_pos].rfind('@') {
                    app.input.replace_range(at_pos..app.cursor_pos, &format!("@{name} "));
                    app.cursor_pos = at_pos + name.len() + 2;
                }
                if !app.mentions.contains(role) {
                    app.mentions.push(*role);
                }
            }
            app.show_autocomplete = false;
            InputAction::None
        }
        KeyCode::Esc => {
            app.show_autocomplete = false;
            InputAction::None
        }
        _ => {
            app.show_autocomplete = false;
            // Re-process the key as normal input
            handle_key(app, key)
        }
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::CONTROL)
    }

    #[test]
    fn typing_characters() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('h')));
        handle_key(&mut app, key(KeyCode::Char('i')));
        assert_eq!(app.input, "hi");
        assert_eq!(app.cursor_pos, 2);
    }

    #[test]
    fn backspace_removes_character() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('a')));
        handle_key(&mut app, key(KeyCode::Char('b')));
        handle_key(&mut app, key(KeyCode::Backspace));
        assert_eq!(app.input, "a");
        assert_eq!(app.cursor_pos, 1);
    }

    #[test]
    fn enter_submits_message() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('h')));
        handle_key(&mut app, key(KeyCode::Char('i')));

        match handle_key(&mut app, key(KeyCode::Enter)) {
            InputAction::Submit(text, mentions) => {
                assert_eq!(text, "hi");
                assert!(mentions.is_empty());
            }
            _ => panic!("expected Submit"),
        }

        assert!(app.input.is_empty());
        assert_eq!(app.cursor_pos, 0);
    }

    #[test]
    fn empty_enter_does_nothing() {
        let mut app = App::default();
        assert!(matches!(handle_key(&mut app, key(KeyCode::Enter)), InputAction::None));
    }

    #[test]
    fn ctrl_c_quits() {
        let mut app = App::default();
        assert!(matches!(handle_key(&mut app, ctrl(KeyCode::Char('c'))), InputAction::Quit));
    }

    #[test]
    fn tab_switches_focus() {
        let mut app = App::default();
        assert_eq!(app.focus, FocusPanel::Chat);
        handle_key(&mut app, key(KeyCode::Tab));
        assert_eq!(app.focus, FocusPanel::Artifacts);
        handle_key(&mut app, key(KeyCode::Tab));
        assert_eq!(app.focus, FocusPanel::Chat);
    }

    #[test]
    fn at_triggers_autocomplete() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('@')));
        assert!(app.show_autocomplete);
    }

    #[test]
    fn autocomplete_selection_and_insert() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('@')));
        assert!(app.show_autocomplete);

        // Select second option (ux)
        handle_key(&mut app, key(KeyCode::Down));
        assert_eq!(app.autocomplete_selected, 1);

        // Confirm selection
        handle_key(&mut app, key(KeyCode::Enter));
        assert!(!app.show_autocomplete);
        assert!(app.input.contains("@ux"));
        assert_eq!(app.mentions.len(), 1);
        assert_eq!(app.mentions[0], AgentRole::Ux);
    }

    #[test]
    fn esc_closes_autocomplete() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('@')));
        assert!(app.show_autocomplete);
        handle_key(&mut app, key(KeyCode::Esc));
        assert!(!app.show_autocomplete);
    }

    #[test]
    fn cursor_movement() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('a')));
        handle_key(&mut app, key(KeyCode::Char('b')));
        handle_key(&mut app, key(KeyCode::Left));
        assert_eq!(app.cursor_pos, 1);
        handle_key(&mut app, key(KeyCode::Right));
        assert_eq!(app.cursor_pos, 2);
    }

    #[test]
    fn slash_triggers_autocomplete_at_start() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('/')));
        assert!(app.show_slash_autocomplete);
    }

    #[test]
    fn slash_does_not_trigger_mid_input() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('a')));
        handle_key(&mut app, key(KeyCode::Char('/')));
        assert!(!app.show_slash_autocomplete);
    }

    #[test]
    fn slash_autocomplete_filters_on_typing() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('/')));
        assert!(app.show_slash_autocomplete);

        // Type 'q' — only /quit matches
        handle_key(&mut app, key(KeyCode::Char('q')));
        assert!(app.show_slash_autocomplete);
        let filtered = filter_slash_commands(&app.input);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "/quit");
    }

    #[test]
    fn slash_autocomplete_closes_on_no_match() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('/')));
        handle_key(&mut app, key(KeyCode::Char('z')));
        handle_key(&mut app, key(KeyCode::Char('z')));
        assert!(!app.show_slash_autocomplete);
    }

    #[test]
    fn slash_autocomplete_navigate_and_select() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('/')));
        assert!(app.show_slash_autocomplete);

        // Navigate down
        handle_key(&mut app, key(KeyCode::Down));
        assert_eq!(app.slash_autocomplete_selected, 1);

        // Navigate up wraps
        handle_key(&mut app, key(KeyCode::Up));
        assert_eq!(app.slash_autocomplete_selected, 0);

        // Tab selects and fills input
        handle_key(&mut app, key(KeyCode::Tab));
        assert!(!app.show_slash_autocomplete);
        assert!(app.input.starts_with('/'));
    }

    #[test]
    fn slash_autocomplete_enter_submits() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('/')));

        // Navigate to /quit (last item)
        for _ in 0..5 {
            handle_key(&mut app, key(KeyCode::Down));
        }

        match handle_key(&mut app, key(KeyCode::Enter)) {
            InputAction::Submit(text, _) => {
                assert_eq!(text, "/quit");
            }
            _ => panic!("expected Submit"),
        }
    }

    #[test]
    fn slash_autocomplete_esc_closes() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('/')));
        assert!(app.show_slash_autocomplete);
        handle_key(&mut app, key(KeyCode::Esc));
        assert!(!app.show_slash_autocomplete);
    }

    #[test]
    fn slash_autocomplete_backspace_closes_when_empty() {
        let mut app = App::default();
        handle_key(&mut app, key(KeyCode::Char('/')));
        assert!(app.show_slash_autocomplete);
        handle_key(&mut app, key(KeyCode::Backspace));
        assert!(!app.show_slash_autocomplete);
        assert!(app.input.is_empty());
    }
}
