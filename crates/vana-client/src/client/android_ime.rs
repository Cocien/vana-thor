//! System IME policy for the in-game custom text controls on Android.
//! Window keyboard ownership is broader than an editable text field (e.g. the controller
//! configuration and the mod browser's buttons), and must not itself open a keyboard.
use egui::{Event, IMEPurpose, ImeEvent, Rect, output::IMEOutput};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Target {
    Chat,
    Menu,
}

pub(super) fn target(blocked: bool, menu: bool, chat: bool) -> Option<Target> {
    if blocked {
        None
    } else if menu {
        Some(Target::Menu)
    } else if chat {
        Some(Target::Chat)
    } else {
        None
    }
}

/// The custom controls do not use egui TextEdit, so their native IME request is explicit.
pub(super) fn output(target: Option<Target>, caret: Option<Rect>, viewport: Rect) -> Option<IMEOutput> {
    target?;
    let rect = caret
        .filter(|r| r.is_finite() && r.is_positive())
        .unwrap_or_else(|| Rect::from_min_size(viewport.center(), egui::vec2(2.0, 16.0)));
    Some(IMEOutput {
        purpose: IMEPurpose::Normal,
        rect,
        cursor_rect: rect,
        // A retap uses an explicit show request, not a hide/show composition reset.
        should_interrupt_composition: false,
    })
}

/// The menu edit engines consume Event::Text, unlike the chat engine which supports IME preedit.
/// Translate committed text once, at the world HUD boundary; the original egui input is untouched.
pub(super) fn menu_commits(events: &mut [Event]) {
    for event in events {
        if let Event::Ime(ImeEvent::Commit(text)) = event {
            *event = Event::Text(std::mem::take(text));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_actual_text_targets_open_the_keyboard() {
        assert_eq!(target(false, false, false), None);
        assert_eq!(target(false, false, true), Some(Target::Chat));
        assert_eq!(target(false, true, false), Some(Target::Menu));
        assert_eq!(target(false, true, true), Some(Target::Menu));
        assert_eq!(target(true, true, true), None);
    }

    #[test]
    fn missing_caret_does_not_prevent_showing_the_keyboard() {
        let view = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0));
        assert!(output(None, None, view).is_none());
        let ime = output(Some(Target::Chat), None, view).unwrap();
        assert!(ime.rect.is_positive());
        assert!(!ime.should_interrupt_composition);
        let field = Rect::from_min_size(egui::pos2(5.0, 8.0), egui::vec2(120.0, 24.0));
        assert_eq!(output(Some(Target::Menu), Some(field), view).unwrap().rect, field);
    }

    #[test]
    fn menu_commit_is_text_exactly_once_and_keeps_navigation() {
        let mut events = [
            Event::Ime(ImeEvent::Commit("Grüße".into())),
            Event::Text("!".into()),
            Event::Key {
                key: egui::Key::Backspace,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            },
        ];
        menu_commits(&mut events);
        menu_commits(&mut events);
        assert!(matches!(&events[0], Event::Text(t) if t == "Grüße"));
        assert!(matches!(&events[1], Event::Text(t) if t == "!"));
        assert!(matches!(&events[2], Event::Key { key: egui::Key::Backspace, .. }));
    }
}
