//! The screen shown in place of the title when the game files could not be loaded.

use super::firstrun::button;
use super::modern::Modern;
use crate::dat::check::Problem;
use std::path::{Path, PathBuf};

/// All files access is off: nothing in the game folder can be read.
pub(super) const NO_ACCESS: &str = "Turn on All files access for vana-client in system settings.";
/// When the folder itself looks right.
const UNKNOWN: &str = "The files in the game folder could not be read. Choose another game folder, or install the game \
                       again.";
const GAME_DATA: &str = "Game data";

/// Why the title is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reason {
    /// The folder's check has not come back yet.
    Checking,
    NoAccess,
    Known(Problem),
    Unknown,
}

impl Reason {
    fn text(self) -> &'static str {
        match self {
            Self::Checking => "Checking the game files.",
            Self::NoAccess => NO_ACCESS,
            Self::Known(p) => p.text(),
            Self::Unknown => UNKNOWN,
        }
    }
}

/// Numbers the loads that run on workers: only the last one started may set what the screen shows. An older one can
/// be of another folder.
#[derive(Default)]
pub(super) struct Loads(u64);

impl Loads {
    pub(super) fn begin(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }

    pub(super) fn is_last(&self, n: u64) -> bool {
        self.0 == n
    }
}

/// The folder loaded again by itself after a failure its check found no reason for: files shared since their index was
/// opened, or a storage error that passed. Once for a folder, until a load works or the player picks one.
#[derive(Default)]
pub(super) struct Reload(Option<PathBuf>);

impl Reload {
    pub(super) fn once(&mut self, dir: &Path) -> bool {
        let first = self.0.as_deref() != Some(dir);
        self.0 = Some(dir.to_path_buf());
        first
    }

    pub(super) fn reset(&mut self) {
        self.0 = None;
    }
}

/// What went wrong, what to do and, with `game_data`, a button to the Game data window: true when it was tapped or
/// confirmed on a controller (its confirm button comes as Enter).
pub(super) fn show(ctx: &egui::Context, m: Option<&Modern>, reason: Reason, game_data: bool) -> bool {
    let mut open = false;
    let shown =
        egui::Area::new(egui::Id::unique("error")).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            egui::Frame::new().inner_margin(if m.is_some() { 24.0 } else { 0.0 }).show(ui, |ui| {
                ui.set_max_width((ctx.content_rect().width() - 64.0).clamp(200.0, 560.0));
                ui.vertical_centered(|ui| {
                    let label = |ui: &mut egui::Ui, text: &str, size: f32| {
                        let text = egui::RichText::new(text).size(size);
                        ui.label(match m {
                            Some(m) => text.color(m.plain_colour("text")),
                            None => text,
                        });
                    };
                    label(ui, "The game data could not be loaded.", 19.0);
                    ui.add_space(8.0);
                    label(ui, reason.text(), 16.0);
                    if game_data {
                        ui.add_space(14.0);
                        open = button(ui, m, GAME_DATA, 19.0, true);
                    }
                });
            });
        });
    if let Some(m) = m {
        m.plain_backdrop(ctx);
        m.plain_frame(ctx, shown.response.rect);
    }
    let confirm =
        |e: &egui::Event| matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, repeat: false, .. });
    open || game_data && ctx.input(|i| i.events.iter().any(confirm))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame: whether the window was asked for, and the texts with their centres.
    fn frame(
        ctx: &egui::Context,
        reason: Reason,
        game_data: bool,
        events: Vec<egui::Event>,
    ) -> (bool, Vec<(String, egui::Pos2)>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 450.0))),
            events,
            ..Default::default()
        };
        let mut open = false;
        let mut out = ctx.run_ui(input, |ui| open |= show(ui.ctx(), None, reason, game_data));
        out.textures_delta.clear();
        let texts = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos + t.galley.size() * 0.5)),
            _ => None,
        });
        (open, texts.collect())
    }

    fn enter(pressed: bool) -> egui::Event {
        let key = egui::Key::Enter;
        egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }
    }

    fn has(texts: &[(String, egui::Pos2)], want: &str) -> bool {
        texts.iter().any(|(t, _)| t == want)
    }

    #[test]
    fn the_reason_and_the_button_by_touch_and_by_controller() {
        let ctx = egui::Context::default();
        let run = |events| frame(&ctx, Reason::Known(Problem::Moved), true, events);
        run(vec![]);
        let (open, texts) = run(vec![]);
        assert!(!open && has(&texts, Problem::Moved.text()), "{texts:?}");
        let pos = texts.iter().find(|(t, _)| t == GAME_DATA).unwrap().1;
        let tap = |pressed| {
            let button = egui::PointerButton::Primary;
            let press = egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
            vec![egui::Event::PointerMoved(pos), press]
        };
        assert!(!run(tap(true)).0);
        assert!(run(tap(false)).0);

        // The confirm button pressed on the screen before (egui marks a key still down as a repeat), then again.
        let ctx = egui::Context::default();
        let run = |events| frame(&ctx, Reason::Known(Problem::Moved), true, events).0;
        ctx.run_ui(egui::RawInput { events: vec![enter(true)], ..Default::default() }, |_| {}).textures_delta.clear();
        assert!(!run(vec![enter(true)]));
        assert!(!run(vec![enter(false)]));
        assert!(run(vec![enter(true)]));
    }

    #[test]
    fn text_alone_without_the_window() {
        let ctx = egui::Context::default();
        frame(&ctx, Reason::Unknown, false, vec![]);
        let (open, texts) = frame(&ctx, Reason::Unknown, false, vec![enter(true)]);
        assert!(!open && has(&texts, UNKNOWN) && !has(&texts, GAME_DATA), "{texts:?}");
    }

    #[test]
    fn a_late_result_of_an_older_load_is_dropped() {
        let mut loads = Loads::default();
        let old = loads.begin();
        assert!(loads.is_last(old));
        let new = loads.begin();
        assert!(!loads.is_last(old) && loads.is_last(new));
    }

    #[test]
    fn a_folder_is_loaded_again_once() {
        let (a, b) = (Path::new("/a"), Path::new("/b"));
        let mut reload = Reload::default();
        assert!(reload.once(a));
        assert!(!reload.once(a) && !reload.once(a));
        assert!(reload.once(b) && !reload.once(b));
        reload.reset();
        assert!(reload.once(b) && !reload.once(b));
    }
}
