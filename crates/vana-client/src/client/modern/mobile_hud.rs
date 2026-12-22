//! Non-destructive edge-first packing with central overflow for known HUD panels.
use egui::{Pos2, Rect, Vec2, pos2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

pub(super) fn corner(id: &str) -> Option<Corner> {
    use Corner::*;
    Some(match id {
        "status"
        | "buffs"
        | "cast"
        | "pending"
        | "countdown"
        | "objective"
        | "timers_recasts"
        | "timers_buffs"
        | "timers_debuffs"
        | "mod:job-gauges:gauges"
        | "mod:equipment-grid:grid" => TopLeft,
        "minimap" | "widescan" | "skillchains" | "regime" => TopRight,
        "chat" | "where" | "mod:mobile-ui:mui_where" => BottomLeft,
        "mod:mobile-ui:mui_dock" => TopRight,
        "party"
        | "alliance1"
        | "alliance2"
        | "target"
        | "focus"
        | "mod:mobile-ui:mui_party"
        | "mod:mobile-ui:mui_alliance"
        | "mod:mobile-ui:mui_targets"
        | "mod:inventory-hud:bags" => BottomRight,
        _ => return None,
    })
}

pub(super) fn hint(c: Corner) -> (f32, f32) {
    match c {
        Corner::TopLeft => (0.008, 0.055),
        Corner::TopRight => (-0.008, 0.055),
        Corner::BottomLeft => (0.008, 0.70),
        Corner::BottomRight => (-0.008, 0.70),
    }
}

/// Preserve the existing corner layout where it fits, then pack into empty edge
/// strips and progressively inward. Never overlap when a gap of the right size exists.
pub(super) fn place(screen: Rect, size: Vec2, preferred: Corner, occupied: &[Rect]) -> Option<Pos2> {
    use Corner::*;
    if !size.x.is_finite() || !size.y.is_finite() || size.x <= 0.0 || size.y <= 0.0 {
        return None;
    }
    let order = match preferred {
        TopLeft => [TopLeft, BottomLeft, TopRight, BottomRight],
        TopRight => [TopRight, BottomRight, TopLeft, BottomLeft],
        BottomLeft => [BottomLeft, TopLeft, BottomRight, TopRight],
        BottomRight => [BottomRight, TopRight, BottomLeft, TopLeft],
    };
    let gap = 6.0;
    for c in order {
        let left = matches!(c, TopLeft | BottomLeft);
        let top = matches!(c, TopLeft | TopRight);
        let x = if left { screen.min.x + gap } else { screen.max.x - gap - size.x };
        let mut y = if top { screen.min.y + 32.0 } else { screen.max.y - gap - size.y };
        let side = screen.width() * 0.37;
        if size.x + gap > side || size.y + gap > screen.height() - 38.0 {
            continue;
        }
        for _ in 0..=occupied.len() {
            let r = Rect::from_min_size(pos2(x, y), size);
            if r.min.y < screen.min.y + 32.0 || r.max.y > screen.max.y - gap {
                break;
            }
            let collisions: Vec<_> = occupied.iter().filter(|o| o.expand(gap).intersects(r)).collect();
            if collisions.is_empty() {
                return Some(r.min);
            }
            y = if top {
                collisions.iter().map(|o| o.max.y + gap + 0.5).fold(y, f32::max)
            } else {
                collisions.iter().map(|o| o.min.y - gap - 0.5 - size.y).fold(y, f32::min)
            };
        }
    }
    search(screen, size, preferred, occupied, false)
}

const GAP: f32 = 6.5;

fn area(r: Rect) -> f32 {
    r.width().max(0.0) * r.height().max(0.0)
}

/// Candidate coordinates are the screen edges, protected middle boundaries,
/// and both sides of every occupied box. Cross-products find narrow unused
/// gaps without relying on drawing order or a coarse fixed grid.
fn search(screen: Rect, size: Vec2, preferred: Corner, occupied: &[Rect], allow_overlap: bool) -> Option<Pos2> {
    if !size.x.is_finite() || !size.y.is_finite() || size.x <= 0.0 || size.y <= 0.0 {
        return None;
    }
    let usable =
        Rect::from_min_max(pos2(screen.min.x + GAP, screen.min.y + 32.0), pos2(screen.max.x - GAP, screen.max.y - GAP));
    if size.x > usable.width() || size.y > usable.height() {
        return None;
    }
    let centre = Rect::from_center_size(screen.center(), egui::vec2(screen.width() * 0.26, screen.height() * 0.46));
    let max_x = usable.max.x - size.x;
    let max_y = usable.max.y - size.y;
    let mut xs = vec![usable.min.x, max_x, screen.center().x - size.x * 0.5, centre.min.x - size.x, centre.max.x];
    let mut ys = vec![usable.min.y, max_y, screen.center().y - size.y * 0.5, centre.min.y - size.y, centre.max.y];
    let obstacles: Vec<Rect> =
        occupied.iter().copied().filter(|r| r.is_finite() && r.is_positive()).map(|r| r.expand(GAP)).collect();
    for o in &obstacles {
        xs.extend([o.min.x - size.x, o.max.x]);
        ys.extend([o.min.y - size.y, o.max.y]);
    }
    for x in &mut xs {
        *x = x.clamp(usable.min.x, max_x);
    }
    for y in &mut ys {
        *y = y.clamp(usable.min.y, max_y);
    }
    xs.sort_by(f32::total_cmp);
    xs.dedup();
    ys.sort_by(f32::total_cmp);
    ys.dedup();
    let left = matches!(preferred, Corner::TopLeft | Corner::BottomLeft);
    let top = matches!(preferred, Corner::TopLeft | Corner::TopRight);
    let preferred_pos = pos2(if left { usable.min.x } else { max_x }, if top { usable.min.y } else { max_y });
    let mut best: Option<([f32; 4], Pos2)> = None;
    for x in xs {
        for &y in &ys {
            let at = pos2(x, y);
            let r = Rect::from_min_size(at, size);
            let overlap = obstacles.iter().map(|o| area(r.intersect(*o))).sum::<f32>();
            if !allow_overlap && overlap > 0.01 {
                continue;
            }
            let intrusion = area(r.intersect(centre));
            // First avoid all collisions, then keep the middle as open as possible.
            // Prefer a top/bottom strip when side columns are exhausted.
            let edge = (r.min.y - usable.min.y).min(usable.max.y - r.max.y).max(0.0);
            let affinity = (at - preferred_pos).length_sq();
            let score = [overlap, intrusion, edge, affinity];
            let better = best.as_ref().is_none_or(|(old, _)| {
                score
                    .iter()
                    .zip(old.iter())
                    .find_map(|(a, b)| match a.total_cmp(b) {
                        std::cmp::Ordering::Less => Some(true),
                        std::cmp::Ordering::Greater => Some(false),
                        _ => None,
                    })
                    .unwrap_or(false)
            });
            if better {
                best = Some((score, at));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Only when no collision-free placement exists: keep the panel accessible
/// with the smallest total overlap instead of returning to a crowded corner.
pub(super) fn least_overlap(screen: Rect, size: Vec2, preferred: Corner, occupied: &[Rect]) -> Option<Pos2> {
    search(screen, size, preferred, occupied, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_hud_only() {
        assert_eq!(corner("mod:job-gauges:gauges"), Some(Corner::TopLeft));
        assert_eq!(corner("window"), None);
        assert_eq!(corner("mod:other:dialog"), None);
    }

    #[test]
    fn four_corners_stack_without_overlap() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1000.0, 500.0));
        let mut occupied = Vec::new();
        for c in [Corner::TopLeft, Corner::TopLeft, Corner::TopRight, Corner::BottomLeft, Corner::BottomRight] {
            let size = egui::vec2(210.0, 80.0);
            let r = Rect::from_min_size(place(screen, size, c, &occupied).unwrap(), size);
            assert!(screen.contains_rect(r));
            assert!(r.max.x <= 370.0 || r.min.x >= 630.0);
            assert!(!occupied.iter().any(|o: &Rect| o.intersects(r)));
            occupied.push(r);
        }
    }

    #[test]
    fn wide_hud_can_use_top_strip() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 250.0));
        let size = egui::vec2(400.0, 32.0);
        let r = Rect::from_min_size(place(screen, size, Corner::TopLeft, &[]).unwrap(), size);
        assert!(screen.contains_rect(r));
        assert!(r.min.y >= 32.0 && r.max.y <= 67.5);
        assert!(place(screen, egui::vec2(900.0, 60.0), Corner::TopLeft, &[]).is_none());
        assert!(place(screen, egui::vec2(150.0, 60.0), Corner::TopLeft, &[screen]).is_none());
    }

    #[test]
    fn filled_sides_use_top_then_bottom_and_inward() {
        let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 500.0));
        let mut occupied = vec![
            Rect::from_min_max(pos2(0.0, 32.0), pos2(369.0, 494.0)),
            Rect::from_min_max(pos2(631.0, 32.0), pos2(1000.0, 494.0)),
        ];
        let size = egui::vec2(200.0, 80.0);
        for _ in 0..2 {
            let r = Rect::from_min_size(place(screen, size, Corner::TopLeft, &occupied).unwrap(), size);
            assert!(screen.contains_rect(r) && !occupied.iter().any(|o| o.intersects(r)));
            assert!(r.max.y <= 135.0 || r.min.y >= 365.0);
            occupied.push(r);
        }
        let r = Rect::from_min_size(place(screen, size, Corner::TopLeft, &occupied).unwrap(), size);
        assert!(screen.contains_rect(r) && !occupied.iter().any(|o| o.intersects(r)));
        assert!(r.center().x > 375.0 && r.center().x < 625.0);
        // The third box occupies the gap between the first two overflow boxes.
        // Exactly GAP points of clearance is valid; the lower edge may equal
        // 407.0 in this fixture. Check the actual geometry, not a strict
        // hard-coded boundary which rejects a correct placement.
        assert!(r.min.y >= occupied[2].max.y + GAP);
        assert!(r.max.y <= occupied[3].min.y - GAP);
        assert!(
            area(r.intersect(Rect::from_center_size(
                screen.center(),
                egui::vec2(screen.width() * 0.26, screen.height() * 0.46)
            ))) > 0.0
        );
    }

    #[test]
    fn saturated_viewport_keeps_window_reachable() {
        let screen = Rect::from_min_max(pos2(20.0, 10.0), pos2(820.0, 510.0));
        let size = egui::vec2(150.0, 60.0);
        assert!(place(screen, size, Corner::TopRight, &[screen]).is_none());
        let r = Rect::from_min_size(least_overlap(screen, size, Corner::TopRight, &[screen]).unwrap(), size);
        assert!(screen.contains_rect(r));
    }
}
