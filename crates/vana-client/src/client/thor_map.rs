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

/// Where the current-square text sits: the top-right of the map, clear of the zoom factor at the top-left.
pub fn square_at(area: [f32; 4], text_w: f32) -> [f32; 2] {
    [(area[0] + area[2] - text_w - 6.0).max(area[0] + 2.0), area[1] + 2.0]
}

/// The map pixel at the centre of column `col` or row `row` (the same cell `Region::grid` names).
pub fn cell_centre(region: &Region, index: i32, column: bool) -> i32 {
    let origin = if column { region.ox } else { region.oy };
    origin as i32 + 16 + index * 32 + 16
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
}
