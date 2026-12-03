//! Pure layout and catalog helpers for the companion. No GPU, no Android.

/// Device pixels per layout unit. A 16-unit control is 48 px on the 1240-wide panel, and the
/// game font (about 13 px) lands near 40 px, which can be read at arm's length on the 3.9" screen.
const SCALE: f32 = 3.0;

/// The page under the tab strip (x, y, w, h), in layout pixels. The map fills this rectangle.
pub fn page_body(layout: [u32; 2]) -> [f32; 4] {
    let (lw, lh) = (layout[0] as f32, layout[1] as f32);
    [4.0, 40.0, (lw - 8.0).max(1.0), (lh - 44.0).max(1.0)]
}

pub const WIKI_HOME: &str = "https://www.bg-wiki.com";

pub fn layout_of(px: [u32; 2]) -> [u32; 2] {
    [
        ((px[0].max(1) as f32) / SCALE).round().max(160.0) as u32,
        ((px[1].max(1) as f32) / SCALE).round().max(120.0) as u32,
    ]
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

/// Containers the player can use, matching `items::usable` for what is actually unlocked. Every size
/// counts an extra slot (Inventory's is the gil slot), so size <= 1 is locked. Satchel needs at least
/// 30, Mog Safe 2 needs the mog-house floors, and the locker needs its lease (`sizes2`).
pub fn open_bags(sizes: &[u8], locker_leased: bool, mh_floors: bool) -> Vec<Bag> {
    BAGS.iter()
        .copied()
        .filter(|b| {
            let n = sizes.get(b.container as usize).copied().unwrap_or(0);
            if n <= 1 {
                return false;
            }
            match b.container {
                4 => locker_leased,
                5 => n >= 0x1e,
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
    fn touch_targets_are_at_least_48_px_on_the_thor_panel() {
        let screen = [1240u32, 1080];
        let layout = layout_of(screen);
        let unit = screen[0] as f32 / layout[0] as f32;
        assert!(unit * 16.0 >= 48.0, "unit {unit} layout {layout:?}");
    }

    #[test]
    fn bags_hide_locked_and_zero() {
        let mut sizes = [0u8; 18];
        sizes[0] = 81;
        sizes[1] = 81;
        sizes[4] = 81;
        sizes[8] = 81;
        let bags = open_bags(&sizes, false, false);
        let names: Vec<_> = bags.iter().map(|b| b.name).collect();
        assert_eq!(names, ["Inventory", "Mog Safe", "Wardrobe 1"]);
        assert!(open_bags(&sizes, true, false).iter().any(|b| b.name == "Locker"));
        sizes[0] = 1;
        assert!(!open_bags(&sizes, true, true).iter().any(|b| b.container == 0));
        sizes[5] = 10;
        assert!(!open_bags(&sizes, true, true).iter().any(|b| b.container == 5));
        sizes[5] = 0x1e;
        assert!(open_bags(&sizes, true, true).iter().any(|b| b.container == 5));
        sizes[9] = 81;
        assert!(!open_bags(&sizes, true, false).iter().any(|b| b.container == 9));
        assert!(open_bags(&sizes, true, true).iter().any(|b| b.container == 9));
        sizes[1] = 1;
        assert!(!open_bags(&sizes, true, true).iter().any(|b| b.container == 1));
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
