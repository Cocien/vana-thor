use super::*;
mod chart;
use egui::{Align2, Color32 as C, FontId, Id, LayerId, Order, Shape, Stroke, StrokeKind};

const INK: C = C::from_rgba_premultiplied(8, 16, 30, 204);
const KEY: C = C::from_rgba_premultiplied(12, 20, 34, 217);
const RIM: C = C::from_rgba_premultiplied(107, 119, 132, 152);
const ICE: C = C::from_rgb(116, 226, 250);
const WHITE: C = C::from_rgb(236, 244, 252);
const DOWN: C = C::from_rgb(33, 98, 128);
const FACES: [C; 4] =
    [C::from_rgb(255, 107, 114), C::from_rgb(255, 158, 216), C::from_rgb(88, 240, 188), C::from_rgb(113, 182, 255)];

use egui::{FontFamily, Mesh, Painter, TextureHandle};

/// Shared panel for the in-game tools.
pub fn tools_panel(p: &Painter, bounds: Rect, u: f32, color: impl Fn(&str) -> C) {
    let accent = color("accent");
    glow(p, bounds.translate(vec2(0., 7. * u)).expand(3. * u), 11. * u, 20. * u, C::from_black_alpha(135));
    glow(p, bounds.expand(2. * u), 11. * u, 10. * u, color("glow").gamma_multiply(0.20));
    surface(
        p,
        bounds,
        11. * u,
        color("panel_top"),
        color("panel_bottom"),
        Stroke::new(u, color("bronze").lerp_to_gamma(accent, 0.46)),
    );
    highlight(p, bounds, u, accent, color("accent2"));
}

/// Preserve the rounded silhouette while interpolating from the top rim to the base.
fn surface(p: &Painter, r: Rect, radius: f32, top: C, bottom: C, border: Stroke) {
    let radius = radius.min(r.width().min(r.height()) * 0.5);
    rounded_gradient(p, r, radius, top, bottom, false);
    if border.width > 0. {
        p.rect_stroke(r, radius, border, StrokeKind::Inside);
    }
}

fn rounded_gradient(p: &Painter, r: Rect, radius: f32, start: C, end: C, horizontal: bool) {
    let mut mesh = Mesh::default();
    let inner = r.shrink(radius);
    mesh.colored_vertex(r.center(), start.lerp_to_gamma(end, 0.5));
    for (corner, centre) in
        [inner.left_top(), inner.right_top(), inner.right_bottom(), inner.left_bottom()].into_iter().enumerate()
    {
        for i in 0..=6 {
            let angle = std::f32::consts::FRAC_PI_2 * (2.0 + corner as f32 + i as f32 / 6.);
            let point = centre + Vec2::angled(angle) * radius;
            let t = if horizontal { (point.x - r.left()) / r.width() } else { (point.y - r.top()) / r.height() };
            let c = start.lerp_to_gamma(end, t.clamp(0., 1.));
            mesh.colored_vertex(point, c);
        }
    }
    let n = mesh.vertices.len() as u32 - 1;
    for i in 1..=n {
        mesh.add_triangle(0, i, i % n + 1);
    }
    p.add(Shape::mesh(mesh));
}

fn glow(p: &Painter, r: Rect, radius: f32, blur: f32, colour: C) {
    p.add(egui::epaint::RectShape::filled(r, radius, colour).with_blur_width(blur));
}

fn highlight(p: &Painter, bounds: Rect, u: f32, cyan: C, violet: C) {
    let mut mesh = Mesh::default();
    for (x, c) in [(0.08, C::TRANSPARENT), (0.37, cyan), (0.64, violet), (0.92, C::TRANSPARENT)] {
        let x = bounds.left() + x * bounds.width();
        mesh.colored_vertex(pos2(x, bounds.top()), c);
        mesh.colored_vertex(pos2(x, bounds.top() + 2. * u), c);
    }
    for i in [0, 2, 4] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    p.add(Shape::mesh(mesh));
}

#[derive(Clone, Copy)]
enum Icon {
    Drawer,
    Settings,
    Controller,
    Map,
}
fn icon(p: &Painter, which: Icon, centre: Pos2, size: f32, colour: C) {
    let (name, mask): (&'static str, &[u8; 96 * 96]) = match which {
        Icon::Settings => ("Drawer settings", include_bytes!("../../assets/settings.a8")),
        Icon::Drawer => ("Tools grid", include_bytes!("../../assets/layout-grid.a8")),
        Icon::Controller => ("Gamepad 2", include_bytes!("../../assets/gamepad-2.a8")),
        Icon::Map => ("Navigator map", include_bytes!("../../assets/map.a8")),
    };
    let key = Id::unique(name);
    let ctx = p.ctx();
    let texture = ctx.data(|d| d.get_temp::<TextureHandle>(key)).unwrap_or_else(|| {
        let pixels = mask.iter().copied().map(C::from_white_alpha).collect();
        let img = egui::ColorImage::new([96, 96], pixels);
        let t = ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(key, t.clone()));
        t
    });
    let mut m = Mesh::with_texture(texture.id());
    m.add_rect_with_uv(
        Rect::from_center_size(centre, Vec2::splat(size)),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        colour,
    );
    p.add(Shape::mesh(m));
}

impl Overlay {
    /// Draw and hit test in the same coordinate system, independent of Vana's UI scaling.
    pub fn paint(&self, ctx: &egui::Context, color: impl Fn(&str) -> C) {
        if self.screen.x < 799. {
            return;
        }
        let ui = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("ps2 touch pad")));
        let mut p = ui.clone();
        let u = self.unit / ctx.pixels_per_point();
        let centre = |i| self.centre(i) * u;
        let strong = FontFamily::Name("strong".into());
        let strong = if ctx.fonts(|f| f.definitions().families.contains_key(&strong)) {
            strong
        } else {
            FontFamily::Proportional
        };
        if self.about || (!self.editor_collapsed && (self.draft.is_some() || self.mini_draft.is_some())) {
            ui.rect_filled(Rect::from_min_size(Pos2::ZERO, self.screen * u), 0., C::from_black_alpha(58));
        }

        if self.wants_mini_map() && (self.mini_frame.is_some() || self.mini_draft.is_some()) {
            self.paint_chart(&ui, u, color("accent"), color("accent2"));
        }
        let active = |n: u8| self.contacts.values().any(|v| matches!(v, Touch::Play(_, Some(b)) if *b == n));
        let classic = self.layout().classic;
        let (ink, key, rim) = if classic {
            (C::from_rgb(14, 20, 31), C::from_rgb(32, 42, 59), C::from_rgb(139, 158, 182))
        } else {
            (INK, KEY, RIM)
        };
        if self.visible() {
            // Keep disabled controls easy to find in the editor, even at minimum pad opacity.
            let disabled = |i, b| self.draft.as_ref().is_some_and(|d| d.disabled[control_key(i, b)]);
            let tint = C::from_rgba_unmultiplied(255, 93, 111, 64);
            let red = Stroke::new(1.8 * u, C::from_rgb(255, 105, 121));
            for i in self.groups() {
                if (self.floats(i) && self.floating_origin(i).is_none()) || (i >= 2 && !self.shown(i, None)) {
                    continue;
                }
                let at = centre(i);
                p.set_opacity(self.layout().opacity_for(i, None) as f32 / 100.);
                let s = u * self.scale(i);
                let edge = |c| Stroke::new(1.35 * s, c);
                if self.draft.is_some() && !self.all && self.selected == i && self.page != Page::Macros {
                    let size = match i {
                        0 | 1 => Vec2::splat(0.),
                        2 | 3 => vec2(120., 120.),
                        KEYBOARD => Vec2::splat(40.),
                        _ => vec2(84., 47.),
                    };
                    let (focus, extent) = if i < 2 {
                        let b = self.button.unwrap_or(3);
                        let dir = DIRS[(b % 4) as usize];
                        let shift = if i != 0 {
                            42.
                        } else if classic {
                            31.
                        } else {
                            34.
                        };
                        (at + dir * (shift * s), Vec2::splat(52. * self.button_scale(i, Some(b)) * u))
                    } else {
                        (at, size * s)
                    };
                    ui.rect_stroke(
                        Rect::from_center_size(focus, extent),
                        9. * u,
                        Stroke::new(1.6 * u, ICE),
                        StrokeKind::Inside,
                    );
                }
                match i {
                    0 => {
                        if classic && (4..8).all(|n| self.shown(0, Some(n))) {
                            p.set_opacity(self.layout().opacity as f32 / 100.);
                            p.circle(at, 62. * s, ink, edge(key));
                        }
                        for (j, d) in DIRS.iter().copied().enumerate() {
                            let pressed = active(4 + j as u8);
                            let v = d.rot90();
                            let b = Some(4 + j as u8);
                            if !self.shown(i, b) {
                                continue;
                            }
                            p.set_opacity(self.layout().opacity_for(i, b) as f32 / 100.);
                            let scale = self.button_scale(i, b) * u;
                            if classic {
                                let point =
                                    |x: f32, y: f32| at + d * (31. * s + (x - 31.) * scale).max(2. * u) + v * y * scale;
                                let path = [
                                    (5., 0.),
                                    (18., -15.),
                                    (52., -15.),
                                    (56., -11.),
                                    (56., 11.),
                                    (52., 15.),
                                    (18., 15.),
                                ];
                                p.add(Shape::convex_polygon(
                                    path.map(|(x, y)| point(x, y)).to_vec(),
                                    if pressed { DOWN } else { key },
                                    edge(if pressed { ICE } else { rim }),
                                ));
                                if disabled(i, b) {
                                    ui.add(Shape::convex_polygon(path.map(|(x, y)| point(x, y)).to_vec(), tint, red));
                                }
                                p.add(Shape::convex_polygon(
                                    vec![point(45., 0.), point(33., 8.), point(33., -8.)],
                                    if pressed { ICE } else { WHITE },
                                    Stroke::NONE,
                                ));
                            } else {
                                let centre = at + d * (34. * s);
                                let tile = Rect::from_center_size(centre, Vec2::splat(33. * scale));
                                p.rect(
                                    tile,
                                    8. * scale,
                                    if pressed { DOWN } else { key },
                                    edge(if pressed { ICE } else { rim }),
                                    StrokeKind::Middle,
                                );
                                let point = |x: f32, y: f32| centre + (d * x + v * y) * scale;
                                if disabled(i, b) {
                                    ui.rect(tile, 8. * scale, tint, red, StrokeKind::Middle);
                                }
                                p.add(Shape::convex_polygon(
                                    vec![point(6., 0.), point(-5., 7.5), point(-5., -7.5)],
                                    if pressed { ICE } else { WHITE },
                                    Stroke::NONE,
                                ));
                            }
                        }
                    }
                    1 => {
                        for (j, d) in DIRS.iter().enumerate() {
                            let a = at + *d * (42. * s);
                            let b = Some(j as u8);
                            if !self.shown(i, b) {
                                continue;
                            }
                            let s = self.button_scale(i, b) * u;
                            p.set_opacity(self.layout().opacity_for(i, b) as f32 / 100.);
                            let pressed = active(j as u8);
                            let col = FACES[j];
                            if classic {
                                p.circle_filled(a + vec2(0., 2. * s), 22. * s, ink);
                            }
                            p.circle(
                                a,
                                if classic { 21. } else { 19. } * s,
                                if pressed { DOWN } else { key },
                                edge(if pressed { col } else { rim }),
                            );
                            if disabled(i, b) {
                                ui.circle(a, if classic { 21. } else { 19. } * s, tint, red);
                            }
                            let line = Stroke::new(if classic { 2.9 } else { 1.95 } * s, col);
                            let point = |x, y| a + vec2(x, y) * s;
                            match j {
                                0 => {
                                    p.circle_stroke(a, if classic { 11. } else { 9.5 } * s, line);
                                }
                                1 => {
                                    p.rect_stroke(
                                        Rect::from_center_size(a, Vec2::splat(if classic { 19. } else { 16. } * s)),
                                        s,
                                        line,
                                        StrokeKind::Middle,
                                    );
                                }
                                2 => {
                                    p.add(Shape::closed_line(
                                        if classic {
                                            vec![point(0., -12.), point(12., 9.), point(-12., 9.)]
                                        } else {
                                            vec![point(0., -10.), point(10., 8.), point(-10., 8.)]
                                        },
                                        line,
                                    ));
                                }
                                _ => {
                                    for dx in [-9., 9.] {
                                        p.line_segment([point(dx, -9.), point(-dx, 9.)], line);
                                    }
                                }
                            }
                        }
                    }
                    2 | 3 => {
                        let mut offset = Vec2::ZERO;
                        let mut held = false;
                        for (control, _) in self.fingers.down.values() {
                            if let Control::Stick { right, x, y } = *control
                                && right == (i == 3)
                            {
                                offset = vec2(x, -y) / x.hypot(y).max(1.) * 32. * s;
                                held = true;
                            }
                        }
                        let ring = if held { ICE } else { rim };
                        if classic {
                            p.circle(at, 53. * s, ink, edge(ring));
                            p.circle_stroke(at, 43. * s, edge(key));
                            for d in DIRS {
                                p.line_segment([at + d * 44. * s, at + d * 49. * s], edge(ring));
                            }
                        } else {
                            p.circle(at, 50. * s, ink, edge(ring));
                            p.circle_stroke(at, 41. * s, Stroke::new(s, ring.gamma_multiply(0.65)));
                        }
                        let a = at + offset;
                        if classic {
                            p.circle_filled(a + vec2(0., 3. * s), 27. * s, C::BLACK);
                            p.circle(a, 26. * s, if held { DOWN } else { key }, edge(ring));
                            p.circle_stroke(a, 20. * s, edge(ink));
                        } else {
                            p.circle(
                                a,
                                25. * s,
                                if held { DOWN } else { C::from_rgb(35, 50, 70) },
                                Stroke::new(s, ring),
                            );
                            p.circle_stroke(a, 18. * s, edge(ink));
                        }
                        for x in -1..=1 {
                            for y in -1..=1 {
                                p.circle_filled(
                                    a + vec2(x as f32, y as f32) * 6. * s,
                                    if classic { 1.2 } else { 1.6 } * s,
                                    ring,
                                );
                            }
                        }
                        if disabled(i, None) {
                            ui.circle(at, if classic { 53. } else { 50. } * s, tint, red);
                        }
                    }
                    KEYBOARD => {
                        let lit = self.contacts.values().any(|v| matches!(v, Touch::Keyboard));
                        p.circle(at, 15.5 * s, if lit { DOWN } else { ink }, Stroke::new(s, ICE));
                        if disabled(i, None) {
                            ui.circle(at, 15.5 * s, tint, red);
                        }
                        p.rect_stroke(
                            Rect::from_center_size(at, vec2(20., 13.) * s),
                            2. * s,
                            Stroke::new(1.3 * s, WHITE),
                            StrokeKind::Inside,
                        );
                        for row in [-3., 0.] {
                            for col in -2..=2 {
                                p.circle_filled(at + vec2(col as f32 * 3., row) * s, 0.85 * s, WHITE);
                            }
                        }
                        p.rect_filled(Rect::from_center_size(at + vec2(0., 3.) * s, vec2(9., 1.6) * s), s, WHITE);
                    }
                    _ => {
                        let b = BUTTONS[i - 4];
                        let pressed = active(b);
                        let rect = Rect::from_center_size(at, if i <= 7 { vec2(76., 38.) } else { vec2(66., 33.) } * s);
                        if classic {
                            p.rect_filled(rect.translate(vec2(0., 2. * s)), 11. * s, ink);
                            p.rect_filled(rect, 11. * s, if pressed { DOWN } else { key });
                            p.rect_stroke(rect, 11. * s, edge(if pressed { ICE } else { rim }), StrokeKind::Inside);
                            p.text(
                                at,
                                Align2::CENTER_CENTER,
                                if i >= 10 { LABELS[b as usize].to_uppercase() } else { GROUPS[i].to_owned() },
                                FontId::proportional(if i >= 10 { 11. } else { 16. } * s),
                                WHITE,
                            );
                        } else {
                            p.rect_filled(rect, 9. * s, if pressed { DOWN } else { key });
                            p.rect_stroke(rect, 9. * s, edge(if pressed { ICE } else { rim }), StrokeKind::Inside);
                            p.text(at, Align2::CENTER_CENTER, GROUPS[i], FontId::new(14.5 * s, strong.clone()), WHITE);
                        }
                        if disabled(i, None) {
                            ui.rect(rect, if classic { 11. } else { 9. } * s, tint, red, StrokeKind::Inside);
                        }
                    }
                }
            }
        }
        if self.tools_draft.is_some() {
            // Draw the real drawer over the undimmed game, without adding its buttons to hit testing.
            let mut preview = Vec::new();
            self.drawer_bars(&mut preview);
            self.paint_bars(ui.clone(), u, strong.clone(), &color, preview);
        }
        self.paint_bars(ui, u, strong, &color, self.bars());
    }

    fn paint_bars(&self, mut ui: Painter, u: f32, strong: FontFamily, color: &impl Fn(&str) -> C, bars: Vec<Bar>) {
        let box_at = |at, w, h| Rect::from_center_size(at, vec2(w * u, h * u));
        let drawer = bars.iter().any(|bar| bar.action == Action::Drawer);
        if drawer {
            ui.set_opacity(self.tools_draft.map_or(self.settings.tools_opacity, |d| d.opacity) as f32 / 100.);
        }
        let label = |at, text: &str, size: f32, col| {
            ui.text(at, Align2::CENTER_CENTER, text, FontId::new(size * u, strong.clone()), col);
        };
        let regular = |at, align, text: &str, size: f32, col| {
            ui.text(at, align, text, FontId::proportional(size * u), col);
        };
        let gold = color("gold");
        let text = color("text");
        let rim = color("bronze");
        let accent = color("accent");
        let muted = color("muted").lerp_to_gamma(text, 0.35);
        let stroke = |c| Stroke::new(u, c);
        let panel = self.panel();
        let at = |x: f32, y: f32| (panel.center_top() + vec2(x, HEADER_HEIGHT + y)) * u;
        let chrome = |bounds: Rect| tools_panel(&ui, bounds, u, color);
        if self.draft.is_some() || self.mini_draft.is_some() {
            chrome(Rect::from_min_max(panel.min * u, panel.max * u));
            if !self.editor_collapsed {
                ui.line_segment([at(-166., 0.), at(166., 0.)], stroke(rim));
            }
        }
        if !self.editor_collapsed
            && let Some(d) = &self.draft
        {
            let note = |y, s: &str| regular(at(-167., y), Align2::LEFT_CENTER, s, 12.5, muted);
            if self.page != Page::Reset {
                ui.line_segment([at(-167., 181.), at(167., 181.)], stroke(rim.gamma_multiply(0.48)));
            }
            match self.page {
                Page::Layout => {
                    let msg = if self.all {
                        "Tap a control to adjust it. Drag to move it."
                    } else if matches!(self.selected, 2 | 3) {
                        "Stick position"
                    } else if self.selected < 2 {
                        "Drag the group. Sliders adjust this button only."
                    } else {
                        "Drag to move. Sliders affect only this control."
                    };
                    note(166., msg);
                }
                Page::Buttons => {
                    if let Some(button) = self.button {
                        let action = d.bindings[button as usize];
                        label(
                            at(6., 55.),
                            &format!("{}   /   {}", LABELS[button as usize], ACTIONS[action as usize]),
                            13.,
                            gold,
                        );
                    } else {
                        note(99., "Tap a button on the pad to change its action.");
                    }
                }
                Page::Macros => {
                    note(152., "Default triggers     L2   Ctrl macros      R2   Alt macros");
                    note(170., "Use the D-pad to select and Cross to run a macro.");
                }
                Page::Reset => {
                    note(46., "Restore all controls and their default settings?");
                    note(68., "Changes take effect when you save.");
                }
            }
            if !d.bindings.iter().enumerate().any(|(i, &action)| action == 3 && !d.disabled[i]) {
                label(at(23., -24.), "No Confirm", 12., FACES[0]);
            }
        }
        if !self.editor_collapsed
            && let Some(d) = self.mini_draft
        {
            let pt = |x, y: f32| (panel.center() + vec2(x, y - 200.)) * u;
            regular(pt(-167., 87.), Align2::LEFT_CENTER, "Shape", 14., text);
            regular(pt(-167., 239.), Align2::LEFT_CENTER, "Show on map", 14., text);
            regular(
                pt(-167., 318.),
                Align2::LEFT_CENTER,
                if d.enabled { "Drag the map to move it." } else { "Preview only. Enable to show in game." },
                12.5,
                muted,
            );
        }
        if self.about {
            let centre = (self.screen * 0.5).to_pos2() * u;
            let at = |y| centre + vec2(0., y * u);
            chrome(box_at(centre, 412., 264.));
            label(at(-101.), "LoTekkie’s Tools", 20., gold);
            label(at(-74.), "By LoTekkie (Sjshovan)", 15., text);
            ui.line_segment([at(-53.) - vec2(177. * u, 0.), at(-53.) + vec2(177. * u, 0.)], stroke(rim));
            for (y, s) in [
                (-32., "Gamepad and Mini Map  ·  Built into the app"),
                (-9., "Navigator  ·  Bundled Lua mod and native routing"),
                (23., "Vana Client by lenonk  ·  Android port by arusiasotto"),
            ] {
                regular(at(y), Align2::CENTER_CENTER, s, 13.5, text);
            }
            label(at(53.), "github.com/Sjshovan/vana-client", 14., accent);
        }
        if self.tools_draft.is_some() && !drawer {
            let panel = self.tools_panel();
            let centre = panel.center() * u;
            chrome(Rect::from_min_max(panel.min * u, panel.max * u));
            let left = |y| centre + vec2(-167., y) * u;
            label(centre - vec2(0., 87.) * u, "Tools settings", 19., text);
            regular(left(-59.), Align2::LEFT_CENTER, "All Maps", 15., text);
            regular(left(-39.), Align2::LEFT_CENTER, "No key item required", 12.5, muted);
            regular(left(28.), Align2::LEFT_CENTER, "Opacity affects the drawer and tab only", 12.5, muted);
        }
        if let Some(card) = bars.iter().find(|b| b.action == Action::DrawerPanel) {
            let origin = card.area.min * u;
            let pos = |x, y| origin + vec2(x, y) * u;
            chrome(Rect::from_min_max(origin, card.area.max * u));
            label(pos(110., 21.), card.label, 16., text);
            ui.line_segment([pos(12., 40.), pos(320., 40.)], stroke(rim));
            ui.line_segment([pos(112., 49.), pos(112., 154.)], stroke(rim.gamma_multiply(0.65)));
            ui.line_segment([pos(220., 49.), pos(220., 154.)], stroke(rim.gamma_multiply(0.65)));
            chart::compass(&ui, pos(240., 59.), u, gold);
            label(pos(286., 59.), "Mini Map", 13., text);
            if !self.world {
                label(pos(274., 116.), "In game", 13., muted);
            }
            for (x, picture, name) in [(58., Icon::Controller, "Gamepad"), (166., Icon::Map, "Navigator")] {
                icon(&ui, picture, pos(x - 32., 59.), 21. * u, gold);
                label(pos(x + 12., 59.), name, 13., text);
            }
            let info = if !self.world {
                Some(("In game", 116.))
            } else if self.navigator.is_none() {
                Some(("Unavailable", 116.))
            } else if self.navigator == Some(true) && !self.map_ready {
                Some(("Not ready", 95.))
            } else {
                None
            };
            if let Some((status, y)) = info {
                label(pos(166., y), status, 13., muted);
            }
        }
        for b in bars {
            if b.action == Action::DrawerPanel {
                continue;
            }
            let r = Rect::from_min_max(b.area.min * u, b.area.max * u);
            if b.action == Action::Speak {
                let a = r.center() - vec2(22. * u, 0.);
                ui.rect_filled(r, 9. * u, DOWN);
                ui.rect_stroke(r, 9. * u, Stroke::new(u, ICE), StrokeKind::Inside);
                ui.rect_filled(box_at(a - vec2(0., 3.) * u, 7., 12.), 4. * u, WHITE);
                let arc = (0..=12).map(|i| a + Vec2::angled(i as f32 * std::f32::consts::PI / 12.) * 6. * u).collect();
                ui.add(Shape::line(arc, Stroke::new(1.5 * u, WHITE)));
                ui.line_segment([a + vec2(0., 6.) * u, a + vec2(0., 10.) * u], Stroke::new(2. * u, WHITE));
                label(r.center() + vec2(9., 0.) * u, "Speak", 12., WHITE);
                continue;
            }
            if b.action == Action::Drawer {
                let side = self.inward();
                let across = side.rot90();
                // Centre the tucked grid on the physical edge, clipping one row or column.
                let expanded = self.drawer_open();
                let (width, at, size, chevron) = if expanded {
                    (46., 16., 28., 37.)
                } else if self.dragged_tool_anchor().is_some() {
                    (30., 11., 22., 24.5)
                } else {
                    (19., 0., 22., 13.5)
                };
                let along = if expanded { 54. } else { 44. };
                let edge = r.center() - side * (if expanded { 24. } else { 20. } * u);
                let x = |offset: f32| edge + side * offset * u;
                let tab =
                    Rect::from_center_size(x((width - 11.) * 0.5), (side * (width + 11.) + across * along).abs() * u);
                glow(&ui, tab, 10. * u, 10. * u, C::from_black_alpha(118));
                // Follow the screen edge so both colours survive clipping on every dock.
                let rim_width = 1.6 * u;
                glow(&ui, tab, 10. * u, 7. * u, color("glow").gamma_multiply(0.32));
                rounded_gradient(&ui, tab, 10. * u, accent, color("accent2"), side.x == 0.);
                surface(
                    &ui,
                    tab.shrink(rim_width),
                    10. * u - rim_width,
                    color("panel_top"),
                    color("panel_bottom"),
                    Stroke::NONE,
                );
                icon(&ui, Icon::Drawer, x(at), size * u, gold);
                let a = x(chevron);
                let dx = if expanded { -2.7 } else { 2.3 } * u * side;
                let h = if expanded { 6. } else { 4.5 } * u * across;
                ui.add(Shape::line(vec![a - dx - h, a + dx, a - dx + h], Stroke::new(1.65 * u, gold)));
                continue;
            }
            use Action::*;
            let mid = r.center();
            let selected = match b.action {
                Tab(page) => self.page == page,
                Bind(n) => self.button.is_some_and(|i| self.layout().bindings[i as usize] == n),
                All(value) => self.all == value,
                Floating(on) => self.layout().floating[self.selected - 2] == on,
                Classic(on) => self.layout().classic == on,
                AllMaps(on) => self.tools_draft.is_some_and(|d| d.all_maps == on),
                Mode(hold) => self.layout().hold == hold,
                Mini(MiniAction::Shape(round)) => self.mini_draft.is_some_and(|d| d.round == round),
                Mini(MiniAction::Filter(m)) => self.mini_draft.is_some_and(|d| d.shown(m)),
                Disable(false) | Save | Edit | OpenMap | Mini(MiniAction::Edit | MiniAction::Save) => true,
                _ => false,
            };
            match b.action {
                TogglePanel => {
                    let button = r.shrink(2. * u);
                    surface(&ui, button, 8. * u, DOWN, color("panel_bottom"), stroke(accent));
                    let dy = if self.editor_collapsed { 3. } else { -3. };
                    let chevron = [vec2(-6., -dy), vec2(0., dy), vec2(6., -dy)];
                    ui.add(Shape::line(chevron.map(|p| mid + p * u).to_vec(), Stroke::new(2. * u, gold)));
                }
                MovePanel => {
                    let left = r.left_center();
                    for x in [10., 15.] {
                        for y in [-5., 0., 5.] {
                            ui.circle_filled(left + vec2(x, y) * u, 1.3 * u, color("muted"));
                        }
                    }
                    let at = left + vec2(38. * u, 0.);
                    if self.mini_draft.is_some() {
                        chart::compass(&ui, at, u, gold);
                    } else {
                        icon(&ui, Icon::Controller, at, 23. * u, gold);
                    }
                    ui.text(
                        left + vec2(57. * u, 0.),
                        Align2::LEFT_CENTER,
                        b.label,
                        FontId::new(17. * u, strong.clone()),
                        text,
                    );
                }
                AskReset | Restore => {
                    regular(r.right_center() - vec2(6. * u, 0.), Align2::RIGHT_CENTER, b.label, 14., text);
                }
                Tab(_) if self.page != Page::Reset => {
                    let c = if selected { gold } else { muted };
                    if selected {
                        surface(&ui, r, 0., C::TRANSPARENT, gold.gamma_multiply(0.08), Stroke::NONE);
                    }
                    label(mid, b.label, 14., c);
                    ui.line_segment(
                        [r.left_bottom(), r.right_bottom()],
                        Stroke::new(if selected { 2. * u } else { u }, if selected { accent } else { rim }),
                    );
                }
                Slide(kind) => {
                    let (min, max) = kind.range(self.mini_draft.is_some());
                    let value = self.slider_value(kind);
                    let f = (value as f32 - min) / (max - min);
                    regular(mid - vec2(176. * u, 0.), Align2::LEFT_CENTER, b.label, 14., text);
                    let l = r.left_center();
                    let knob = l + vec2(r.width() * f, 0.);
                    let track = Rect::from_center_size(mid, vec2(r.width(), 8. * u));
                    ui.rect_filled(track, 5. * u, color("charcoal"));
                    ui.rect_stroke(track, 5. * u, stroke(rim.gamma_multiply(0.54)), StrokeKind::Outside);
                    ui.rect_filled(
                        Rect::from_center_size(l + vec2(r.width() * f * 0.5, 0.), vec2(r.width() * f, 7. * u)),
                        4. * u,
                        rim,
                    );
                    glow(
                        &ui,
                        Rect::from_center_size(knob, Vec2::splat(17. * u)),
                        9. * u,
                        7. * u,
                        gold.gamma_multiply(0.4),
                    );
                    ui.circle_filled(knob, 8. * u, gold);
                    let unit = if self.mini_draft.is_some() && kind == Slider::Size { "" } else { "%" };
                    regular(mid + vec2(158. * u, 0.), Align2::RIGHT_CENTER, &format!("{value}{unit}"), 14., gold);
                }
                action => {
                    let danger = (action == Mini(MiniAction::Power) && self.settings.mini_map.enabled)
                        || matches!(action, Disable(true) | Reset | MapPower(false))
                        || action == Power && self.settings.enabled;
                    let (top, bottom, line) = if danger {
                        (C::from_rgb(182, 54, 80), C::from_rgb(131, 30, 54), C::from_rgb(255, 120, 137))
                    } else if selected {
                        (C::from_rgb(18, 72, 102), C::from_rgb(17, 48, 78), accent)
                    } else {
                        (C::from_rgb(34, 55, 80), C::from_rgb(18, 29, 49), rim)
                    };
                    surface(&ui, r, 7. * u, top, bottom, stroke(line));
                    let c = if danger {
                        WHITE
                    } else if selected {
                        gold
                    } else {
                        text
                    };
                    if action == DrawerSettings {
                        icon(&ui, Icon::Settings, mid, 21. * u, gold);
                    } else if let Mini(MiniAction::Filter(m)) = action {
                        ui.circle(
                            mid - vec2(0., 22. * u),
                            4. * u,
                            if selected { chart::tint(m) } else { C::TRANSPARENT },
                            stroke(chart::tint(m)),
                        );
                        label(mid, b.label, 12., if selected { text } else { muted });
                    } else if let Mode(hold) = action {
                        label(mid - vec2(0., 20. * u), b.label, 15., c);
                        let lines = if hold {
                            ["Hold to keep open.", "Release to close."]
                        } else {
                            ["Tap to open.", "Tap again to close."]
                        };
                        for (i, line) in lines.into_iter().enumerate() {
                            label(mid + vec2(0., (4. + i as f32 * 16.) * u), line, 12., text);
                        }
                    } else {
                        label(mid, b.label, if matches!(action, Bind(_)) { 11.5 } else { 13.5 }, c);
                    }
                }
            }
        }
        if self.save_failed && !(drawer && self.tools_draft.is_some()) {
            label(pos2(self.screen.x * 0.5 * u, 22. * u), "Could not save controls", 13., FACES[0]);
        }
    }
}
