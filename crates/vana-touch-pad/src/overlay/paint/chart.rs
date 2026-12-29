use super::*;

pub(super) fn tint(m: Marker) -> C {
    match m {
        Marker::Npc => C::from_rgb(95, 246, 171),
        Marker::Mob => C::from_rgb(255, 117, 99),
        Marker::Player => C::from_rgb(244, 248, 255),
        Marker::Party => C::from_rgb(94, 183, 255),
        Marker::Pin => C::from_rgb(216, 148, 255),
        Marker::Destination => C::from_rgb(255, 201, 71),
    }
}
pub(super) fn compass(p: &Painter, c: Pos2, u: f32, col: C) {
    p.circle_stroke(c, 9. * u, Stroke::new(1.45 * u, col));
    let a = c + vec2(4., -5.) * u;
    let b = c + vec2(-4., 5.) * u;
    let shift = vec2(2.8, 2.3) * u;
    p.add(Shape::convex_polygon(vec![a, c + shift, b, c - shift], col, Stroke::NONE));
}

// Clip a segment analytically, including the case where both endpoints are off the disc.
fn clip(a: Vec2, b: Vec2, r: f32) -> Option<[Vec2; 2]> {
    let d = b - a;
    let len = d.length_sq();
    if len < 1e-6 {
        return None;
    }
    let t = -d.dot(a) / len;
    let delta = (r * r - (a + d * t).length_sq()) / len;
    if delta < 0. {
        return None;
    }
    let span = delta.sqrt();
    let (start, end) = ((t - span).max(0.), (t + span).min(1.));
    (start < end).then(|| [a + d * start, a + d * end])
}

impl Overlay {
    pub(super) fn paint_chart(&self, ui: &Painter, u: f32, accent: C, violet: C) {
        let config = self.mini_draft.unwrap_or(self.settings.mini_map);
        let area = config.bounds(self.screen);
        let c = area.center() * u;
        let r = area.width() * u / 2.;
        let mut p = ui.clone();
        p.set_opacity(config.opacity as f32 / 100.);
        let count = if config.round { 64 } else { 4 };
        let points = (0..count)
            .map(|i| {
                if config.round {
                    Vec2::angled(i as f32 * std::f32::consts::TAU / count as f32)
                } else {
                    [vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)][i]
                }
            })
            .collect::<Vec<_>>();
        let border = |radius: f32| points.iter().map(|v| c + *v * radius).collect::<Vec<_>>();
        p.add(Shape::convex_polygon(border(r + 3. * u), C::from_rgb(12, 23, 44), Stroke::new(1.6 * u, violet)));
        let Some(frame) = &self.mini_frame else {
            p.text(c, Align2::CENTER_CENTER, "No map", FontId::proportional(12. * u), WHITE);
            p.add(Shape::closed_line(border(r), Stroke::new(1.5 * u, accent)));
            return;
        };
        let span = 128. * 100. / config.zoom as f32;
        let scale = 2. * r / span;
        let mut mesh = Mesh::with_texture(frame.texture);
        for v in std::iter::once(&Vec2::ZERO).chain(&points) {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: c + *v * r,
                uv: frame.uv + *v * (span / 1024.),
                color: WHITE,
            });
        }
        for i in 0..count as u32 {
            mesh.add_triangle(0, i + 1, (i + 1) % count as u32 + 1);
        }
        p.add(Shape::mesh(mesh));
        let inner = p.with_clip_rect(Rect::from_center_size(c, Vec2::splat(2. * r)));
        let edge = Stroke::new(u, C::from_black_alpha(225));
        let limit = |v: Vec2| if config.round { v.length() } else { v.x.abs().max(v.y.abs()) };
        for pair in frame.route.windows(2) {
            let (a, b) = (pair[0] * scale, pair[1] * scale);
            if a.x.min(b.x) > r || a.x.max(b.x) < -r || a.y.min(b.y) > r || a.y.max(b.y) < -r {
                continue;
            }
            let line = if config.round {
                let Some(segment) = clip(a, b, r - 2. * u) else { continue };
                segment.map(|v| c + v)
            } else {
                [c + a, c + b]
            };
            inner.line_segment(line, Stroke::new(5. * u, C::from_rgb(10, 43, 65)));
            inner.line_segment(line, Stroke::new(3. * u, ICE));
        }
        for &(offset, kind) in &frame.dots {
            if !config.shown(kind) {
                continue;
            }
            let mut v = offset * scale;
            let l = limit(v);
            if l > r - 7. * u {
                if kind != Marker::Destination {
                    continue;
                }
                v *= (r - 7. * u) / l;
            }
            let at = c + v;
            if matches!(kind, Marker::Pin | Marker::Destination) {
                let size = if kind == Marker::Pin { 4.5 } else { 6. };
                inner.add(Shape::convex_polygon(
                    [Vec2::RIGHT, Vec2::UP, Vec2::LEFT, Vec2::DOWN].map(|v| at + v * (size * u)).into_iter().collect(),
                    tint(kind),
                    edge,
                ));
                inner.circle_filled(at, 1.8 * u, INK);
            } else {
                inner.circle(at, 2.8 * u, tint(kind), edge);
            }
        }
        // Match Navigator's screen scale, allowing space for north on the smallest map.
        let radius = 9. * u * (self.screen.x / 1024.).min(self.screen.y / 540.);
        let radius = radius.min((r - 12. * u) / crate::player_marker::REACH);
        p.add(Shape::mesh(crate::player_marker(c, radius, Some(frame.facing))));
        p.add(Shape::closed_line(border(r), Stroke::new(1.5 * u, accent)));
        let north = c - vec2(0., r - 7. * u);
        p.circle_filled(north, 8. * u, INK);
        p.text(north, Align2::CENTER_CENTER, "N", FontId::proportional(11. * u), WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clip_crossings_and_skip_offscreen_segments() {
        assert_eq!(clip(vec2(-10., 0.), vec2(10., 0.), 5.), Some([vec2(-5., 0.), vec2(5., 0.)]));
        assert_eq!(clip(Vec2::ZERO, vec2(20., 0.), 5.), Some([Vec2::ZERO, vec2(5., 0.)]));
        assert!(clip(vec2(-10., 6.), vec2(10., 6.), 5.).is_none());
        assert!(clip(Vec2::ZERO, Vec2::ZERO, 5.).is_none());
    }
}
