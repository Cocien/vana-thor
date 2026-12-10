//! The companion Map tab's own marks: the game's grid, then names, pins, tracking, party, habitats
//! and the guide line. Drawing stays in `thor_ui`. This module places things and keeps the files.
//!
//! The grid uses `Region::grid` (32-pixel cells, 16 in from the map origin). Nothing here estimates a cell.

use super::map::Region;
use super::minimap;

/// What the corner prints, matching `map::grid_text`: nothing without ground or in a room, "(?-?)" when
/// the sub-key under the player has no map record, otherwise that record's own `Region::grid`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Square {
    Hidden,
    Unknown,
    /// Column index (`'A'` + n) and row index (the printed number is `row + 1`).
    At { col: i32, row: i32, ox: i16, oy: i16 },
}

impl Square {
    /// The corner text. `At` is formatted by `Region::grid` on a pixel inside that cell, so it cannot
    /// drift from the game's string.
    pub fn text(&self) -> String {
        match *self {
            Square::Hidden => String::new(),
            Square::Unknown => "(?-?)".into(),
            Square::At { col, row, ox, oy } => {
                let mut r = blank_region();
                r.ox = ox;
                r.oy = oy;
                let px = ox as i32 + 16 + col * 32;
                let py = oy as i32 + 16 + row * 32;
                r.grid(px, py)
            }
        }
    }
}

fn blank_region() -> Region {
    Region { zone: 0, key: 0, num: 0, flags: 0, scale: 1, ki: -1, file: 0, ox: 0, oy: 0 }
}

/// `exact` is the record for the sub-key under the player, and only when that record needs a map
/// (`grid_text`'s filter). `show` is false without ground or in a room.
pub fn square(show: bool, exact: Option<Region>, x: f32, z: f32) -> Square {
    if !show {
        return Square::Hidden;
    }
    let Some(r) = exact else { return Square::Unknown };
    let (px, py) = r.px(x, z);
    Square::At {
        col: (px - r.ox as i32 - 16) / 32,
        row: (py - r.oy as i32 - 16) / 32,
        ox: r.ox,
        oy: r.oy,
    }
}

/// How the Map tab places the picture. The same numbers `map_page` used before the grid, kept here so
/// a label and a dot cannot disagree.
#[derive(Clone, Copy, Debug)]
pub struct Xform {
    pub z: f32,
    pub s: f32,
    pub origin: [f32; 2],
    ox: f32,
    oy: f32,
}

pub fn xform(region: &Region, area: [f32; 4], span: f32, pan: [f32; 2], pos: (f32, f32)) -> Xform {
    let z = area[2] / span.max(1.0);
    let s = minimap::px_per_unit(region);
    let (cx, cy) = (area[0] + area[2] / 2.0, area[1] + area[3] / 2.0);
    let (px, py) = (pos.0 * s, -pos.1 * s);
    Xform {
        z,
        s,
        origin: [cx + (region.ox as f32 - px) * z - pan[0], cy + (region.oy as f32 - py) * z - pan[1]],
        ox: region.ox as f32,
        oy: region.oy as f32,
    }
}

impl Xform {
    /// Map pixel `(mpx, mpy)` on the picture. The image's top-left is the region's origin.
    pub fn screen(&self, mpx: f32, mpy: f32) -> [f32; 2] {
        [self.origin[0] + (mpx - self.ox) * self.z, self.origin[1] + (mpy - self.oy) * self.z]
    }

    /// World `(x, z)` on the picture.
    pub fn world(&self, x: f32, z: f32) -> [f32; 2] {
        self.screen(x * self.s, -z * self.s)
    }

    /// The world point under a layout pixel. The inverse of [`Self::world`].
    pub fn ground(&self, at: [f32; 2]) -> (f32, f32) {
        let z = if self.z.abs() < 1e-4 { 1e-4 } else { self.z };
        let s = if self.s.abs() < 1e-4 { 1e-4 } else { self.s };
        let mpx = self.ox + (at[0] - self.origin[0]) / z;
        let mpy = self.oy + (at[1] - self.origin[1]) / z;
        (mpx / s, -mpy / s)
    }
}

/// One axis label. `text` is static (`"A"` .. `"Z"`, `"1"` .. `"32"`). `at` is the top-left of the glyphs,
/// already on the map's top or left edge. The caller does not allocate a string.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisLabel {
    pub text: &'static str,
    pub at: [f32; 2],
    /// Centre of the cell, in map pixels. Tests check this against `Region::grid`.
    pub cell: (i32, i32),
    pub column: bool,
}

const LETTERS: [&str; 26] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V",
    "W", "X", "Y", "Z",
];
const NUMBERS: [&str; 32] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20",
    "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31", "32",
];

/// Column letters along the top of `area`, row numbers down the left. A label is kept when its cell centre
/// is inside the area (8 px in, so a glyph is not cut in half). Pan and zoom move the centres with the picture.
pub fn place_axes(region: &Region, xf: &Xform, area: [f32; 4], out: &mut Vec<AxisLabel>) {
    out.clear();
    let (left, top, right, bottom) = (area[0] + 8.0, area[1] + 8.0, area[0] + area[2] - 8.0, area[1] + area[3] - 8.0);
    for n in 0..LETTERS.len() as i32 {
        let mpx = region.ox as i32 + 16 + n * 32 + 16;
        let at = xf.screen(mpx as f32, region.oy as f32);
        if at[0] < left || at[0] > right {
            continue;
        }
        out.push(AxisLabel { text: LETTERS[n as usize], at: [at[0], area[1] + 1.0], cell: (n, 0), column: true });
    }
    for n in 0..NUMBERS.len() as i32 {
        let mpy = region.oy as i32 + 16 + n * 32 + 16;
        let at = xf.screen(region.ox as f32, mpy as f32);
        if at[1] < top || at[1] > bottom {
            continue;
        }
        out.push(AxisLabel {
            text: NUMBERS[n as usize],
            at: [area[0] + 1.0, at[1]],
            cell: (0, n),
            column: false,
        });
    }
}

/// How many kind-names the map labels. The nearest kind wins a slot; the rest wait.
pub const KIND_CAP: usize = 8;

/// Colours that stay apart on the parchment map. Index is [`colour_index`], stable for a name.
pub const PALETTE: [[f32; 4]; 12] = [
    [0.12, 0.28, 0.72, 1.0],
    [0.05, 0.42, 0.22, 1.0],
    [0.62, 0.12, 0.12, 1.0],
    [0.38, 0.12, 0.58, 1.0],
    [0.05, 0.40, 0.48, 1.0],
    [0.58, 0.28, 0.05, 1.0],
    [0.15, 0.18, 0.48, 1.0],
    [0.55, 0.10, 0.32, 1.0],
    [0.22, 0.32, 0.08, 1.0],
    [0.42, 0.18, 0.08, 1.0],
    [0.10, 0.55, 0.62, 1.0],
    [0.48, 0.22, 0.42, 1.0],
];

/// FNV-1a over the name's bytes. The same name is the same colour in every session.
pub fn colour_index(name: &str) -> usize {
    let mut h = 0x811c9dc5u32;
    for b in name.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h as usize % PALETTE.len()
}

pub fn dot_rgba(name: &str) -> [f32; 4] {
    PALETTE[colour_index(name)]
}

/// Companion font ink (0x80 is full) for a kind's colour.
pub fn label_ink(name: &str) -> [u8; 4] {
    let c = dot_rgba(name);
    [(c[0] * 128.0).round() as u8, (c[1] * 128.0).round() as u8, (c[2] * 128.0).round() as u8, 0x80]
}

/// A dot the map can label or tap. `live` is cleared at the start of a paint and set when the dot is still there,
/// so a name string is kept while the monster stays and dropped when it leaves.
#[derive(Clone, Debug)]
pub struct DotSeen {
    pub id: u32,
    pub name: String,
    pub dist: f32,
    pub at: [f32; 2],
    /// World position, so a tap can track the dot without another lookup.
    pub x: f32,
    pub z: f32,
    /// Living monster, not an NM. Those share a colour and compete for the eight labels.
    pub monster: bool,
    pub nm: bool,
    pub live: bool,
}

/// One kind's label, on the nearest dot of that name.
#[derive(Clone, Debug)]
pub struct KindSlot {
    pub name: String,
    pub dist: f32,
    pub at: [f32; 2],
}

/// The indices in `dots` to label: one per monster name, nearest dot of that name, at most `cap`, closest kinds first.
/// `order` is scratch. NMs and empty names are skipped (`monster` is false for those).
pub fn nearest_monsters(dots: &[DotSeen], cap: usize, order: &mut Vec<usize>, out: &mut Vec<usize>) {
    order.clear();
    for (i, d) in dots.iter().enumerate() {
        if d.monster && !d.nm && !d.name.is_empty() {
            order.push(i);
        }
    }
    order.sort_by(|&a, &b| dots[a].dist.total_cmp(&dots[b].dist).then(a.cmp(&b)));
    out.clear();
    for i in order.iter().copied() {
        let name = dots[i].name.as_str();
        if out.iter().any(|&j| dots[j].name == name) {
            continue;
        }
        out.push(i);
        if out.len() == cap {
            break;
        }
    }
}

/// Copies the chosen dots into `slots`. The strings are replaced only when the set of names changes.
pub fn assign_kinds(dots: &[DotSeen], picked: &[usize], slots: &mut Vec<KindSlot>) {
    let same = slots.len() == picked.len()
        && picked.iter().zip(slots.iter()).all(|(i, s)| dots[*i].name == s.name);
    if same {
        for (slot, i) in slots.iter_mut().zip(picked) {
            slot.dist = dots[*i].dist;
            slot.at = dots[*i].at;
        }
        return;
    }
    slots.clear();
    for i in picked {
        let d = &dots[*i];
        slots.push(KindSlot { name: d.name.clone(), dist: d.dist, at: d.at });
    }
}

/// Where the current-square text sits: the top-right of the map, clear of the zoom factor at the top-left.
pub fn square_at(area: [f32; 4], text_w: f32) -> [f32; 2] {
    [(area[0] + area[2] - text_w - 6.0).max(area[0] + 2.0), area[1] + 2.0]
}

/// The map pixel at the centre of column `col` or row `row` (the same cell `Region::grid` names).
pub fn cell_centre(region: &Region, index: i32, column: bool) -> i32 {
    let origin = if column { region.ox } else { region.oy };
    origin as i32 + 16 + index * 32 + 16
}

/// Pins kept for one zone. A long-press drops one; the list renames, recolours and deletes.
pub const PIN_CAP: usize = 48;
/// Glyphs in a pin name. The game's own marker name is 15; this is a little longer and still one line.
pub const PIN_NAME: usize = 24;
/// Freehand strokes in one zone, and points across all of them.
pub const STROKE_CAP: usize = 32;
pub const POINT_CAP: usize = 512;

#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub x: f32,
    pub z: f32,
    pub colour: u8,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub colour: u8,
    pub pts: Vec<[f32; 2]>,
}

/// Beside `config.json`, not inside it. A missing directory is created on save.
pub fn marks_dir() -> std::path::PathBuf {
    crate::config::config_path()
        .parent()
        .map(|p| p.join("thor-map"))
        .unwrap_or_else(|| std::path::PathBuf::from("thor-map"))
}

fn zone_file(dir: &std::path::Path, zone: u16, kind: &str) -> std::path::PathBuf {
    dir.join(format!("z{zone:04}-{kind}.txt"))
}

pub fn pin_name(raw: &str) -> String {
    let mut s: String = raw.chars().filter(|c| !c.is_control()).take(PIN_NAME).collect();
    s = s.trim().to_string();
    if s.is_empty() { "Pin".into() } else { s }
}

/// A missing file, a non-UTF8 file, or a file of junk is an empty list. A bad line is skipped.
pub fn load_pins(dir: &std::path::Path, zone: u16) -> Vec<Pin> {
    let Ok(text) = std::fs::read(zone_file(dir, zone, "pins")).and_then(|b| {
        String::from_utf8(b).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        if out.len() >= PIN_CAP {
            break;
        }
        let mut parts = line.splitn(4, ' ');
        let (Some(xs), Some(zs), Some(cs), Some(name)) = (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let (Ok(x), Ok(z), Ok(colour)) = (xs.parse::<f32>(), zs.parse::<f32>(), cs.parse::<u16>()) else {
            continue;
        };
        if !x.is_finite() || !z.is_finite() {
            continue;
        }
        out.push(Pin { x, z, colour: (colour as usize % PALETTE.len()) as u8, name: pin_name(name) });
    }
    out
}

pub fn save_pins(dir: &std::path::Path, zone: u16, pins: &[Pin]) -> bool {
    let mut text = String::new();
    for p in pins.iter().take(PIN_CAP) {
        text.push_str(&format!(
            "{} {} {} {}\n",
            p.x,
            p.z,
            p.colour as usize % PALETTE.len(),
            pin_name(&p.name)
        ));
    }
    write_text(&zone_file(dir, zone, "pins"), &text)
}

/// `S <colour>` starts a stroke. Following `x z` lines are its points. Junk lines are skipped.
pub fn load_strokes(dir: &std::path::Path, zone: u16) -> Vec<Stroke> {
    let Ok(text) = std::fs::read(zone_file(dir, zone, "draw")).and_then(|b| {
        String::from_utf8(b).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut points = 0usize;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("S ") {
            if out.len() >= STROKE_CAP || points >= POINT_CAP {
                break;
            }
            let colour = rest.trim().parse::<u16>().unwrap_or(0);
            out.push(Stroke { colour: (colour as usize % PALETTE.len()) as u8, pts: Vec::new() });
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(xs), Some(zs)) = (parts.next(), parts.next()) else { continue };
        let (Ok(x), Ok(z)) = (xs.parse::<f32>(), zs.parse::<f32>()) else { continue };
        if !x.is_finite() || !z.is_finite() || points >= POINT_CAP {
            continue;
        }
        if let Some(s) = out.last_mut() {
            s.pts.push([x, z]);
            points += 1;
        }
    }
    out.retain(|s| s.pts.len() >= 2);
    out
}

pub fn save_strokes(dir: &std::path::Path, zone: u16, strokes: &[Stroke]) -> bool {
    let mut text = String::new();
    let mut points = 0usize;
    for s in strokes.iter().take(STROKE_CAP) {
        if points >= POINT_CAP {
            break;
        }
        text.push_str(&format!("S {}\n", s.colour as usize % PALETTE.len()));
        for p in &s.pts {
            if points >= POINT_CAP {
                break;
            }
            text.push_str(&format!("{} {}\n", p[0], p[1]));
            points += 1;
        }
    }
    write_text(&zone_file(dir, zone, "draw"), &text)
}

pub const HAB_KINDS: usize = 24;
pub const HAB_POINTS: usize = 40;
const HAB_MERGE: f32 = 8.0;

/// Where one monster kind has been seen. `hull` is the outline, rebuilt only when a point is added.
#[derive(Clone, Debug, PartialEq)]
pub struct Habitat {
    pub name: String,
    pub points: Vec<(f32, f32)>,
    pub hull: Vec<(f32, f32)>,
}

/// `K name` starts a kind. Following `x z` lines are places it stood. Junk is skipped.
pub fn load_habitat(dir: &std::path::Path, zone: u16) -> Vec<Habitat> {
    let Ok(text) = std::fs::read(zone_file(dir, zone, "habitat")).and_then(|b| {
        String::from_utf8(b).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut cur: Option<Habitat> = None;
    let finish = |out: &mut Vec<Habitat>, mut h: Habitat| {
        if h.name.is_empty() || out.len() >= HAB_KINDS {
            return;
        }
        rebuild_hull(&mut h);
        out.push(h);
    };
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("K ") {
            if let Some(h) = cur.take() {
                finish(&mut out, h);
            }
            if out.len() >= HAB_KINDS {
                break;
            }
            cur = Some(Habitat { name: name.trim().to_string(), points: Vec::new(), hull: Vec::new() });
            continue;
        }
        let Some(h) = cur.as_mut() else { continue };
        if h.points.len() >= HAB_POINTS {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(xs), Some(zs)) = (parts.next(), parts.next()) else { continue };
        let (Ok(x), Ok(z)) = (xs.parse::<f32>(), zs.parse::<f32>()) else { continue };
        if x.is_finite() && z.is_finite() {
            h.points.push((x, z));
        }
    }
    if let Some(h) = cur {
        finish(&mut out, h);
    }
    out
}

pub fn save_habitat(dir: &std::path::Path, zone: u16, kinds: &[Habitat]) -> bool {
    let mut text = String::new();
    for k in kinds.iter().take(HAB_KINDS) {
        if k.name.is_empty() {
            continue;
        }
        text.push_str("K ");
        text.push_str(k.name.trim());
        text.push('\n');
        for &(x, z) in k.points.iter().take(HAB_POINTS) {
            text.push_str(&format!("{x} {z}\n"));
        }
    }
    write_text(&zone_file(dir, zone, "habitat"), &text)
}

/// Drops one zone's file, or every habitat file when `zone` is none. A missing directory is fine.
pub fn forget_habitat(dir: &std::path::Path, zone: Option<u16>) {
    if let Some(z) = zone {
        let _ = std::fs::remove_file(zone_file(dir, z, "habitat"));
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for ent in rd.flatten() {
        let name = ent.file_name();
        let s = name.to_string_lossy();
        if s.starts_with('z') && s.ends_with("-habitat.txt") {
            let _ = std::fs::remove_file(ent.path());
        }
    }
}

/// Remembers a place a kind stood. A point within eight yalms of one already kept is not a new point.
pub fn note_habitat(kinds: &mut Vec<Habitat>, name: &str, x: f32, z: f32) -> bool {
    if name.is_empty() || !x.is_finite() || !z.is_finite() {
        return false;
    }
    let slot = if let Some(i) = kinds.iter().position(|k| k.name == name) {
        i
    } else {
        if kinds.len() >= HAB_KINDS {
            kinds.remove(0);
        }
        kinds.push(Habitat { name: name.to_string(), points: Vec::new(), hull: Vec::new() });
        kinds.len() - 1
    };
    let k = &mut kinds[slot];
    if k.points.iter().any(|p| (p.0 - x).hypot(p.1 - z) < HAB_MERGE) {
        return false;
    }
    if k.points.len() >= HAB_POINTS {
        k.points.remove(0);
    }
    k.points.push((x, z));
    rebuild_hull(k);
    true
}

fn rebuild_hull(h: &mut Habitat) {
    h.hull.clear();
    if h.points.len() < 3 {
        h.hull.extend(h.points.iter().copied());
        return;
    }
    let mut pts = h.points.clone();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    pts.dedup_by(|a, b| (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05);
    let cross = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut lower = Vec::new();
    for p in &pts {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], *p) <= 0.0 {
            lower.pop();
        }
        lower.push(*p);
    }
    let mut upper = Vec::new();
    for p in pts.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], *p) <= 0.0 {
            upper.pop();
        }
        upper.push(*p);
    }
    lower.pop();
    upper.pop();
    h.hull = lower;
    h.hull.extend(upper);
}

/// 1 clears the zone on screen, 2 clears every zone. The map reads it once.
static HABITAT_RESET: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn ask_habitat_reset(which: u8) {
    if which == 1 || which == 2 {
        HABITAT_RESET.store(which, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn take_habitat_reset() -> u8 {
    HABITAT_RESET.swap(0, std::sync::atomic::Ordering::Relaxed)
}

fn write_text(path: &std::path::Path, text: &str) -> bool {
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return false;
    }
    std::fs::write(path, text).is_ok()
}

/// The minimap already builds a dot list each frame. Pins are a few more entries on that list.
/// Drawings are polylines, which that list cannot hold, so they stay on the bottom screen.
struct MiniPins {
    zone: u16,
    dots: Vec<(f32, f32, u32, bool)>,
}

static MINI_PINS: std::sync::Mutex<MiniPins> = std::sync::Mutex::new(MiniPins { zone: u16::MAX, dots: Vec::new() });

pub fn pin_argb(colour: u8) -> u32 {
    let c = PALETTE[colour as usize % PALETTE.len()];
    let ch = |f: f32| (f.clamp(0.0, 1.0) * 255.0).round() as u32;
    0x8000_0000 | ch(c[0]) << 16 | ch(c[1]) << 8 | ch(c[2])
}

pub fn mini_pins(zone: u16) -> Vec<(f32, f32, u32, bool)> {
    MINI_PINS.lock().ok().filter(|g| g.zone == zone).map(|g| g.dots.clone()).unwrap_or_default()
}

/// North is -z, the same way the map picture is drawn. Eight names, 45 degrees each.
pub fn bearing(dx: f32, dz: f32) -> &'static str {
    if !dx.is_finite() || !dz.is_finite() || (dx == 0.0 && dz == 0.0) {
        return "";
    }
    let deg = dx.atan2(-dz).to_degrees();
    const NAMES: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let i = ((deg + 22.5).rem_euclid(360.0) / 45.0) as usize % 8;
    NAMES[i]
}

/// Flat distance in yalms, the same (x, z) distance Wide Scan prints.
pub fn yalms(from: (f32, f32), to: (f32, f32)) -> f32 {
    (to.0 - from.0).hypot(to.1 - from.1)
}

/// A tracked point on the picture. `at` when it is on the map, `edge` when the arrow sits on the border.
#[derive(Clone, Copy, Debug)]
pub struct TrackSpot {
    pub dist: f32,
    pub at: Option<[f32; 2]>,
    pub edge: Option<[f32; 2]>,
    pub dir: [f32; 2],
}

/// `from` is the player arrow, `to` is the target, both in layout pixels. `dist` is the yalms already measured.
pub fn track_spot(from: [f32; 2], to: [f32; 2], area: [f32; 4], dist: f32) -> TrackSpot {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let dir = {
        let len = dx.hypot(dy).max(0.001);
        [dx / len, dy / len]
    };
    let inside = to[0] >= area[0] + 4.0
        && to[1] >= area[1] + 4.0
        && to[0] <= area[0] + area[2] - 4.0
        && to[1] <= area[1] + area[3] - 4.0;
    if inside {
        return TrackSpot { dist, at: Some(to), edge: None, dir };
    }
    let inset = 12.0;
    let (left, top) = (area[0] + inset, area[1] + inset);
    let (right, bottom) = (area[0] + area[2] - inset, area[1] + area[3] - inset);
    let mut t_hit = f32::MAX;
    if dx.abs() > 1e-4 {
        for edge_x in [left, right] {
            let t = (edge_x - from[0]) / dx;
            if t > 0.0 {
                let y = from[1] + t * dy;
                if y >= top && y <= bottom {
                    t_hit = t_hit.min(t);
                }
            }
        }
    }
    if dy.abs() > 1e-4 {
        for edge_y in [top, bottom] {
            let t = (edge_y - from[1]) / dy;
            if t > 0.0 {
                let x = from[0] + t * dx;
                if x >= left && x <= right {
                    t_hit = t_hit.min(t);
                }
            }
        }
    }
    let edge = if t_hit.is_finite() {
        Some([from[0] + t_hit * dx, from[1] + t_hit * dy])
    } else {
        Some([to[0].clamp(left, right.max(left)), to[1].clamp(top, bottom.max(top))])
    };
    TrackSpot { dist, at: None, edge, dir }
}

struct PartyFix {
    id: u32,
    zone: u16,
    x: f32,
    z: f32,
}

/// World positions from s2c 0x0A0. The companion never asks for them.
static PARTY_FIX: std::sync::Mutex<Vec<PartyFix>> = std::sync::Mutex::new(Vec::new());

pub fn note_party(id: u32, zone: u16, x: f32, z: f32) {
    if !x.is_finite() || !z.is_finite() {
        return;
    }
    let Ok(mut g) = PARTY_FIX.lock() else { return };
    if let Some(p) = g.iter_mut().find(|p| p.id == id) {
        p.zone = zone;
        p.x = x;
        p.z = z;
        return;
    }
    if g.len() >= 18 {
        g.remove(0);
    }
    g.push(PartyFix { id, zone, x, z });
}

pub fn party_at(id: u32, zone: u16) -> Option<(f32, f32)> {
    PARTY_FIX.lock().ok().and_then(|g| g.iter().find(|p| p.id == id && p.zone == zone).map(|p| (p.x, p.z)))
}

/// Pins, and the tracked point drawn larger (`target`).
pub fn publish_marks(zone: u16, pins: &[Pin], track: Option<(f32, f32)>) {
    let mut dots: Vec<(f32, f32, u32, bool)> =
        pins.iter().take(PIN_CAP).map(|p| (p.x, p.z, pin_argb(p.colour), false)).collect();
    if let Some((x, z)) = track {
        dots.push((x, z, 0x80e0_4040, true));
    }
    if let Ok(mut g) = MINI_PINS.lock() {
        g.zone = zone;
        g.dots = dots;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jugner Forest, the values `map::jugner_region` checks: scale 1, origin (-264, -256).
    fn jugner() -> Region {
        Region { zone: 104, key: 0, num: 0, flags: 0, scale: 1, ki: 1, file: 5, ox: -264, oy: -256 }
    }

    #[test]
    fn squares_match_the_games_grid() {
        let r = jugner();
        assert_eq!(r.px(-200.0, -1050.0), (-39, 209));
        assert_eq!(r.grid(-39, 209), "(G-15)");
        let at = square(true, Some(r), -200.0, -1050.0);
        assert_eq!(at.text(), "(G-15)");
        let (px, py) = (-264 + 16 + 6 * 32, -256 + 16 + 8 * 32);
        assert_eq!(r.grid(px, py), "(G-9)");
        // A pixel inside that cell is the same square the corner prints.
        let g9 = Square::At { col: 6, row: 8, ox: r.ox, oy: r.oy };
        assert_eq!(g9.text(), "(G-9)");
        assert_eq!(square(false, Some(r), -200.0, -1050.0), Square::Hidden);
        assert_eq!(square(true, None, -200.0, -1050.0).text(), "(?-?)");
    }

    #[test]
    fn axis_labels_sit_on_the_cells_the_game_names() {
        let r = jugner();
        let area = [0.0, 0.0, 480.0, 360.0];
        // Whole map, no pan: every cell centre of the 512 image is on the picture.
        let xf = xform(&r, area, 512.0, [0.0, 0.0], (0.0, 0.0));
        let mut labels = Vec::new();
        place_axes(&r, &xf, area, &mut labels);
        let g = labels.iter().find(|l| l.column && l.text == "G").expect("column G");
        assert_eq!(g.cell.0, 6);
        assert_eq!(cell_centre(&r, 6, true), -264 + 16 + 6 * 32 + 16);
        // The letter's screen x is the cell centre. Standing in that cell is column G.
        let centre = cell_centre(&r, 6, true);
        let screen = xf.screen(centre as f32, r.oy as f32);
        assert!((g.at[0] - screen[0]).abs() < 0.01, "{} vs {}", g.at[0], screen[0]);
        assert!((g.at[1] - area[1] - 1.0).abs() < 0.01);
        let sample = r.grid(centre, -256 + 16 + 8 * 32);
        assert!(sample.starts_with("(G-"), "{sample}");

        let nine = labels.iter().find(|l| !l.column && l.text == "9").expect("row 9");
        assert_eq!(nine.cell.1, 8);
        let row_c = cell_centre(&r, 8, false);
        let screen = xf.screen(r.ox as f32, row_c as f32);
        assert!((nine.at[1] - screen[1]).abs() < 0.01);
        assert!((nine.at[0] - 1.0).abs() < 0.01);
        assert_eq!(r.grid(-264 + 16 + 6 * 32, row_c), "(G-9)");
    }

    #[test]
    fn labels_follow_pan_and_zoom() {
        let r = jugner();
        let area = [10.0, 20.0, 400.0, 300.0];
        let mut still = Vec::new();
        let mut moved = Vec::new();
        let a = xform(&r, area, 512.0, [0.0, 0.0], (-200.0, -1050.0));
        let b = xform(&r, area, 512.0, [30.0, -12.0], (-200.0, -1050.0));
        place_axes(&r, &a, area, &mut still);
        place_axes(&r, &b, area, &mut moved);
        let ga = still.iter().find(|l| l.text == "G" && l.column).unwrap();
        let gb = moved.iter().find(|l| l.text == "G" && l.column).unwrap();
        assert!((ga.at[0] - gb.at[0] - 30.0).abs() < 0.01, "pan slides the letter");
        // A closer zoom (half the span) doubles the gap between G and H.
        let close = xform(&r, area, 256.0, [0.0, 0.0], (-200.0, -1050.0));
        let mut near = Vec::new();
        place_axes(&r, &close, area, &mut near);
        let gap = |ls: &[AxisLabel]| {
            let g = ls.iter().find(|l| l.text == "G" && l.column).unwrap().at[0];
            let h = ls.iter().find(|l| l.text == "H" && l.column).unwrap().at[0];
            h - g
        };
        assert!((gap(&near) - 2.0 * gap(&still)).abs() < 0.05, "zoom spreads the cells");
    }

    #[test]
    fn a_name_keeps_its_colour_and_the_palette_is_distinct() {
        assert_eq!(colour_index("Goblin"), colour_index("Goblin"));
        assert_eq!(dot_rgba("Leech"), dot_rgba("Leech"));
        let mut seen = std::collections::BTreeSet::new();
        for name in [
            "Goblin", "Leech", "Crab", "Bee", "Bat", "Rabbit", "Sheep", "Worm", "Funguar", "Sapling", "Orc",
            "Yagudo", "Quadav", "Antica", "Gigas", "Mandragora",
        ] {
            seen.insert(colour_index(name));
            assert_eq!(colour_index(name), colour_index(&name.to_string()));
        }
        assert!(seen.len() >= 8, "the names spread across the palette, got {}", seen.len());
        for i in 0..PALETTE.len() {
            for j in i + 1..PALETTE.len() {
                let d = (0..3)
                    .map(|c| (PALETTE[i][c] - PALETTE[j][c]).abs())
                    .fold(0.0f32, f32::max);
                assert!(d >= 0.12, "palette {i} and {j} are too close ({d})");
            }
        }
    }

    fn seen(name: &str, dist: f32) -> DotSeen {
        DotSeen {
            id: 0,
            name: name.into(),
            dist,
            at: [dist, 0.0],
            x: 0.0,
            z: 0.0,
            monster: true,
            nm: false,
            live: true,
        }
    }

    #[test]
    fn labels_cap_at_eight_nearest_kinds_on_the_closest_dot() {
        let mut dots = Vec::new();
        // Two of kind A: the farther one must not take the label.
        dots.push(seen("A", 9.0));
        dots.push(seen("A", 1.0));
        for (n, name) in ["B", "C", "D", "E", "F", "G", "H", "I", "J"].iter().enumerate() {
            dots.push(seen(name, 2.0 + n as f32));
        }
        let mut order = Vec::new();
        let mut out = Vec::new();
        nearest_monsters(&dots, KIND_CAP, &mut order, &mut out);
        assert_eq!(out.len(), KIND_CAP);
        assert_eq!(dots[out[0]].name, "A");
        assert_eq!(dots[out[0]].dist, 1.0, "the label sits on the nearer A");
        let names: Vec<_> = out.iter().map(|&i| dots[i].name.as_str()).collect();
        assert!(!names.contains(&"J"), "the farthest kind is past the cap: {names:?}");
        assert!(names.contains(&"B") && names.contains(&"H"));
        // An NM is not one of the eight.
        dots.push(DotSeen { nm: true, name: "Leaping Lizzy".into(), dist: 0.1, ..seen("x", 0.1) });
        nearest_monsters(&dots, KIND_CAP, &mut order, &mut out);
        assert!(out.iter().all(|&i| dots[i].name != "Leaping Lizzy"));
        let mut slots = Vec::new();
        assign_kinds(&dots, &out, &mut slots);
        let again = slots.clone();
        assign_kinds(&dots, &out, &mut slots);
        assert_eq!(slots.len(), again.len());
        assert!(slots.iter().zip(&again).all(|(a, b)| a.name == b.name));
    }

    #[test]
    fn a_track_ring_reports_flat_distance_and_an_edge_arrow() {
        assert!((yalms((0.0, 0.0), (3.0, 4.0)) - 5.0).abs() < 0.001);
        let area = [0.0, 0.0, 200.0, 100.0];
        let on = track_spot([100.0, 50.0], [120.0, 60.0], area, 5.0);
        assert!(on.at == Some([120.0, 60.0]) && on.edge.is_none());
        assert!((on.dist - 5.0).abs() < 0.001);
        let off = track_spot([100.0, 50.0], [400.0, 50.0], area, 80.0);
        let edge = off.edge.expect("an arrow on the edge");
        assert!(off.at.is_none());
        assert!((edge[0] - 188.0).abs() < 0.5 && (edge[1] - 50.0).abs() < 0.5, "{edge:?}");
        assert!(off.dir[0] > 0.9, "the arrow points toward the target");
    }

    #[test]
    fn a_bearing_uses_north_as_minus_z() {
        assert_eq!(bearing(0.0, -10.0), "N");
        assert_eq!(bearing(10.0, 0.0), "E");
        assert_eq!(bearing(0.0, 10.0), "S");
        assert_eq!(bearing(-10.0, 0.0), "W");
        assert_eq!(bearing(10.0, -10.0), "NE");
    }

    #[test]
    fn a_party_position_is_remembered_for_that_zone() {
        note_party(0xabc, 104, 12.0, -4.0);
        assert_eq!(party_at(0xabc, 104), Some((12.0, -4.0)));
        assert_eq!(party_at(0xabc, 105), None);
        note_party(0xabc, 104, 3.0, 5.0);
        assert_eq!(party_at(0xabc, 104), Some((3.0, 5.0)));
    }

    #[test]
    fn habitats_round_trip_and_a_bad_file_is_empty() {
        let dir = std::env::temp_dir().join(format!(
            "thor-hab-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let mut kinds = Vec::new();
        assert!(note_habitat(&mut kinds, "Goblin", 0.0, 0.0));
        assert!(!note_habitat(&mut kinds, "Goblin", 3.0, 1.0), "inside eight yalms merges");
        assert!(note_habitat(&mut kinds, "Goblin", 40.0, 0.0));
        assert!(note_habitat(&mut kinds, "Goblin", 40.0, 40.0));
        assert!(note_habitat(&mut kinds, "Goblin", 0.0, 40.0));
        assert!(note_habitat(&mut kinds, "Goblin", 20.0, 20.0), "the middle is kept as a point");
        assert_eq!(kinds[0].hull.len(), 4, "the middle is inside the outline");
        assert!(save_habitat(&dir, 104, &kinds));
        let loaded = load_habitat(&dir, 104);
        assert_eq!(loaded[0].name, "Goblin");
        assert_eq!(loaded[0].points.len(), 5);
        assert_eq!(loaded[0].hull.len(), 4);
        std::fs::write(zone_file(&dir, 104, "habitat"), [0xff, 0xfe]).unwrap();
        assert!(load_habitat(&dir, 104).is_empty(), "a non-UTF8 file loads empty");
        std::fs::write(zone_file(&dir, 104, "habitat"), "not a habitat\n").unwrap();
        assert!(load_habitat(&dir, 104).is_empty());
        assert!(save_habitat(&dir, 104, &kinds));
        assert!(save_habitat(&dir, 105, &kinds));
        forget_habitat(&dir, Some(104));
        assert!(load_habitat(&dir, 104).is_empty());
        assert!(!load_habitat(&dir, 105).is_empty());
        forget_habitat(&dir, None);
        assert!(load_habitat(&dir, 105).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn scratch() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "thor-map-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_point_on_the_picture_comes_back_as_the_same_world_point() {
        let r = jugner();
        let xf = xform(&r, [0.0, 0.0, 400.0, 300.0], 512.0, [12.0, -8.0], (-200.0, -1050.0));
        let at = xf.world(40.0, -80.0);
        let (x, z) = xf.ground(at);
        assert!((x - 40.0).abs() < 0.02 && (z + 80.0).abs() < 0.02, "{x} {z}");
    }

    #[test]
    fn pins_and_strokes_round_trip_and_a_bad_file_is_empty() {
        let dir = scratch();
        let pins = vec![
            Pin { x: -12.5, z: 40.0, colour: 3, name: "Camp".into() },
            Pin { x: 1.0, z: -2.0, colour: 99, name: "  Gate\n".into() },
        ];
        assert!(save_pins(&dir, 104, &pins));
        let back = load_pins(&dir, 104);
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].name, "Camp");
        assert_eq!(back[1].name, "Gate");
        assert_eq!(back[1].colour, (99 % PALETTE.len()) as u8);
        assert!(load_pins(&dir, 999).is_empty(), "a missing file is an empty list");
        std::fs::write(dir.join("z0104-pins.txt"), [0xff, 0xfe]).unwrap();
        assert!(load_pins(&dir, 104).is_empty(), "a non-UTF8 file is empty");
        std::fs::write(dir.join("z0104-pins.txt"), b"not a pin\n1.5 2.5 1 Spring\n???\n").unwrap();
        let kept = load_pins(&dir, 104);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].name, "Spring");

        let strokes = vec![Stroke { colour: 2, pts: vec![[0.0, 0.0], [1.0, 2.0], [3.0, 4.0]] }];
        assert!(save_strokes(&dir, 104, &strokes));
        assert_eq!(load_strokes(&dir, 104), strokes);
        std::fs::write(dir.join("z0104-draw.txt"), b"S 1\n0 0\nbad\n1 1\nS no\n2 2\n3 3\n").unwrap();
        let drawn = load_strokes(&dir, 104);
        assert_eq!(drawn.len(), 2, "a junk point is skipped, both strokes remain: {drawn:?}");
        assert_eq!(drawn[0].pts.len(), 2);
        std::fs::write(dir.join("z0104-draw.txt"), b"\xff").unwrap();
        assert!(load_strokes(&dir, 104).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
