//! The screen shown in place of the title when the game files could not be loaded.

use super::firstrun::button;
use super::modern::Modern;
use crate::dat::check::Problem;

/// When the folder itself looks right, or its check has not come back yet.
const UNKNOWN: &str = "The files in the game folder could not be read. Choose another game folder, or install the game \
                       again.";
const GAME_DATA: &str = "Game data";

/// What went wrong, what to do and, with `game_data`, a button to the Game data window: true when it was tapped or
/// confirmed on a controller (its confirm button comes as Enter).
pub(super) fn show(
    ctx: &egui::Context,
    m: Option<&Modern>,
    problem: Option<Problem>,
    status: &str,
    game_data: bool,
) -> bool {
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
                    // The status can say more than a folder that looks right (All files access is off).
                    let reason = match problem {
                        Some(p) => p.text(),
                        None if status.is_empty() => UNKNOWN,
                        None => status,
                    };
                    label(ui, reason, 16.0);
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
        problem: Option<Problem>,
        status: &str,
        game_data: bool,
        events: Vec<egui::Event>,
    ) -> (bool, Vec<(String, egui::Pos2)>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 450.0))),
            events,
            ..Default::default()
        };
        let mut open = false;
        let mut out = ctx.run_ui(input, |ui| open |= show(ui.ctx(), None, problem, status, game_data));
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
        let run = |events| frame(&ctx, Some(Problem::Moved), "", true, events);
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
        let run = |events| frame(&ctx, Some(Problem::Moved), "", true, events).0;
        ctx.run_ui(egui::RawInput { events: vec![enter(true)], ..Default::default() }, |_| {}).textures_delta.clear();
        assert!(!run(vec![enter(true)]));
        assert!(!run(vec![enter(false)]));
        assert!(run(vec![enter(true)]));
    }

    #[test]
    fn text_alone_without_the_window() {
        let ctx = egui::Context::default();
        frame(&ctx, None, "", false, vec![]);
        let (open, texts) = frame(&ctx, None, "", false, vec![enter(true)]);
        assert!(!open && has(&texts, UNKNOWN) && !has(&texts, GAME_DATA), "{texts:?}");
        assert!(has(&frame(&ctx, None, "Turn it on.", false, vec![]).1, "Turn it on."));
    }
}
