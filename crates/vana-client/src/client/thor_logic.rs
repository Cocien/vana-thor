//! Pure layout and catalog helpers for the companion. No GPU, no Android.

/// Game-font cap height we lay text out for, in millimetres. The glyph is about 13 layout units.
const TEXT_MM: f32 = 2.6;
/// Smallest control, in millimetres. 7 mm is about 48 dp.
const MIN_MM: f32 = 7.0;
pub const TAB_COUNT: u32 = 7;

pub const WIKI_HOME: &str = "https://www.bg-wiki.com";

/// Device pixels for `mm` millimetres at Android density (`dpi / 160`).
pub fn mm_to_px(mm: f32, density: f32) -> f32 {
    let d = if density.is_finite() && density >= 0.5 { density } else { 1.0 };
    mm / 25.4 * (d * 160.0)
}

/// How the tab strip fits. Narrow and portrait panels wrap, or drop to a menu when wrapping would
/// eat the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabMode {
    /// `rows` strips. `cols` is a full row; the last row can be short.
    Wrap { rows: u32, cols: u32 },
    /// One Menu button. The tab names are a second level.
    Menu,
}

/// Layout for one second-display size. Coordinates are layout units; `scale` is device pixels per unit.
#[derive(Clone, Copy, Debug)]
pub struct ScreenLayout {
    /// Device pixels per layout unit. The layout test checks `scale * target` against 7 mm.
    #[allow(dead_code)]
    pub scale: f32,
    pub size: [u32; 2],
    /// Minimum control, in layout units. `scale * target` is at least 7 mm.
    pub target: f32,
    pub tabs: TabMode,
    /// Height of the tab strip. The page starts under it.
    #[allow(dead_code)]
    pub tab_h: f32,
    /// Page under the tab strip (x, y, w, h). The map fills this rectangle.
    pub body: [f32; 4],
    /// Taller than wide. The layout test checks portrait panels wrap or use the menu.
    #[allow(dead_code)]
    pub portrait: bool,
}

/// Layout for a panel of `px` device pixels at `density`. Any second display: the scale comes from
/// the density and a readable text size, and controls stay at least 7 mm.
pub fn screen_layout(px: [u32; 2], density: f32) -> ScreenLayout {
    let density = if density.is_finite() && density >= 0.5 { density } else { 1.0 };
    let (pw, ph) = (px[0].max(1) as f32, px[1].max(1) as f32);
    let text_px = mm_to_px(TEXT_MM, density).max(12.0);
    let touch_px = mm_to_px(MIN_MM, density);
    let scale = (text_px / 13.0).max(1.0);
    let target = (touch_px / scale).ceil().max(16.0);
    let size = [(pw / scale).round().max(1.0) as u32, (ph / scale).round().max(1.0) as u32];
    let (lw, lh) = (size[0] as f32, size[1] as f32);
    let portrait = ph > pw + 1.0;
    let tabs = choose_tabs(lw, lh, target, portrait);
    let tab_h = match tabs {
        TabMode::Wrap { rows, .. } => rows as f32 * target,
        TabMode::Menu => target,
    };
    let margin = 4.0_f32.min(target * 0.25);
    let body = [margin, tab_h + margin, (lw - margin * 2.0).max(1.0), (lh - tab_h - margin * 2.0).max(1.0)];
    ScreenLayout { scale, size, target, tabs, tab_h, body, portrait }
}

fn choose_tabs(lw: f32, lh: f32, target: f32, portrait: bool) -> TabMode {
    let min_w = target * 2.2;
    let cols = ((lw - 8.0) / min_w).floor().max(1.0) as u32;
    let cols = cols.min(TAB_COUNT).max(1);
    let rows = TAB_COUNT.div_ceil(cols);
    let strip = rows as f32 * target;
    let body_h = lh - strip - 8.0;
    let narrow = lw < target * 8.0;
    if portrait || narrow {
        if rows <= 3 && body_h >= target * 3.0 {
            return TabMode::Wrap { rows, cols };
        }
        return TabMode::Menu;
    }
    if rows == 1 {
        return TabMode::Wrap { rows: 1, cols: TAB_COUNT };
    }
    if body_h >= target * 3.0 { TabMode::Wrap { rows, cols } } else { TabMode::Menu }
}

/// Where the 4×4 gear grid and the status panel sit. Side by side when both fit, otherwise stacked.
pub fn gear_place(body: [f32; 4], target: f32) -> ([f32; 4], [f32; 4]) {
    let cell = if body[2] >= target * 4.0 { target } else { (body[2] / 4.0).max(1.0) };
    let grid_w = cell * 4.0;
    let grid_h = cell * 4.0;
    let top = body[1] + target * 0.45;
    if body[2] >= grid_w + target * 3.0 && body[3] >= grid_h {
        let grid = [body[0], top, grid_w, grid_h];
        let status = [body[0] + grid_w + 6.0, body[1], (body[2] - grid_w - 8.0).max(1.0), body[3]];
        (grid, status)
    } else {
        let grid = [body[0], top, grid_w.min(body[2]), grid_h];
        let y = top + grid_h + 4.0;
        let status = [body[0], y, body[2], (body[1] + body[3] - y).max(1.0)];
        (grid, status)
    }
}

/// Letter keys per row, and whether the key block is taller than `avail_h` (the page scrolls).
pub fn key_plan(body_w: f32, avail_h: f32, target: f32, letters: u32) -> (u32, bool) {
    let per = ((body_w - 4.0) / target.max(1.0)).floor().max(1.0) as u32;
    let per = per.min(10).max(1);
    let rows = letters.div_ceil(per) + 1;
    let scroll = rows as f32 * target > avail_h + 0.5;
    (per, scroll)
}

pub fn to_layout(px: [f32; 2], screen: [u32; 2], layout: [u32; 2]) -> [f32; 2] {
    [px[0] * layout[0] as f32 / screen[0].max(1) as f32, px[1] * layout[1] as f32 / screen[1].max(1) as f32]
}

pub fn to_px(layout_xywh: [f32; 4], screen: [u32; 2], layout: [u32; 2]) -> [i32; 4] {
    let sx = screen[0] as f32 / layout[0].max(1) as f32;
    let sy = screen[1] as f32 / layout[1].max(1) as f32;
    [
        (layout_xywh[0] * sx).round() as i32,
        (layout_xywh[1] * sy).round() as i32,
        (layout_xywh[2] * sx).round() as i32,
        (layout_xywh[3] * sy).round() as i32,
    ]
}

#[derive(Clone, Copy)]
pub struct Bag {
    pub container: u8,
    pub name: &'static str,
}

const BAGS: &[Bag] = &[
    Bag { container: 0, name: "Inventory" },
    Bag { container: 1, name: "Mog Safe" },
    Bag { container: 9, name: "Mog Safe 2" },
    Bag { container: 2, name: "Storage" },
    Bag { container: 4, name: "Locker" },
    Bag { container: 5, name: "Satchel" },
    Bag { container: 6, name: "Sack" },
    Bag { container: 7, name: "Case" },
    Bag { container: 8, name: "Wardrobe 1" },
    Bag { container: 10, name: "Wardrobe 2" },
    Bag { container: 11, name: "Wardrobe 3" },
    Bag { container: 12, name: "Wardrobe 4" },
    Bag { container: 13, name: "Wardrobe 5" },
    Bag { container: 14, name: "Wardrobe 6" },
    Bag { container: 15, name: "Wardrobe 7" },
    Bag { container: 16, name: "Wardrobe 8" },
];

/// Containers the player can open. Same unlock rules as `items::usable`, without that menu's
/// "standing at the moogle" checks. Sack and wardrobes 2–8 are locked at size 0. Case (7) and
/// wardrobe 1 (8) are not locked by size, and neither is container 3 (temporary items; not listed).
/// Satchel needs at least 30 slots, Mog Safe 2 needs the mog-house floors, and the locker needs its
/// lease (`sizes2`).
pub fn open_bags(sizes: &[u8], locker_leased: bool, mh_floors: bool) -> Vec<Bag> {
    BAGS.iter()
        .copied()
        .filter(|b| {
            let n = sizes.get(b.container as usize).copied().unwrap_or(0);
            match b.container {
                4 => locker_leased,
                5 => n >= 0x1e,
                6 | 10..=16 => n != 0,
                9 => mh_floors,
                _ => true,
            }
        })
        .collect()
}

/// A sent line worth a shortcut chip: a `/` command that is not only a chat channel.
pub fn command_chip(line: &str) -> Option<String> {
    const CHANNELS: &[&str] = &[
        "/s",
        "/say",
        "/sh",
        "/shout",
        "/p",
        "/party",
        "/l",
        "/linkshell",
        "/l2",
        "/linkshell2",
        "/t",
        "/tell",
        "/yell",
        "/u",
        "/unity",
        "/aj",
        "/assistj",
        "/ae",
        "/assiste",
    ];
    let t = line.trim();
    let cmd = t.split_whitespace().next().unwrap_or("");
    let low = cmd.to_ascii_lowercase();
    if !low.starts_with('/') || low.len() < 2 || CHANNELS.contains(&low.as_str()) {
        return None;
    }
    let shown: String = t.chars().take(48).collect();
    (!shown.is_empty()).then_some(shown)
}

/// BG-Wiki page for a quest or mission title. A title that is only letters, digits and a little
/// punctuation becomes `/ffxi/Title_With_Underscores`. Anything else uses the site search.
pub fn wiki_url(title: &str) -> String {
    let t = title.trim().trim_start_matches('+').trim_matches('_').trim();
    let clean =
        !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '\'' | '-' | ':' | '.'));
    if clean {
        let slug: String = t.chars().map(|c| if c == ' ' { '_' } else { c }).collect();
        format!("{WIKI_HOME}/ffxi/{}", percent(&slug))
    } else {
        format!("{WIKI_HOME}/index.php?search={}", percent(t))
    }
}

pub fn search_url(query: &str) -> String {
    format!("{WIKI_HOME}/index.php?search={}", percent(query.trim()))
}

fn percent(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'~') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

#[derive(Clone, Copy)]
struct Box4 {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

fn overlap(a: Box4, b: Box4) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/// Label origins for `(x, y, distance, text width)`. Nearest first. A label that cannot sit
/// beside, under, or left of its dot without crossing one already placed is skipped (`None`).
pub fn place_labels(dots: &[(f32, f32, f32, f32)], line_h: f32) -> Vec<Option<(f32, f32)>> {
    let mut order: Vec<usize> = (0..dots.len()).collect();
    order.sort_by(|a, b| dots[*a].2.partial_cmp(&dots[*b].2).unwrap_or(std::cmp::Ordering::Equal));
    let mut placed: Vec<Box4> = Vec::new();
    let mut out = vec![None; dots.len()];
    for i in order {
        let (x, y, _, w) = dots[i];
        let w = w.max(8.0);
        let h = line_h;
        let candidates = [(x + 5.0, y - h), (x + 5.0, y + 2.0), (x - w - 4.0, y - h), (x + 5.0, y - h * 2.0)];
        for (lx, ly) in candidates {
            let r = Box4 { x: lx, y: ly, w, h };
            if placed.iter().all(|p| !overlap(*p, r)) {
                placed.push(r);
                out[i] = Some((lx, ly));
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_keep_a_7mm_target_and_fill_the_page() {
        let sizes = [[1240u32, 1080], [1080, 1240], [1920, 1080], [1080, 1920], [800, 480], [720, 720]];
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes {
                let l = screen_layout(px, density);
                let touch = l.scale * l.target;
                let need = mm_to_px(7.0, density);
                assert!(touch + 0.6 >= need, "{px:?} d={density} touch={touch} need={need} {l:?}");
                assert!(l.body[2] + 8.0 >= l.size[0] as f32, "map width {l:?}");
                assert!(l.body[1] + 0.1 >= l.tab_h, "body below tabs {l:?}");
                assert!(l.body[1] + l.body[3] <= l.size[1] as f32 + 1.0, "body inside panel {l:?}");
                let portrait = px[1] > px[0];
                let narrow = px[0] <= 720;
                if portrait || narrow {
                    match l.tabs {
                        TabMode::Menu => {}
                        TabMode::Wrap { rows, .. } => assert!(rows >= 2, "portrait/narrow wraps {px:?} {l:?}"),
                    }
                }
            }
        }
        let wide = screen_layout([1920, 1080], 2.5);
        assert_eq!(wide.tabs, TabMode::Wrap { rows: 1, cols: TAB_COUNT }, "{wide:?}");
        let tall = screen_layout([1080, 1920], 2.5);
        assert!(tall.portrait && matches!(tall.tabs, TabMode::Wrap { rows: 2, .. } | TabMode::Menu));
        let square = screen_layout([720, 720], 3.0);
        assert!(matches!(square.tabs, TabMode::Menu | TabMode::Wrap { rows: 2.., .. }), "{square:?}");
    }

    #[test]
    fn bags_match_usable_size_rules() {
        let mut sizes = [0u8; 18];
        let ids =
            |s: &[u8], lease, floors| -> Vec<u8> { open_bags(s, lease, floors).iter().map(|b| b.container).collect() };
        let base = ids(&sizes, false, false);
        // Inventory, safe, storage, case and wardrobe 1 are not locked by size. Container 3 is not listed.
        for c in [0, 1, 2, 7, 8] {
            assert!(base.contains(&c), "{c} in {base:?}");
        }
        assert!(!base.contains(&3));
        assert!(!base.contains(&4));
        assert!(!base.contains(&5));
        assert!(!base.contains(&6));
        assert!(!base.contains(&9));
        assert!(base.iter().all(|c| !(10..=16).contains(c)));
        sizes[6] = 1;
        assert!(ids(&sizes, false, false).contains(&6));
        sizes[10] = 1;
        assert!(ids(&sizes, false, false).contains(&10));
        sizes[8] = 0;
        assert!(ids(&sizes, false, false).contains(&8));
        sizes[7] = 0;
        assert!(ids(&sizes, false, false).contains(&7));
        sizes[5] = 10;
        assert!(!ids(&sizes, true, true).contains(&5));
        sizes[5] = 0x1e;
        assert!(ids(&sizes, true, true).contains(&5));
        assert!(ids(&sizes, true, false).contains(&4));
        assert!(!ids(&sizes, false, false).contains(&4));
        assert!(!ids(&sizes, true, false).contains(&9));
        assert!(ids(&sizes, true, true).contains(&9));
    }

    #[test]
    fn chips_are_slash_commands_not_chat() {
        assert_eq!(command_chip("  /ma Cure <t>  ").as_deref(), Some("/ma Cure <t>"));
        assert_eq!(command_chip("/check").as_deref(), Some("/check"));
        assert!(command_chip("/say hello").is_none());
        assert!(command_chip("/tell Maat hi").is_none());
        assert!(command_chip("hello").is_none());
    }

    #[test]
    fn wiki_urls() {
        assert_eq!(wiki_url("The Usual"), "https://www.bg-wiki.com/ffxi/The_Usual");
        assert_eq!(wiki_url("+The Usual"), "https://www.bg-wiki.com/ffxi/The_Usual");
        assert!(wiki_url("What?").contains("search=What%3F"));
        assert!(search_url("mandy").ends_with("search=mandy"));
    }

    #[test]
    fn nearest_label_wins_a_collision() {
        // Two dots on top of each other. The nearer one (dist 1) takes the spot on the right;
        // the farther one still fits underneath.
        let dots = [(10.0, 10.0, 5.0, 40.0), (10.0, 10.0, 1.0, 40.0)];
        let at = place_labels(&dots, 12.0);
        assert_eq!(at[1], Some((15.0, -2.0)));
        assert!(at[0].is_some());
        assert_ne!(at[0], at[1]);
    }
}
