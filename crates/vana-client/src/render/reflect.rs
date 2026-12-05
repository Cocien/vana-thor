//! Water reflections (ours, not retail; Settings > Graphics > Reflections, config `reflections`).
//!
//! Where: on the water as it is drawn. The collision's type-9 faces (the ones fishing and wading use) give the zone's
//! water levels (`water_levels`); a drawn surface on one of them is water, found two ways, with no list per zone:
//! - Scenery: a placed model whose upward faces lie on an exact level and make up nearly all of it (`is_water`),
//!   checked once at load; the plain tiles beside it, past the collision's water, are too (`spread`). Its faces are copied
//!   out in world space with its colour (texture average x vertex colour).
//!   A terrain tile holding both water and land (a coast or river tile: its water and its banks in one model) is
//!   taken face by face instead (`water_mask`): its flat faces lying a little under the water height of the
//!   collision's water face below them (`WetGrid`), as a river drawn on its bed does; the sand at a sea's waterline,
//!   which the collision marks wet too, lies within a few tenths of it and stays out.
//! - Effect meshes (most open water: Buburimu's `umi1`): a flat mesh of a zone effect, its vertices on a level. These
//!   move and are placed on the GPU, so the effects draw (render/effects.rs) draws their reflection right after each
//!   one, through the element's own matrix, texture and colour (`FxWater`, reflect.wgsl `vs_fx` / `fs_fx`).
//!
//! How: after the actors, one copy of the frame is taken. Each water pixel marches its reflected ray through the
//! scene's depth a fixed number of steps; a hit takes the copy's colour there, a miss (or a ray leaving the screen)
//! takes retail's sky gradient in that direction. The reflection is tinted toward the water's own hue and weighted
//! by Fresnel times the water's own alpha and the fog, so water of any colour keeps its colour. See-through water
//! fades out where it is shallow (the scene's depth lies little below the surface). Ripples bend the surface normal,
//! worked out in the shader.
//!
//! Cost: one scene-sized copy in a zone with water, a draw of the scenery water in view, and one extra draw (in a pass
//! of its own) per effect water mesh in view (render/effects.rs may_show; a river is a hundred sheets); nothing in a
//! zone without water. The scenery faces go in tiles at load (a sort, linear apart from it) and each frame tests only
//! the tiles' boxes.

use super::Gpu;
use crate::dat::collision::{Collision, water_of};
use glam::{Mat4, Vec3, Vec4};

/// Tiles of water faces tested against the view each frame, this many world units square.
const TILE: f32 = 32.0;
/// Water farther than this from the eye takes no reflection (the fog covers it).
const REACH: f32 = 300.0;
/// Water that ends with no shore at least this far from every shore (world units) is a sea, for Water's horizon and
/// waves: rivers and lakes end within 17 of one, the seas 23 or more out.
const OPEN_SEA: f32 = 20.0;
/// A face is flat when its normal is within about 18 degrees of straight up or down.
const FLAT: f32 = 0.95;

/// An upward triangle's world normal must point this far up (y grows downward).
const FACE_UP: f32 = 0.9;

/// Whether a placed triangle faces up: every corner's normal, through the placement's matrix, points up.
fn faces_up(m: &Mat4, normals: [[f32; 3]; 3]) -> bool {
    normals.iter().all(|n| m.transform_vector3(Vec3::from(*n)).normalize_or_zero().y < -FACE_UP)
}

/// A drawn water surface lies within this of its collision water height (Bibiki Bay's sea sits about half a unit
/// below the height its collision gives).
pub const LEVEL_TOL: f32 = 0.75;
/// A type-9 face without a water height may be the bed under the drawn surface: the surface may stand this far above
/// it (y grows downward).
pub const BED_ABOVE: f32 = 3.0;
/// Heights closer than this are one level.
const LEVEL_MERGE: f32 = 0.25;
/// At most this many levels reach the shader (the rest are dropped, those with the fewest faces first).
pub const MAX_LEVELS: usize = 16;
/// A scenery face is on a level when its centre lies within the level's faces' box grown by this much.
const LEVEL_MARGIN: f32 = 4.0;
/// A placed model is water when at least this share of its area is flat faces on a level...
const WATER_SHARE: f32 = 0.9;
/// ... and that is at least this much area (square units): a stray step or a lid is not.
const WATER_AREA: f32 = 4.0;

/// One water height of the zone, as its collision gives it: from the faces' object (`exact`, the height fishing and
/// wading use) or the height of flat type-9 faces without one (the surface, or a bed under it). `lo`/`hi`: the x/z
/// box of its faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub y: f32,
    pub exact: bool,
    pub lo: [f32; 2],
    pub hi: [f32; 2],
    pub faces: u32,
}

impl Level {
    /// Whether a surface at height `y` can be this water.
    pub fn holds(&self, y: f32) -> bool {
        if self.exact { (y - self.y).abs() <= LEVEL_TOL } else { y >= self.y - BED_ABOVE && y <= self.y + LEVEL_TOL }
    }

    /// Whether (x, z) lies in its box grown by `margin`.
    pub fn covers(&self, x: f32, z: f32, margin: f32) -> bool {
        x >= self.lo[0] - margin && x <= self.hi[0] + margin && z >= self.lo[1] - margin && z <= self.hi[1] + margin
    }
}

/// The zone's water levels (type-9 faces), most faces first, at most MAX_LEVELS. Built once at load, linear apart
/// from a sort.
pub fn water_levels(c: &Collision) -> Vec<Level> {
    let mut raw: Vec<(f32, bool, [Vec3; 3])> = Vec::new();
    for (i, t) in c.tris.iter().enumerate() {
        if c.kinds.get(i) != Some(&9) {
            continue;
        }
        let Some(o) = c.object.get(i).and_then(|&o| c.objects.get(o as usize)) else { continue };
        let h = water_of(o.flags);
        if h != 0.0 {
            // A bed wholly above its own surface (a bank) is no water.
            if t.iter().all(|v| v.y < h - 0.05) {
                continue;
            }
            raw.push((h, true, *t));
        } else {
            let n = (t[1] - t[0]).cross(t[2] - t[0]);
            if n.length_squared() < 1e-8 || n.normalize().y.abs() < FLAT {
                continue;
            }
            raw.push(((t[0].y + t[1].y + t[2].y) / 3.0, false, *t));
        }
    }
    raw.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.total_cmp(&b.0)));
    let mut out: Vec<Level> = Vec::new();
    for (y, exact, t) in raw {
        let (lo, hi) = t.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), v| {
            ([lo[0].min(v.x), lo[1].min(v.z)], [hi[0].max(v.x), hi[1].max(v.z)])
        });
        match out.last_mut() {
            Some(l) if l.exact == exact && (y - l.y).abs() <= LEVEL_MERGE => {
                l.y = (l.y * l.faces as f32 + y) / (l.faces + 1) as f32;
                l.lo = [l.lo[0].min(lo[0]), l.lo[1].min(lo[1])];
                l.hi = [l.hi[0].max(hi[0]), l.hi[1].max(hi[1])];
                l.faces += 1;
            }
            _ => out.push(Level { y, exact, lo, hi, faces: 1 }),
        }
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.faces));
    out.truncate(MAX_LEVELS);
    out
}

/// The level a surface at `p` can be, within its box grown by `margin`.
pub fn level_at(levels: &[Level], p: Vec3, margin: f32) -> Option<&Level> {
    levels.iter().find(|l| l.holds(p.y) && l.covers(p.x, p.z, margin))
}

/// Whether a placed model (its triangles in world space) is water: nearly all of its area is flat faces on an exact
/// level. A shore's sand or a quay reaching the waterline is mostly elsewhere, so it is not. Levels without a water
/// height are left out: their faces are as often the bed as the surface (Bibiki Bay's sand, Windurst's house floors
/// and Port Windurst's sea floor all lie flat on one), and those zones' water is effect meshes.
pub fn is_water(tris: &[[Vec3; 3]], levels: &[Level]) -> bool {
    lies_on_level(tris, levels, LEVEL_MARGIN)
}

/// `is_water` anywhere in the zone: flat at an exact level's height, wherever its box lies. The collision's water
/// faces often end where nobody can walk or fish, the drawn water beyond them (Mhaura's bay: its level ends at z -40,
/// its water tiles run on to z -160 and out through the sea arches). Such a model is water only where it continues
/// water (`spread`).
pub fn is_sheet(tris: &[[Vec3; 3]], levels: &[Level]) -> bool {
    lies_on_level(tris, levels, f32::INFINITY)
}

fn lies_on_level(tris: &[[Vec3; 3]], levels: &[Level], margin: f32) -> bool {
    let exact: Vec<Level> = levels.iter().filter(|l| l.exact).copied().collect();
    if exact.is_empty() {
        return false;
    }
    let levels = &exact[..];
    let (mut all, mut on) = (0.0f32, 0.0f32);
    for t in tris {
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        let a = n.length() * 0.5;
        all += a;
        if a > 0.0 && (n.y / (2.0 * a)).abs() >= FLAT && level_at(levels, (t[0] + t[1] + t[2]) / 3.0, margin).is_some()
        {
            on += a;
        }
    }
    on >= WATER_AREA && on >= WATER_SHARE * all
}

/// A placed model that is a plain tile of water: its world box. A sea's or a harbour's base is drawn as untextured
/// flat tiles under its effect sheets (Mhaura, Selbina, Bastok Markets). A textured model flat at a water height past
/// the level's box is a floor as often as water (Fei'Yin's, the Shrine of Ru'Avitau's), so none is a tile.
#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    lo: Vec3,
    hi: Vec3,
}

/// Two sheets side by side join when their boxes are this close in x/z...
const JOIN: f32 = 0.5;
/// ... and their heights; a tile is no thicker than this either.
const JOIN_Y: f32 = 0.05;

impl Sheet {
    /// The tile a placed model is, if it is one: untextured and flat.
    pub fn of(tris: &[[Vec3; 3]], texture: &str) -> Option<Self> {
        if !texture.trim_matches(['\0', ' ']).is_empty() {
            return None;
        }
        let (lo, hi) = (tris.iter().flatten())
            .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), &v| (a.min(v), b.max(v)));
        (hi.y - lo.y <= JOIN_Y).then_some(Self { lo, hi })
    }

    /// By their boxes, not their shapes: right for the square tiles a sea is laid in.
    fn joins(&self, o: &Self) -> bool {
        (self.lo.y - o.lo.y).abs() <= JOIN_Y
            && self.lo.x <= o.hi.x + JOIN
            && o.lo.x <= self.hi.x + JOIN
            && self.lo.z <= o.hi.z + JOIN
            && o.lo.z <= self.hi.z + JOIN
    }
}

/// Which of `sheets` (`is_sheet`, not `is_water`) continue the zone's `water` (`is_water`): side by side with it, or
/// with one that does, at the same height. Each water sheet and each one found against every sheet: Selbina's
/// thousand or so tiles make about two million box tests, once at load.
pub fn spread(water: &[Sheet], sheets: &[Sheet]) -> Vec<bool> {
    let mut found = vec![false; sheets.len()];
    let mut next: Vec<&Sheet> = water.iter().collect();
    while let Some(w) = next.pop() {
        for (s, found) in sheets.iter().zip(&mut found) {
            if !*found && s.joins(w) {
                *found = true;
                next.push(s);
            }
        }
    }
    found
}

/// A face of a mixed tile is water when it lies between these depths under the water height of the collision's water
/// face below it (world units, y grows downward). Jugner's river is drawn mostly 0.5 to 1 under it; the beaches of
/// Buburimu and Valkurm mostly meet the sea's height within half a unit, where the sea's own sheet fades out over them.
const WET_MIN: f32 = 0.5;
const WET_MAX: f32 = 1.25;
/// The wet grid's cell side, world units.
const WET_CELL: f32 = 4.0;
/// `WetGrid::touches` looks at no more cells than this.
const WET_BOX: i64 = 4096;

/// The collision's water faces (type 9 with a water height, banks left out as in `water_levels`) by 4-unit cell in
/// x/z, for the water height over a point. Built once at load, linear.
#[derive(Default)]
pub struct WetGrid {
    /// Each face's x/z corners and its water height.
    tris: Vec<([[f32; 2]; 3], f32)>,
    /// The distinct water heights, lowest first (no cap, unlike the shader's levels).
    heights: Vec<f32>,
    cells: std::collections::HashMap<(i32, i32), Vec<u32>>,
}

impl WetGrid {
    pub fn build(c: &Collision) -> Self {
        let mut grid = Self::default();
        let cell = |v: f32| (v / WET_CELL).floor() as i32;
        for (i, t) in c.tris.iter().enumerate() {
            if c.kinds.get(i) != Some(&9) {
                continue;
            }
            let Some(o) = c.object.get(i).and_then(|&o| c.objects.get(o as usize)) else { continue };
            let h = water_of(o.flags);
            if h == 0.0 || t.iter().all(|v| v.y < h - 0.05) {
                continue;
            }
            let id = grid.tris.len() as u32;
            grid.tris.push((t.map(|v| [v.x, v.z]), h));
            grid.heights.push(h);
            for cx in cell(t[0].x.min(t[1].x).min(t[2].x))..=cell(t[0].x.max(t[1].x).max(t[2].x)) {
                for cz in cell(t[0].z.min(t[1].z).min(t[2].z))..=cell(t[0].z.max(t[1].z).max(t[2].z)) {
                    grid.cells.entry((cx, cz)).or_default().push(id);
                }
            }
        }
        grid.heights.sort_unstable_by(f32::total_cmp);
        grid.heights.dedup();
        grid
    }

    /// Whether any cell under the x/z box `lo..=hi` holds water faces (a box over more than WET_BOX cells is taken
    /// as touching, to bound the work for a zone-wide model).
    pub fn touches(&self, lo: Vec3, hi: Vec3) -> bool {
        let cell = |v: f32| (v / WET_CELL).floor() as i32;
        let (x0, x1, z0, z1) = (cell(lo.x), cell(hi.x), cell(lo.z), cell(hi.z));
        if (x1 - x0 + 1) as i64 * (z1 - z0 + 1) as i64 > WET_BOX {
            return true;
        }
        (x0..=x1).any(|cx| (z0..=z1).any(|cz| self.cells.contains_key(&(cx, cz))))
    }

    /// Whether the zone has water faces at all.
    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// How far `p` lies under the water over it: of the water faces holding its x/z, the nearest water height not
    /// below it (y grows downward), as a depth; none when no water lies over it.
    pub fn depth(&self, p: Vec3) -> Option<f32> {
        let key = ((p.x / WET_CELL).floor() as i32, (p.z / WET_CELL).floor() as i32);
        self.cells
            .get(&key)?
            .iter()
            .map(|&i| &self.tris[i as usize])
            .filter(|(t, h)| *h <= p.y && inside(t, p.x, p.z))
            .map(|(_, h)| p.y - h)
            .min_by(f32::total_cmp)
    }
}

/// Whether a placement whose world box is `lo..=hi` (y grows downward) may hold water: it reaches an exact level as a
/// whole water model sits on it (`Level::holds`), or it reaches the depths under some water height where a mixed
/// tile's water faces lie (WET_MIN to WET_MAX, from `wet`'s own heights, which the level list's cap does not drop)
/// and its x/z box touches a cell with water faces. Checked before a placement's triangles are walked.
pub fn may_hold_water(levels: &[Level], wet: &WetGrid, lo: Vec3, hi: Vec3) -> bool {
    let (ylo, yhi) = (lo.y, hi.y);
    levels.iter().any(|l| l.exact && (l.holds(ylo) || l.holds(yhi) || (ylo < l.y && yhi > l.y)))
        || (wet.heights.iter().any(|h| ylo <= h + WET_MAX && yhi >= h + WET_MIN) && wet.touches(lo, hi))
}

/// Which of a placed model's triangles are water (`water_mask`).
#[derive(Debug, PartialEq)]
pub enum WaterMask {
    /// The model is water (`is_water`): its faces that face up (`faces_up`).
    Whole,
    /// A tile holding both water and land: the faces marked, flat by their corners, that point up at all (their
    /// normals are bent toward the banks they share corners with).
    Faces(Vec<bool>),
}

impl WaterMask {
    /// Whether face `i`, with these corner normals through `m`, is drawn as water.
    pub fn keeps(&self, i: usize, m: &Mat4, normals: [[f32; 3]; 3]) -> bool {
        match self {
            Self::Whole => faces_up(m, normals),
            Self::Faces(f) => f[i] && normals.iter().map(|n| m.transform_vector3(Vec3::from(*n))).sum::<Vec3>().y < 0.0,
        }
    }
}

/// Which of a placed model's triangles (world space) are water: all of them when the model is water (`is_water`);
/// else, for a tile holding both water and land, each flat face whose centre lies WET_MIN to WET_MAX under the water
/// over it (`WetGrid::depth`). None when no face is.
pub fn water_mask(tris: &[[Vec3; 3]], levels: &[Level], wet: &WetGrid) -> Option<WaterMask> {
    if is_water(tris, levels) {
        return Some(WaterMask::Whole);
    }
    let mut any = false;
    let mask = tris
        .iter()
        .map(|t| {
            let n = (t[1] - t[0]).cross(t[2] - t[0]);
            let len = n.length();
            let c = (t[0] + t[1] + t[2]) / 3.0;
            let on = len > 0.0
                && (n.y / len).abs() >= FLAT
                && wet.depth(c).is_some_and(|d| (WET_MIN..=WET_MAX).contains(&d));
            any |= on;
            on
        })
        .collect();
    any.then_some(WaterMask::Faces(mask))
}

/// Characters are mirrored in a reflecting surface this far below their feet at most (y grows downward), or this far
/// above them (feet in shallow water).
const MIRROR_BELOW: f32 = 3.0;
const MIRROR_ABOVE: f32 = 0.5;
/// Characters farther than this from the eye are not mirrored.
pub const MIRROR_REACH: f32 = 40.0;
/// At most this many reflecting planes take mirrored characters a frame.
pub const MIRROR_PLANES: usize = 4;
/// The plane grid's cell side, world units.
const PLANE_CELL: f32 = 4.0;

/// The reflecting faces by 4-unit cell, for finding the surface under a character's feet; over effect water (no
/// faces on the CPU), the exact water level whose box holds the feet.
#[derive(Default)]
pub struct PlaneGrid {
    /// Each face's x/z corners and its plane as y = a x + b z + c.
    faces: Vec<([[f32; 2]; 3], [f32; 3])>,
    /// Per cell, the faces whose box covers it.
    cells: std::collections::HashMap<(i32, i32), Vec<u32>>,
    /// The exact water levels.
    levels: Vec<Level>,
}

impl PlaneGrid {
    /// Each face over the cells its box covers (faces standing on edge are left out).
    pub fn build(water: &WaterSurface, levels: &[Level]) -> Self {
        let mut grid = Self { levels: levels.iter().filter(|l| l.exact).copied().collect(), ..Default::default() };
        for f in water.verts.as_chunks::<3>().0 {
            let [p0, p1, p2] = f.map(|v| Vec3::from(v.pos));
            let n = (p1 - p0).cross(p2 - p0);
            if n.y.abs() < 1e-6 {
                continue;
            }
            // n . (p - p0) = 0 solved for y.
            let plane = [-n.x / n.y, -n.z / n.y, p0.y + (n.x * p0.x + n.z * p0.z) / n.y];
            let id = grid.faces.len() as u32;
            grid.faces.push(([[p0.x, p0.z], [p1.x, p1.z], [p2.x, p2.z]], plane));
            let c = |v: f32| (v / PLANE_CELL).floor() as i32;
            for cx in c(p0.x.min(p1.x).min(p2.x))..=c(p0.x.max(p1.x).max(p2.x)) {
                for cz in c(p0.z.min(p1.z).min(p2.z))..=c(p0.z.max(p1.z).max(p2.z)) {
                    grid.cells.entry((cx, cz)).or_default().push(id);
                }
            }
        }
        grid
    }

    /// The reflecting surface's height under `feet`: of the faces whose triangle holds the feet's x/z, the height
    /// nearest the feet from MIRROR_ABOVE above them to MIRROR_BELOW below. With no face, an exact water level in
    /// that range whose box holds the feet (the sea an effect mesh draws).
    pub fn under(&self, feet: Vec3) -> Option<f32> {
        let key = ((feet.x / PLANE_CELL).floor() as i32, (feet.z / PLANE_CELL).floor() as i32);
        let (x, z) = (feet.x, feet.z);
        let in_range = |h: &f32| *h >= feet.y - MIRROR_ABOVE && *h <= feet.y + MIRROR_BELOW;
        let nearest = |a: &f32, b: &f32| (a - feet.y).abs().total_cmp(&(b - feet.y).abs());
        let face = self.cells.get(&key).and_then(|cell| {
            cell.iter()
                .map(|&i| &self.faces[i as usize])
                .filter(|(t, _)| inside(t, x, z))
                .map(|(_, p)| p[0] * x + p[1] * z + p[2])
                .filter(in_range)
                .min_by(nearest)
        });
        face.or_else(|| {
            self.levels.iter().filter(|l| l.covers(x, z, 0.0)).map(|l| l.y).filter(in_range).min_by(nearest)
        })
    }
}

/// Whether (x, z) lies in the triangle (edges included), either winding.
fn inside(t: &[[f32; 2]; 3], x: f32, z: f32) -> bool {
    let side = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0]);
    let (d0, d1, d2) = (side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0]));
    (d0 >= 0.0 && d1 >= 0.0 && d2 >= 0.0) || (d0 <= 0.0 && d1 <= 0.0 && d2 <= 0.0)
}

/// The matrix mirroring world space in the plane y = h.
pub fn mirror(h: f32) -> Mat4 {
    Mat4::from_cols(Vec4::X, Vec4::NEG_Y, Vec4::Z, Vec4::new(0.0, 2.0 * h, 0.0, 1.0))
}

/// Water's High mirrors the scenery in one water level: an exact level at least SCENE_ABOVE under the eye whose box
/// lies within REACH of it across. Of those the nearest (across, plus how far below the eye). The level mirrored last
/// frame (`last`) stays while it is within SCENE_HOLD of those limits, unless another is nearer by SCENE_KEEP: a camera
/// bobbing at a limit or walking along a boundary doesn't switch it back and forth.
pub fn scene_plane(levels: &[Level], eye: Vec3, last: Option<f32>) -> Option<f32> {
    let score = |l: &Level, hold: f32| {
        let dx = (l.lo[0] - eye.x).max(eye.x - l.hi[0]).max(0.0);
        let dz = (l.lo[1] - eye.z).max(eye.z - l.hi[1]).max(0.0);
        let across = (dx * dx + dz * dz).sqrt();
        (across <= REACH + hold * SCENE_HOLD[0] && l.y - eye.y > SCENE_ABOVE - hold * SCENE_HOLD[1])
            .then_some(across + (l.y - eye.y))
    };
    let exact = || levels.iter().filter(|l| l.exact);
    let best = exact().filter_map(|l| Some((l.y, score(l, 0.0)?))).min_by(|a, b| a.1.total_cmp(&b.1));
    let kept = last.and_then(|h| exact().find(|l| (l.y - h).abs() < 1e-3).and_then(|l| Some((l.y, score(l, 1.0)?))));
    match (kept, best) {
        (Some(k), Some(b)) if k.1 > b.1 + SCENE_KEEP => Some(b.0),
        (Some(k), _) => Some(k.0),
        (None, b) => b.map(|b| b.0),
    }
}

/// The mirrored level after `dt` seconds: `want` this frame (scene_plane), `now` the level drawn and its fade (0..1).
/// A level fades in over SCENE_FADE; another one wanted, or none, fades the one drawn out first. So the reflection
/// never jumps: each change is one slow fade, and a full change back and forth takes at least twice SCENE_FADE.
pub fn scene_fade(now: (Option<f32>, f32), want: Option<f32>, dt: f32) -> (Option<f32>, f32) {
    let step = dt.max(0.0) / SCENE_FADE;
    match now {
        (Some(h), f) if want == Some(h) => (Some(h), (f + step).min(1.0)),
        (Some(h), f) if f - step > 0.0 => (Some(h), f - step),
        _ => (want, 0.0),
    }
}

/// How long the mirrored scene takes to fade in or out (seconds).
pub const SCENE_FADE: f32 = 0.5;
/// The level mirrored last frame stays until another is this much nearer (world units).
const SCENE_KEEP: f32 = 16.0;
/// The eye stands at least this far above a level to start mirroring it.
const SCENE_ABOVE: f32 = 0.25;
/// The level mirrored last frame stays this much farther across, and this much nearer the eye's height.
const SCENE_HOLD: [f32; 2] = [16.0, 0.15];
/// The scene's mirror keeps only what lies at least this far above its plane: the water's own faces, drawn on it,
/// stay out of their own reflection.
pub const SCENE_CLIP: f32 = 0.05;

/// The scene mirrored in the plane y = h, as the camera (`view`, `proj`) sees it on the water: its view-projection,
/// with the near plane moved onto the water (`oblique`) so nothing under it is drawn, and the mirrored eye (fog,
/// detail and the sky are taken from there; the reflected ray's length is the same).
pub fn scene_mirror(view: Mat4, proj: Mat4, eye: Vec3, h: f32) -> (Mat4, Vec3) {
    let vm = view * mirror(h);
    // Above the water (y grows downward): -y + h - SCENE_CLIP > 0, into the mirrored view's space.
    let plane = vm.inverse().transpose() * Vec4::new(0.0, -1.0, 0.0, h - SCENE_CLIP);
    (oblique(proj, plane) * vm, mirror(h).transform_point3(eye))
}

/// `proj` (clip z from 0 to w) with its near plane replaced by `plane` (view space, positive on the side kept; the
/// eye on the other), the far plane tilted to keep the frustum's far corners (Lengyel 2005).
pub fn oblique(proj: Mat4, plane: Vec4) -> Mat4 {
    let inv = proj.inverse();
    let clip = inv.transpose() * plane;
    // The frustum's far corner on the plane's side, in view space.
    let q = inv * Vec4::new(clip.x.signum(), clip.y.signum(), 1.0, 1.0);
    let c = plane / plane.dot(q);
    let mut m = proj;
    (m.x_axis.z, m.y_axis.z, m.z_axis.z, m.w_axis.z) = (c.x, c.y, c.z, c.w);
    m
}

/// A face's kind (vertex `kind`): see-through water fades out where shallow; opaque water (it writes the depth the
/// fade would read) does not.
pub const SEE_THROUGH: f32 = 0.0;
pub const OPAQUE: f32 = -1.0;

/// A reflecting face's corner as the shader takes it: world position, kind, and the surface's own colour (RGBA8,
/// gamma).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SurfVert {
    pub pos: [f32; 3],
    pub kind: f32,
    pub color: [u8; 4],
}

/// A reflecting face: world corners, kind (SEE_THROUGH or OPAQUE) and colour.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub corners: [Vec3; 3],
    pub kind: f32,
    pub color: [u8; 4],
}

/// Reflecting faces as one triangle list, grouped by tile.
#[derive(Default)]
pub struct WaterSurface {
    pub verts: Vec<SurfVert>,
    /// Per tile: its box and its range of `verts`.
    pub tiles: Vec<Tile>,
}

pub struct Tile {
    pub lo: Vec3,
    pub hi: Vec3,
    pub first: u32,
    pub count: u32,
}

impl WaterSurface {
    /// Faces grouped in tiles.
    pub fn from_faces(faces: Vec<Face>) -> Self {
        let mut faces: Vec<((i32, i32), Face)> = faces
            .into_iter()
            .map(|f| {
                let centre = (f.corners[0] + f.corners[1] + f.corners[2]) / 3.0;
                (((centre.x / TILE).floor() as i32, (centre.z / TILE).floor() as i32), f)
            })
            .collect();
        faces.sort_unstable_by_key(|f| f.0);
        let mut out = Self { verts: Vec::with_capacity(faces.len() * 3), tiles: Vec::new() };
        let mut k = 0;
        while k < faces.len() {
            let key = faces[k].0;
            let first = out.verts.len() as u32;
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            while k < faces.len() && faces[k].0 == key {
                let f = faces[k].1;
                for v in f.corners {
                    lo = lo.min(v);
                    hi = hi.max(v);
                    out.verts.push(SurfVert { pos: v.to_array(), kind: f.kind, color: f.color });
                }
                k += 1;
            }
            out.tiles.push(Tile { lo, hi, first, count: out.verts.len() as u32 - first });
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.verts.is_empty()
    }

    /// The vertex ranges of the tiles in front of the camera (their boxes against the view's clip planes) and within
    /// REACH of `eye`, neighbouring ranges merged.
    pub fn visible(&self, view_proj: &Mat4, eye: Vec3) -> Vec<std::ops::Range<u32>> {
        let rows = [view_proj.row(0), view_proj.row(1), view_proj.row(2), view_proj.row(3)];
        // Left, right, bottom, top, near (0..1 depth), far.
        let planes =
            [rows[3] + rows[0], rows[3] - rows[0], rows[3] + rows[1], rows[3] - rows[1], rows[2], rows[3] - rows[2]];
        let mut out: Vec<std::ops::Range<u32>> = Vec::new();
        for t in &self.tiles {
            let near = eye.clamp(t.lo, t.hi);
            if near.distance_squared(eye) > REACH * REACH {
                continue;
            }
            let outside = planes.iter().any(|p: &Vec4| {
                // The box corner farthest along the plane's normal.
                let c = Vec3::new(
                    if p.x >= 0.0 { t.hi.x } else { t.lo.x },
                    if p.y >= 0.0 { t.hi.y } else { t.lo.y },
                    if p.z >= 0.0 { t.hi.z } else { t.lo.z },
                );
                p.truncate().dot(c) + p.w < 0.0
            });
            if outside {
                continue;
            }
            match out.last_mut() {
                Some(r) if r.end == t.first => r.end = t.first + t.count,
                _ => out.push(t.first..t.first + t.count),
            }
        }
        out
    }
}

/// A texture's mean colour (RGBA8, gamma), for a scenery water model's colour.
pub fn mean_rgba(rgba: &[u8]) -> [u8; 4] {
    let n = (rgba.len() / 4).max(1) as u64;
    let mut sum = [0u64; 4];
    for p in rgba.as_chunks::<4>().0 {
        for k in 0..4 {
            sum[k] += p[k] as u64;
        }
    }
    sum.map(|s| (s / n) as u8)
}

/// The colour of a scenery water face: its texture's mean times its corner colours' mean (vertex colours as D3D's
/// MODULATE2X: 0x80 is 1).
pub fn water_color(tex: [u8; 4], corners: [[u8; 4]; 3]) -> [u8; 4] {
    std::array::from_fn(|k| {
        let v = corners.iter().map(|c| c[k] as f32).sum::<f32>() / 3.0;
        let scale = if k == 3 { v / 255.0 } else { v / 128.0 };
        (tex[k] as f32 * scale).clamp(0.0, 255.0) as u8
    })
}

/// The water, with the sky clouds' shapes and colour (clouds_lib.wgsl) for the sky it reflects.
const WGSL: &str = concat!(include_str!("clouds_lib.wgsl"), include_str!("reflect.wgsl"));

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Params {
    pub view_proj: [[f32; 4]; 4],
    /// The projection alone and the inverse view: effect meshes come in view space (render/effects.rs `outs`).
    pub proj: [[f32; 4]; 4],
    pub view_inv: [[f32; 4]; 4],
    pub eye: [f32; 4],
    /// The camera's view direction (unit), for the scene's depth as a distance along each pixel's ray.
    pub forward: [f32; 4],
    /// x: 1 with a sky gradient; y: 1 when the target holds gamma bytes (no sRGB encode); z: seconds; w: 1 when the
    /// frame copy can be read (else every ray takes the sky).
    pub info: [f32; 4],
    pub clear: [f32; 4],
    pub fog_color: [f32; 4],
    /// x, y: fog start and end; z, w: the projection's near and far planes.
    pub fog: [f32; 4],
    pub sky_colors: [[f32; 4]; 8],
    pub sky_stops: [[f32; 4]; 2],
    /// The heights of the mirrored characters' layers, one per layer (`NO_PLANE` for an empty one).
    pub mirror_heights: [f32; 4],
    /// The water levels: height, 1 when exact (`Level`); x of `counts` is how many.
    pub levels: [[f32; 4]; MAX_LEVELS],
    pub counts: [f32; 4],
    /// Enhanced Graphics' Water: x 1 for the surface's own look (`Reflections::surface`), y 1 for the reflections
    /// (`Reflections::reflect`), z how much rain is falling (render/rain.rs Wetness `fall`), w the rain's clock.
    pub water: [f32; 4],
    /// The way to the sun or moon (unit, y down), w how strongly it glints (0: none).
    pub sun: [f32; 4],
    /// The sun's or moon's colour, and the ambient light's (rgb).
    pub sun_color: [f32; 4],
    pub ambient: [f32; 4],
    /// The camera's motion lately (`Reflections::motion`; set by `draw`): x units a second, y radians a second.
    pub motion: [f32; 4],
    /// Where the water meets the land (render/shore.rs ShoreField::transform): world x/z to the field texture.
    pub shore: [f32; 4],
    /// The sea out to the horizon: x its height, y 1 when the zone has one (`Reflections::sea`).
    pub horizon: [f32; 4],
    /// Water's High: x 1 when the first mirrored layer holds the whole scene mirrored in its plane
    /// (`ZoneRenderer::mirror_actors` with `scene_plane`), not the characters alone.
    pub scene: [f32; 4],
}

impl Params {
    /// The levels as the shader takes them.
    pub fn set_levels(&mut self, levels: &[Level]) {
        self.levels = [[0.0; 4]; MAX_LEVELS];
        for (k, l) in levels.iter().take(MAX_LEVELS).enumerate() {
            self.levels[k] = [l.y, l.exact as u32 as f32, 0.0, 0.0];
        }
        self.counts[0] = levels.len().min(MAX_LEVELS) as f32;
        self.counts[1] = std::env::var_os("FFXI_REFLECT_DEBUG").is_some() as u32 as f32;
    }
}

/// The height of an empty mirrored-characters layer, matching no surface.
pub const NO_PLANE: f32 = 1e9;

/// What the effects draw needs to reflect in an effect water mesh: the pipelines (see-through, then opaque) and the
/// frame's group 0 (render/effects.rs draws each with the mesh's texture at group 1).
pub struct FxWater {
    pub pipes: [wgpu::RenderPipeline; 2],
    pub group: wgpu::BindGroup,
    /// The zone's water heights, to skip meshes nowhere near one before drawing (the shader checks each vertex).
    pub heights: Vec<f32>,
    /// The zone's water levels, for the meshes placed on one (`surface`).
    pub levels: std::sync::Arc<Vec<Level>>,
}

/// An effect mesh whose origin is this far from every water height is not drawn again (its vertices could still
/// reach one this far out; sea sheets are placed at their surface).
const FX_NEAR: f32 = 8.0;

impl FxWater {
    /// Whether an effect mesh placed at height `y` (its read-back world position) may lie on the water.
    pub fn near_level(&self, y: f32) -> bool {
        self.heights.iter().any(|h| (y - h).abs() <= FX_NEAR)
    }

    /// Whether a flat effect mesh whose plane lies at height `y` is a water surface seen from above by an eye at
    /// height `eye_y` (y grows downward): on a level, the eye over it (`water_first`).
    pub fn surface(&self, y: f32, eye_y: f32) -> bool {
        eye_y < y && self.levels.iter().any(|l| l.holds(y))
    }
}

/// A flat sheet of the zone's effects more than this far below a reflected sheet's plane lies under it (`water_first`). A
/// sea is often drawn as sheets a few hundredths apart: Port Bastok's black `down` lies 0.06 under its `1sea`, off the
/// water level, and must keep drawing before it. Anything else lies under a sheet from LEVEL_TOL below it, so an effect
/// on a character wading in the water still draws over it.
pub const UNDER_SHEET: f32 = 0.01;

/// The effects' draw order with the water surfaces first: `surface` gives a reflected water sheet's plane (its origin
/// at the sheet's height) and how far it reaches across x/z, `at` any item's place (a flat sheet's plane) and how far
/// under a sheet it must lie to be under it (UNDER_SHEET for a flat sheet, else LEVEL_TOL; None: unknown). Every point
/// above such a plane lies in front of it along any ray from an eye above it, so the items not below a sheet (within its
/// reach; y grows downward) draw after all the sheets. The sheets and the items below
/// them keep their order among themselves (retail draws some under the sea after it, as Norg's mirrored lamps), and
/// are keyed past every other transparent thing (render/effects.rs break_before), which then draws after them. Linear
/// in the items times the sheets (a few).
pub fn water_first(
    items: Vec<(f32, u32)>,
    surface: impl Fn(u32) -> Option<(Vec3, f32)>,
    at: impl Fn(u32) -> Option<(Vec3, f32)>,
) -> Vec<(f32, u32)> {
    let sheets: Vec<Option<(Vec3, f32)>> = items.iter().map(|&(_, e)| surface(e)).collect();
    let planes: Vec<(Vec3, f32)> = sheets.iter().flatten().copied().collect();
    if planes.is_empty() {
        return items;
    }
    let under = |(p, below): (Vec3, f32)| {
        planes.iter().any(|(o, reach)| p.y > o.y + below && (p.x - o.x).hypot(p.z - o.z) <= *reach)
    };
    let (mut first, rest): (Vec<_>, Vec<_>) =
        items.into_iter().zip(sheets).partition(|&((_, e), sheet)| sheet.is_some() || at(e).is_some_and(under));
    first.iter_mut().for_each(|f| f.0.0 = f32::INFINITY);
    first.into_iter().chain(rest).map(|(it, _)| it).collect()
}

pub struct Reflections {
    layout: wgpu::BindGroupLayout,
    /// Group 0 for effect meshes: `layout`'s and the effects' per-element output (vertex stage).
    fx_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    /// The effect-mesh pipelines (see-through, opaque), made at the first frame with effects.
    fx_pipes: Option<[wgpu::RenderPipeline; 2]>,
    shader: wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    uniform: wgpu::Buffer,
    /// The scenery water's faces and their vertex buffer.
    water: (std::sync::Arc<WaterSurface>, wgpu::Buffer),
    /// The zone's water levels; with none, no effect mesh is water.
    pub levels: std::sync::Arc<Vec<Level>>,
    /// Where the water meets the land (render/shore.rs), and its texture (distance, bed depth).
    shore: std::sync::Arc<super::shore::Shore>,
    /// Far and deep everywhere until the field is built.
    shore_view: wgpu::TextureView,
    shore_ready: bool,
    /// The field was uploaded, or turned out empty or too large.
    shore_settled: bool,
    /// The reflections are on (Settings' Reflections); without them only Water's surface draws.
    pub reflect: bool,
    /// Enhanced Graphics' Water: the surface's own look (highlight, refraction, clarity, foam, rain rings).
    pub surface: bool,
    /// Water's High: the scenery mirrored in the nearest water level (`scene_plane`), with or without Reflections.
    pub high: bool,
    /// The level scene_plane chose last frame, the level drawn and its fade (`scene_fade`), and the clock then.
    scene_last: Option<f32>,
    scene_drawn: (Option<f32>, f32),
    scene_clock: Option<f32>,
    /// The frame copy (same size and format as the scene) and the view its pixels are read through.
    copy: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// This frame's copy was taken (else rays take the sky).
    copied: bool,
    /// The scene's depth from before the effects drew, and whether this frame has it (`copy_depth`).
    before: Option<(wgpu::Texture, wgpu::TextureView)>,
    before_copied: bool,
    /// This frame's mirrored-character heights, for the effect water drawn later.
    mirrored: Option<[f32; 4]>,
    /// A 1 x 1 stand-in when the scene can't be copied, and as a one-layer array when no character is mirrored.
    blank: wgpu::TextureView,
    blank_array: wgpu::TextureView,
    /// The heights under characters' feet (`PlaneGrid`).
    pub planes: PlaneGrid,
    /// The mirrored characters at half the scene's size, one array layer per plane (MIRROR_PLANES): its size, each
    /// layer's view to draw into, the whole array to read, and a depth buffer (cleared per plane).
    layer: Option<([u32; 2], Vec<wgpu::TextureView>, wgpu::TextureView, wgpu::TextureView)>,
    linear: wgpu::Sampler,
    /// The camera at the last frame (eye, view direction, clock) and its motion lately (units and radians a second).
    last_view: Option<(Vec3, Vec3, f32)>,
    motion: [f32; 2],
    /// The sky clouds this frame (render/clouds.rs Clouds::prepare_water; `set_clouds`), and the stand-ins read
    /// without them (a zeroed uniform: none show), with the noise's sampler.
    clouds: Option<super::clouds::WaterClouds>,
    no_clouds: super::clouds::WaterClouds,
    cloud_samp: wgpu::Sampler,
}

/// The camera's motion as the water's ripples see it (reflect.wgsl `calm`): a jump in speed or turning counts at
/// once, and it settles back over about this long (seconds), so ripples return gradually once the camera stops.
const MOTION_SETTLE: f32 = 0.4;

/// A frame's motion is taken as at most this (units and radians a second): faster is a cut or a teleport, and every
/// ripple has calmed well before it (reflect.wgsl calm), so they return within a second after one.
const MOTION_MAX: [f32; 2] = [30.0, 6.0];

/// The camera's motion after a frame `dt` seconds on (`prev` lately, `speed` and `turn` this frame's): the larger of
/// this frame's (capped) and the last decayed.
pub fn motion_after(prev: [f32; 2], speed: f32, turn: f32, dt: f32) -> [f32; 2] {
    let k = (-dt / MOTION_SETTLE).exp();
    [speed.min(MOTION_MAX[0]).max(prev[0] * k), turn.min(MOTION_MAX[1]).max(prev[1] * k)]
}

/// The colour target: the shader's colour, premultiplied by its weight in alpha, over the frame (a highlight adds
/// colour with no weight); the frame's alpha kept.
fn target(format: wgpu::TextureFormat) -> wgpu::ColorTargetState {
    wgpu::ColorTargetState {
        format,
        blend: Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        }),
        write_mask: wgpu::ColorWrites::ALL,
    }
}

/// The shore field's texture (render/shore.rs ShoreField::texels).
fn shore_texture(gpu: &Gpu, size: [u32; 2], texels: &[[u8; 2]]) -> wgpu::TextureView {
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("reflections shore"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    gpu.queue.write_texture(
        t.as_image_copy(),
        bytemuck::cast_slice(texels),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * 2), rows_per_image: None },
        t.size(),
    );
    t.create_view(&Default::default())
}

impl Reflections {
    /// `format`: the scene's colour format (as the zone pass writes it).
    pub fn new(
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        water: std::sync::Arc<WaterSurface>,
        levels: std::sync::Arc<Vec<Level>>,
        shore: std::sync::Arc<super::shore::Shore>,
    ) -> Self {
        let device = &gpu.device;
        let tex = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let entries = [
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            tex(1, wgpu::TextureSampleType::Float { filterable: false }),
            tex(2, wgpu::TextureSampleType::Float { filterable: false }),
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            tex(6, wgpu::TextureSampleType::Float { filterable: true }),
            tex(7, wgpu::TextureSampleType::Float { filterable: false }),
            // The sky clouds (render/clouds.rs): their uniform, noise and its sampler.
            wgpu::BindGroupLayoutEntry {
                binding: 8,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            tex(9, wgpu::TextureSampleType::Float { filterable: true }),
            wgpu::BindGroupLayoutEntry {
                binding: 10,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("reflections"),
            entries: &entries,
        });
        let mut fx_entries = entries.to_vec();
        fx_entries.push(wgpu::BindGroupLayoutEntry {
            binding: 5,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let fx_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("reflections fx"),
            entries: &fx_entries,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("reflections"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("reflections"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("reflections"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<SurfVert>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Unorm8x4],
                })],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            // The scene's depth is read in the shader instead, so the pass can sample it.
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(target(format))],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("reflections"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let water_buf = {
            let bytes: &[u8] = bytemuck::cast_slice(&water.verts);
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("reflections faces"),
                size: (bytes.len() as u64).max(20),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            if !bytes.is_empty() {
                gpu.queue.write_buffer(&buf, 0, bytes);
            }
            buf
        };
        let blank_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("reflections blank"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: format.remove_srgb_suffix(),
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let blank = blank_tex.create_view(&Default::default());
        let blank_array = blank_tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        log::info!(
            "reflections: {} water levels, {} scenery water faces in {} tiles",
            levels.len(),
            water.verts.len() / 3,
            water.tiles.len()
        );
        let planes = PlaneGrid::build(&water, &levels);
        let shore_view = shore_texture(gpu, [1, 1], &[[255; 2]]);
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("reflections layer"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let no_clouds = super::clouds::WaterClouds {
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("reflections no clouds"),
                size: std::mem::size_of::<super::clouds::CloudU>() as u64,
                usage: wgpu::BufferUsages::UNIFORM,
                mapped_at_creation: false,
            }),
            noise: device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("reflections no clouds"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default()),
        };
        let cloud_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("reflections clouds"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Self {
            layout,
            fx_layout,
            pipeline,
            fx_pipes: None,
            shader,
            format,
            uniform,
            water: (water, water_buf),
            levels,
            shore,
            shore_view,
            shore_ready: false,
            shore_settled: false,
            reflect: true,
            surface: false,
            high: false,
            scene_last: None,
            scene_drawn: (None, 0.0),
            scene_clock: None,
            copy: None,
            copied: false,
            before: None,
            before_copied: false,
            mirrored: None,
            blank,
            blank_array,
            planes,
            layer: None,
            linear,
            last_view: None,
            motion: [0.0; 2],
            clouds: None,
            no_clouds,
            cloud_samp,
        }
    }

    /// The sky clouds the water reflects this frame (render/clouds.rs Clouds::prepare_water), None for none: the
    /// sky as retail's dome alone.
    pub fn set_clouds(&mut self, clouds: Option<super::clouds::WaterClouds>) {
        self.clouds = clouds;
    }

    /// Starts the zone's shore field when Water is first drawn, and uploads it once built (nothing more to do then).
    fn load_shore(&mut self, gpu: &Gpu) {
        if !self.surface || self.shore_settled {
            return;
        }
        self.shore.start();
        let Some(f) = self.shore.field() else { return };
        self.shore_settled = true;
        if f.size[0].max(f.size[1]) > gpu.max_texture_2d {
            log::warn!("shore field: {}x{} is over the GPU's texture size, left out", f.size[0], f.size[1]);
        } else if !f.is_empty() {
            self.shore_view = shore_texture(gpu, f.size, &f.texels);
            self.shore_ready = true;
        }
    }

    /// The zone's open sea, for the horizon (Water): the height of the water that ends with no shore, when that
    /// is at least OPEN_SEA out (a river's or a lake's edges are its banks).
    pub fn sea(&self) -> Option<f32> {
        self.shore.field().filter(|_| self.shore_ready)?.open.filter(|o| o.1 >= OPEN_SEA).map(|o| o.0)
    }

    /// The water level to mirror the scenery in this frame (Water's High; `scene_plane`) and its fade (`scene_fade`),
    /// at the clock `seconds`; none without High. A frame drawn again at the same clock keeps the fade.
    pub fn scene_plane(&mut self, eye: Vec3, seconds: f32) -> (Option<f32>, f32) {
        self.scene_last = if self.high { scene_plane(&self.levels, eye, self.scene_last) } else { None };
        // The first frame, or one after a gap of a second or more (a zone change, a pause), is a cut: no fade.
        let gap = self.scene_clock.is_none_or(|c| (seconds - c).abs() >= 1.0);
        let dt = self.scene_clock.map_or(0.0, |c| (seconds - c).clamp(0.0, SCENE_FADE));
        self.scene_clock = Some(seconds);
        self.scene_drawn = if gap {
            (self.scene_last, self.scene_last.map_or(0.0, |_| 1.0))
        } else {
            scene_fade(self.scene_drawn, self.scene_last, dt)
        };
        self.scene_drawn
    }

    /// The mirrored characters' layers for a scene of `size` (half its size, in the pipelines' `format`): each
    /// plane's colour view and the shared depth view, made on first use or a size change.
    pub fn layer(
        &mut self,
        gpu: &Gpu,
        size: [u32; 2],
        format: wgpu::TextureFormat,
    ) -> (&[wgpu::TextureView], &wgpu::TextureView) {
        let half = [size[0].div_ceil(2).max(1), size[1].div_ceil(2).max(1)];
        if self.layer.as_ref().is_none_or(|l| l.0 != half) {
            let colour = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("reflections characters"),
                size: wgpu::Extent3d { width: half[0], height: half[1], depth_or_array_layers: MIRROR_PLANES as u32 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let each = (0..MIRROR_PLANES as u32)
                .map(|k| {
                    colour.create_view(&wgpu::TextureViewDescriptor {
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_array_layer: k,
                        array_layer_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect();
            let all = colour.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
            self.layer = Some((half, each, all, super::depth_view(&gpu.device, half[0], half[1])));
        }
        let l = self.layer.as_ref().unwrap();
        (&l.1, &l.3)
    }

    /// The frame's group 0 over `depth` (and `outs`, the effects' per-element output, for effect meshes).
    fn group(&self, gpu: &Gpu, depth: &wgpu::TextureView, outs: Option<&wgpu::Buffer>) -> wgpu::BindGroup {
        let scene = if self.copied { self.copy.as_ref().map_or(&self.blank, |c| &c.1) } else { &self.blank };
        let layer = match (&self.layer, self.mirrored) {
            (Some(l), Some(_)) => &l.2,
            _ => &self.blank_array,
        };
        // The scenery's pass runs before the effects; theirs reads the copy `draw` took.
        let before = match (outs, &self.before) {
            (Some(_), Some((_, v))) if self.before_copied => v,
            _ => depth,
        };
        let clouds = self.clouds.as_ref().unwrap_or(&self.no_clouds);
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(scene) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(layer) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.linear) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&self.shore_view) },
            wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(before) },
            wgpu::BindGroupEntry { binding: 8, resource: clouds.uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&clouds.noise) },
            wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::Sampler(&self.cloud_samp) },
        ];
        if let Some(o) = outs {
            entries.push(wgpu::BindGroupEntry { binding: 5, resource: o.as_entire_binding() });
        }
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("reflections"),
            layout: if outs.is_some() { &self.fx_layout } else { &self.layout },
            entries: &entries,
        })
    }

    /// Copies the scene's `depth` before the effects draw into it, for the effect water (reflect.wgsl `before`);
    /// false when it can't be copied.
    fn copy_depth(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView) -> bool {
        let t = depth.texture();
        if !t.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            return false;
        }
        if self.before.as_ref().is_none_or(|(c, _)| c.size() != t.size() || c.format() != t.format()) {
            let c = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("reflections depth"),
                size: t.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: t.format(),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let v = c.create_view(&Default::default());
            self.before = Some((c, v));
        }
        let Some((c, _)) = &self.before else { return false };
        encoder.copy_texture_to_texture(t.as_image_copy(), c.as_image_copy(), t.size());
        true
    }

    /// Takes the frame copy (when the zone has water), then draws the scenery water in view over `color` (the scene,
    /// `color_tex` its texture when it can be copied), reading the scene's `depth`. `encode_gamma`: the zone pass
    /// writes gamma bytes (the copy is read the same way). `mirrored`: the heights of this frame's mirrored-character
    /// layers, when any was drawn. The copy, the uniforms and the mirrored layers stay for `fx_water` this frame.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        color_tex: Option<&wgpu::Texture>,
        depth: &wgpu::TextureView,
        mut params: Params,
        encode_gamma: bool,
        mirrored: Option<[f32; 4]>,
    ) {
        let vp = Mat4::from_cols_array_2d(&params.view_proj);
        let eye = Vec3::new(params.eye[0], params.eye[1], params.eye[2]);
        let ranges = self.water.0.visible(&vp, eye);
        self.copied = false;
        self.before_copied = false;
        self.mirrored = None;
        // Effect water may draw later this frame wherever the zone has a level.
        if ranges.is_empty() && self.levels.is_empty() {
            return;
        }
        let src = color_tex.filter(|t| t.usage().contains(wgpu::TextureUsages::COPY_SRC));
        if let Some(t) = src
            && self.copy.as_ref().is_none_or(|(c, _)| c.size() != t.size() || c.format() != t.format())
        {
            let c = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("reflections copy"),
                size: t.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: t.format(),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[t.format().remove_srgb_suffix()],
            });
            // Read as the zone pass wrote it: raw bytes when the shaders encode gamma themselves.
            let vf = if encode_gamma { t.format().remove_srgb_suffix() } else { t.format() };
            let view = c.create_view(&wgpu::TextureViewDescriptor { format: Some(vf), ..Default::default() });
            self.copy = Some((c, view));
        }
        self.copied = match (src, &self.copy) {
            (Some(t), Some((c, _))) => {
                encoder.copy_texture_to_texture(t.as_image_copy(), c.as_image_copy(), t.size());
                true
            }
            _ => false,
        };
        self.before_copied = self.copied && !self.levels.is_empty() && self.copy_depth(gpu, encoder, depth);
        self.mirrored = mirrored.filter(|_| self.layer.is_some());
        params.info[3] = self.copied as u32 as f32;
        params.mirror_heights = self.mirrored.unwrap_or([NO_PLANE; 4]);
        if self.mirrored.is_none() {
            params.scene = [0.0; 4];
        }
        params.set_levels(&self.levels);
        // How fast the camera moves and turns (the ripples calm down with it). A frame drawn again at the same clock
        // keeps the last; across a long gap (a pause, a zone change) the last only decays.
        let (forward, clock) = (Vec3::from_slice(&params.forward[..3]), params.info[2]);
        if let Some((e0, f0, c0)) = self.last_view {
            let dt = clock - c0;
            if dt > 1e-4 && dt < 0.5 {
                let turn = f0.angle_between(forward);
                let turn = if turn.is_finite() { turn } else { 0.0 };
                self.motion = motion_after(self.motion, eye.distance(e0) / dt, turn / dt, dt);
            } else if dt.abs() > 1e-4 {
                self.motion = motion_after(self.motion, 0.0, 0.0, dt.abs());
            }
        }
        if self.last_view.is_none_or(|l| l.2 != clock) {
            self.last_view = Some((eye, forward, clock));
        }
        params.motion = [self.motion[0], self.motion[1], 0.0, 0.0];
        self.load_shore(gpu);
        params.shore = match self.shore.field() {
            Some(f) if self.shore_ready => f.transform(),
            _ => [0.0; 4],
        };
        params.horizon = match self.sea() {
            Some(y) => [y, 1.0, 0.0, 0.0],
            None => [0.0; 4],
        };
        gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));
        if ranges.is_empty() {
            return;
        }
        let group = self.group(gpu, depth, None);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("reflections"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.set_vertex_buffer(0, self.water.1.slice(..));
        for r in ranges {
            pass.draw(r, 0..1);
        }
    }

    /// The effect water for this frame's effects draw (after `draw`): `tex_layout` the effects' texture group,
    /// `outs` their per-element output, `depth` the scene's. None in a zone without water levels.
    pub fn fx_water(
        &mut self,
        gpu: &Gpu,
        tex_layout: &wgpu::BindGroupLayout,
        outs: &wgpu::Buffer,
        depth: &wgpu::TextureView,
    ) -> Option<FxWater> {
        if self.levels.is_empty() {
            return None;
        }
        if self.fx_pipes.is_none() {
            let pl = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("reflections fx"),
                bind_group_layouts: &[Some(&self.fx_layout), Some(tex_layout)],
                immediate_size: 0,
            });
            let pipe = |opaque: bool| {
                gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("reflections fx"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &self.shader,
                        entry_point: Some("vs_fx"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<crate::fx::lib::MeshVertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![
                                0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32x2
                            ],
                        })],
                    },
                    primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &self.shader,
                        entry_point: Some("fs_fx"),
                        compilation_options: wgpu::PipelineCompilationOptions {
                            constants: &[("FX_OPAQUE", opaque as u32 as f64)],
                            ..Default::default()
                        },
                        targets: &[Some(target(self.format))],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
            self.fx_pipes = Some([pipe(false), pipe(true)]);
        }
        let group = self.group(gpu, depth, Some(outs));
        let heights = self.levels.iter().map(|l| l.y).collect();
        let levels = self.levels.clone();
        self.fx_pipes.clone().map(|pipes| FxWater { pipes, group, heights, levels })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collision(tris: Vec<[Vec3; 3]>, kinds: Vec<u8>, flags: u32) -> Collision {
        let n = tris.len();
        Collision {
            tris,
            flags: vec![0; n],
            cam_pass: vec![false; n],
            decal: vec![false; n],
            normals: vec![Vec3::NEG_Y; n],
            kinds,
            object: vec![0; n],
            objects: vec![crate::dat::collision::Object {
                flags,
                y_range: (0.0, 0.0),
                area: 0,
                lights: [0; 4],
                link: 0,
                door: 0,
                vis: 0,
            }],
            entries: Vec::new(),
            cells: Vec::new(),
            grid: (0, 0),
        }
    }

    /// Water sheet 1 (y 0, reach 10) moves before the crystal 0 above it, keyed past the rest; the fish 2 under it
    /// keeps its place after it, the lamp 3 beyond its reach and the trail 4 (no place) stay after.
    #[test]
    fn water_first_moves_sheets_before_what_stands_over_them() {
        let items = vec![(9.0, 0), (5.0, 1), (4.0, 2), (3.0, 3), (2.0, 4)];
        let at = |e: u32| {
            match e {
                0 => Some(Vec3::new(1.0, -2.0, 1.0)),
                1 => Some(Vec3::ZERO),
                2 => Some(Vec3::new(2.0, 3.0, 0.0)),
                3 => Some(Vec3::new(30.0, 3.0, 0.0)),
                _ => None,
            }
            .map(|p| (p, LEVEL_TOL))
        };
        let surface = |e: u32| (e == 1).then_some((Vec3::ZERO, 10.0));
        let order = water_first(items.clone(), surface, at);
        assert_eq!(order.iter().map(|o| o.1).collect::<Vec<_>>(), [1, 2, 0, 3, 4]);
        assert!(order[..2].iter().all(|o| o.0 == f32::INFINITY));
        assert_eq!(order[2..], [(9.0, 0), (3.0, 3), (2.0, 4)]);
        // No sheet (reflections off, or the eye under the water): retail's order.
        assert_eq!(water_first(items.clone(), |_| None, at), items);
    }

    /// Port Bastok's sea in retail's order: its black `down` (2), 0.06 under the reflected 1sea (0) and off the level,
    /// then 1sea and col1 (1). `down` keeps its place before the sheets: drawn after 1sea, it failed the depth test
    /// against 1sea's and the harbour turned pale. A spell (3) on a character wading 0.3 under the sea still draws after
    /// them, as does a crystal (4) on the water.
    #[test]
    fn water_first_keeps_a_sheet_just_under_the_sea_before_it() {
        let items = vec![(9.0, 2), (8.0, 0), (7.0, 1), (6.0, 3), (5.0, 4)];
        let at = |e: u32| match e {
            0 => Some((Vec3::new(0.0, 9.8398, 0.0), UNDER_SHEET)),
            1 => Some((Vec3::new(0.0, 9.8699, 0.0), UNDER_SHEET)),
            2 => Some((Vec3::new(0.0, 9.8999, 0.0), UNDER_SHEET)),
            3 => Some((Vec3::new(5.0, 10.14, 5.0), LEVEL_TOL)),
            _ => Some((Vec3::new(-5.0, 9.83, 5.0), LEVEL_TOL)),
        };
        let surface = |e: u32| (e < 2).then(|| (at(e).unwrap().0, 443.0));
        let order = water_first(items, surface, at);
        assert_eq!(order.iter().map(|o| o.1).collect::<Vec<_>>(), [2, 0, 1, 3, 4]);
    }

    /// Water's High: the scenery mirrored in a level lands on the water where the reflected ray meets it, and only
    /// what lies above the water is drawn (the oblique near plane), with the far end of the view kept.
    #[test]
    fn scene_mirror_lands_on_the_water() {
        let h = 10.0;
        let cam = crate::render::Camera {
            eye: Vec3::new(3.0, 2.0, -40.0),
            target: Vec3::new(0.0, 8.0, 0.0),
            up: Vec3::NEG_Y,
            fov_y: 0.8,
            ..Default::default()
        };
        let (view, proj) = (cam.view(), cam.proj(16.0 / 9.0));
        let (vp, eye) = scene_mirror(view, proj, cam.eye, h);
        assert!((eye - Vec3::new(3.0, 18.0, -40.0)).length() < 1e-4);
        let ndc = |m: Mat4, p: Vec3| {
            let c = m * p.extend(1.0);
            c.truncate() / c.w
        };
        let straight = proj * view;
        for x in [Vec3::new(0.0, 4.0, 10.0), Vec3::new(-20.0, -30.0, 80.0), Vec3::new(5.0, 9.0, 3.0)] {
            // Where the eye sees x's reflection: the line from the eye to x mirrored, through the water.
            let xm = mirror(h).transform_point3(x);
            let on = cam.eye + (xm - cam.eye) * ((h - cam.eye.y) / (xm.y - cam.eye.y));
            let (a, b) = (ndc(vp, x), ndc(straight, on));
            assert!((a.truncate() - b.truncate()).length() < 1e-3, "{x}: {a} {b}");
            assert!(a.z > 0.0 && a.z < 1.0, "kept {x}: {a}");
        }
        // Under the water (and on it): cut by the near plane.
        for x in [Vec3::new(0.0, 12.0, 10.0), Vec3::new(0.0, h, 30.0)] {
            assert!(ndc(vp, x).z < 0.0, "{x}");
        }
        // Far off over the water: still in front of the far plane.
        assert!(ndc(vp, Vec3::new(0.0, -200.0, 3000.0)).z < 1.0);
    }

    /// The level to mirror: the nearest exact one under the eye within reach; the last one kept until another is
    /// clearly nearer.
    #[test]
    fn scene_plane_nearest_and_kept() {
        let at = |y: f32, lo: [f32; 2], hi: [f32; 2]| Level { y, exact: true, lo, hi, faces: 1 };
        let sea = at(10.0, [-500.0, -500.0], [500.0, 0.0]);
        let pond = at(4.0, [20.0, 20.0], [30.0, 30.0]);
        let above = at(-5.0, [-10.0, -10.0], [10.0, 10.0]);
        let bed = Level { exact: false, ..at(1.0, [-10.0, -10.0], [10.0, 10.0]) };
        let levels = [sea, pond, above, bed];
        // Over the sea's shore: the sea (6 down), not the pond (2 down but 28 across) or the levels above or a bed.
        assert_eq!(scene_plane(&levels, Vec3::new(0.0, 0.0, 5.0), None), Some(10.0));
        // Beside the pond: the pond.
        assert_eq!(scene_plane(&levels, Vec3::new(25.0, 0.0, 25.0), None), Some(4.0));
        // Between them: the pond clearly nearer (sea 19 across + 10, pond 1 + 4) takes over; less clearly (sea 12 + 10,
        // pond 8 + 4), the last one stays.
        let eye = Vec3::new(25.0, 0.0, 19.0);
        assert_eq!(scene_plane(&levels, eye, Some(10.0)), Some(4.0));
        let eye = Vec3::new(25.0, 0.0, 12.0);
        assert_eq!(scene_plane(&levels, eye, Some(10.0)), Some(10.0));
        assert_eq!(scene_plane(&levels, eye, None), Some(4.0));
        // At the limits: entered at 0.25 above and REACH across, kept to 0.1 above and REACH + 16.
        let low = Vec3::new(25.0, 3.8, 25.0);
        assert_eq!(scene_plane(&[pond], low, None), None);
        assert_eq!(scene_plane(&[pond], low, Some(4.0)), Some(4.0));
        assert_eq!(scene_plane(&[pond], Vec3::new(25.0, 3.95, 25.0), Some(4.0)), None);
        let far = Vec3::new(25.0, 0.0, 30.0 + REACH + 8.0);
        assert_eq!(scene_plane(&[pond], far, None), None);
        assert_eq!(scene_plane(&[pond], far, Some(4.0)), Some(4.0));
        // Under every level, or too far: none.
        assert_eq!(scene_plane(&levels, Vec3::new(0.0, 20.0, 0.0), None), None);
        assert_eq!(scene_plane(&[pond], Vec3::new(400.0, 0.0, 25.0), None), None);
    }

    /// The mirrored scene fades in, and out before another level (or none) fades in: never a jump, and a full change
    /// back and forth takes at least twice SCENE_FADE however often the wanted level flips.
    #[test]
    fn scene_fades_never_jump() {
        let dt = 1.0 / 60.0;
        let mut now = (None, 0.0);
        let mut last_w = 0.0f32;
        let mut reversals = 0;
        let mut rising = true;
        // The wanted level flipping every frame between the pond and none for 3 seconds.
        for k in 0..180 {
            let want = (k % 2 == 0).then_some(4.0);
            now = scene_fade(now, want, dt);
            let w = if now.0 == Some(4.0) { now.1 } else { 0.0 };
            assert!((w - last_w).abs() <= dt / SCENE_FADE + 1e-6, "a jump at {k}: {last_w} to {w}");
            if (w > last_w) != rising && w != last_w {
                rising = !rising;
                reversals += 1;
            }
            last_w = w;
        }
        assert!(reversals as f32 / 3.0 <= 1.0 / SCENE_FADE, "{reversals} reversals in 3 s");
        // Wanted steadily: fully in after SCENE_FADE; then another level: out first, then in.
        let mut now = (None, 0.0);
        for _ in 0..40 {
            now = scene_fade(now, Some(4.0), dt);
        }
        assert_eq!(now, (Some(4.0), 1.0));
        now = scene_fade(now, Some(10.0), dt);
        assert!(now.0 == Some(4.0) && now.1 < 1.0);
        for _ in 0..40 {
            now = scene_fade(now, Some(10.0), dt);
        }
        assert_eq!(now.0, Some(10.0));
    }

    fn flat(x: f32, y: f32) -> [Vec3; 3] {
        [Vec3::new(x, y, 0.0), Vec3::new(x + 1.0, y, 0.0), Vec3::new(x, y, 1.0)]
    }

    /// A reflecting face from world corners.
    fn face(corners: [Vec3; 3], kind: f32) -> Face {
        Face { corners, kind, color: [255; 4] }
    }

    /// Camera and frame uniforms for the GPU tests: no fog nearby, `clear` the sky, the copy unread.
    fn params(cam: &crate::render::Camera, clear: [f32; 4]) -> Params {
        Params {
            view_proj: cam.view_proj(1.0).to_cols_array_2d(),
            proj: cam.proj(1.0).to_cols_array_2d(),
            view_inv: cam.view().inverse().to_cols_array_2d(),
            eye: [cam.eye.x, cam.eye.y, cam.eye.z, 1.0],
            forward: (cam.target - cam.eye).normalize().extend(0.0).to_array(),
            info: [0.0, 1.0, 0.0, 0.0],
            clear,
            fog_color: [0.0; 4],
            fog: [500.0, 1000.0, crate::render::NEAR, crate::render::FAR],
            sky_colors: [[0.0; 4]; 8],
            sky_stops: [[0.0; 4]; 2],
            mirror_heights: [NO_PLANE; 4],
            levels: [[0.0; 4]; MAX_LEVELS],
            counts: [0.0; 4],
            water: [0.0, 1.0, 0.0, 0.0],
            sun: [0.0, -1.0, 0.0, 0.0],
            sun_color: [0.0; 4],
            ambient: [0.0; 4],
            motion: [0.0; 4],
            shore: [0.0; 4],
            horizon: [0.0; 4],
            scene: [0.0; 4],
        }
    }

    #[test]
    fn levels_from_the_water_faces() {
        // Water height 1.5 (bits 6..25, 1/256 units, shifted as water_of reads it).
        let flags = ((1.5f32 * 256.0) as u32) << 6;
        assert_eq!(water_of(flags), 1.5);
        // A bed below the surface (y 3 > 1.5) and a bank wholly above it (y 0): one exact level at 1.5.
        let c = collision(vec![flat(0.0, 3.0), flat(50.0, 0.0), flat(60.0, 3.1)], vec![9, 9, 9], flags);
        let l = water_levels(&c);
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].y, l[0].exact, l[0].faces), (1.5, true, 2));
        assert_eq!((l[0].lo, l[0].hi), ([0.0, 0.0], [61.0, 1.0]));
        // Without a height: flat faces only, by their own height; other kinds and steep faces left out.
        let steep = [Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)];
        let c = collision(vec![flat(0.0, 2.0), steep, flat(100.0, 2.0), flat(5.0, 2.1)], vec![9, 9, 1, 9], 0);
        let l = water_levels(&c);
        assert_eq!(l.len(), 1);
        assert!(!l[0].exact && (l[0].y - 2.05).abs() < 1e-5 && l[0].faces == 2, "{l:?}");
    }

    #[test]
    fn levels_hold_the_drawn_surface() {
        let exact = Level { y: 20.0, exact: true, lo: [0.0, 0.0], hi: [10.0, 10.0], faces: 1 };
        // Bibiki Bay's sea half a unit off its collision height still holds; a quay 2 above does not.
        assert!(exact.holds(19.5) && exact.holds(20.6));
        assert!(!exact.holds(18.0) && !exact.holds(21.0));
        // A bed level: the surface may stand up to BED_ABOVE above it (y grows downward), not below it.
        let bed = Level { exact: false, ..exact };
        assert!(bed.holds(17.5) && bed.holds(20.5));
        assert!(!bed.holds(16.0) && !bed.holds(21.0));
        assert!(exact.covers(12.0, -2.0, 4.0) && !exact.covers(15.0, 5.0, 4.0));
        assert_eq!(level_at(&[bed, exact], Vec3::new(5.0, 20.2, 5.0), 0.0), Some(&bed));
        assert_eq!(level_at(&[exact], Vec3::new(50.0, 20.0, 5.0), 4.0), None);
    }

    #[test]
    fn water_is_a_model_wholly_on_a_level() {
        let levels = [Level { y: 20.0, exact: true, lo: [0.0, 0.0], hi: [100.0, 100.0], faces: 1 }];
        let sheet = |y: f32, x: f32| {
            [
                [Vec3::new(x, y, 0.0), Vec3::new(x + 10.0, y, 0.0), Vec3::new(x, y, 10.0)],
                [Vec3::new(x + 10.0, y, 0.0), Vec3::new(x + 10.0, y, 10.0), Vec3::new(x, y, 10.0)],
            ]
        };
        // A sheet at the level: water.
        assert!(is_water(&sheet(20.1, 0.0), &levels));
        // A beach: half at the waterline, half up the shore: not water.
        let beach = [sheet(20.0, 0.0), sheet(17.0, 10.0)].concat();
        assert!(!is_water(&beach, &levels));
        // A sheet away from the level's faces, or a stray small face on it: not water.
        assert!(!is_water(&sheet(20.0, 300.0), &levels));
        let tiny = [[Vec3::new(1.0, 20.0, 1.0), Vec3::new(2.0, 20.0, 1.0), Vec3::new(1.0, 20.0, 2.0)]];
        assert!(!is_water(&tiny, &levels));
        assert!(!is_water(&sheet(20.0, 0.0), &[]));
        // Only exact levels: a sheet on a bed level may be the bed.
        assert!(!is_water(&sheet(20.0, 0.0), &[Level { exact: false, ..levels[0] }]));
    }

    /// Mhaura's bay: the collision's water ends at z -40, its water tiles run on past it, then out to the side. Those
    /// beside the water are water too; one elsewhere or higher is not.
    #[test]
    fn water_spreads_past_its_level() {
        let levels = [Level { y: -0.1, exact: true, lo: [-80.0, -40.0], hi: [80.0, 40.0], faces: 1 }];
        let tile = |x: f32, y: f32, z: f32| {
            [
                [Vec3::new(x, y, z), Vec3::new(x + 40.0, y, z), Vec3::new(x, y, z + 40.0)],
                [Vec3::new(x + 40.0, y, z), Vec3::new(x + 40.0, y, z + 40.0), Vec3::new(x, y, z + 40.0)],
            ]
        };
        let sheet = |x: f32, y: f32, z: f32| {
            let t = tile(x, y, z);
            assert!(is_sheet(&t, &levels) && !is_water(&t, &levels), "{x} {z}");
            Sheet::of(&t, "").unwrap()
        };
        let inside = tile(0.0, 0.0, -40.0);
        assert!(is_water(&inside, &levels));
        let water = [Sheet::of(&inside, "").unwrap()];
        let sheets = [
            // Two tiles on, before the one between them in the list.
            sheet(0.0, 0.0, -120.0),
            sheet(0.0, 0.0, -80.0),
            sheet(40.0, 0.0, -120.0),
            sheet(0.0, 0.0, -300.0),
            sheet(-40.0, 0.2, -80.0),
        ];
        assert_eq!(spread(&water, &sheets), [true, true, true, false, false]);
        assert_eq!(spread(&[], &sheets), [false; 5]);
        // Textured (a floor), or not flat: no tile.
        assert!(Sheet::of(&inside, "model   yuka").is_none());
        assert!(Sheet::of(&[tile(0.0, 0.0, 0.0), tile(0.0, -0.6, 40.0)].concat(), "").is_none());
        // Well under the water, or half a beach: not on a level.
        assert!(!is_sheet(&tile(0.0, 2.0, -80.0), &levels));
        assert!(!is_sheet(&[tile(0.0, 0.0, -80.0), tile(0.0, -3.0, -120.0)].concat(), &levels));
        assert!(!is_sheet(&tile(0.0, 0.0, -80.0), &[Level { exact: false, ..levels[0] }]));
    }

    #[test]
    fn mixed_tiles_reflect_their_water_faces() {
        // The river's collision: water height 6 over a bed square 0..20 at y 6.6 (y grows downward).
        let flags = ((6.0f32 * 256.0) as u32) << 6;
        let bed = |x: f32, z: f32, s: f32, y: f32| {
            [
                [Vec3::new(x, y, z), Vec3::new(x + s, y, z), Vec3::new(x, y, z + s)],
                [Vec3::new(x + s, y, z), Vec3::new(x + s, y, z + s), Vec3::new(x, y, z + s)],
            ]
        };
        let c = collision(bed(0.0, 0.0, 20.0, 6.6).to_vec(), vec![9, 9], flags);
        let wet = WetGrid::build(&c);
        assert!((wet.depth(Vec3::new(5.0, 6.6, 5.0)).unwrap() - 0.6).abs() < 1e-5);
        // Above the water, or off it: none.
        assert_eq!(wet.depth(Vec3::new(5.0, 5.0, 5.0)), None);
        assert_eq!(wet.depth(Vec3::new(25.0, 6.6, 5.0)), None);
        let levels = water_levels(&c);
        // A river tile: its riverbed drawn 0.6 under the water, its banks rising beside it (most of its area).
        let river = bed(5.0, 0.0, 10.0, 6.6);
        let bank = |x: f32| [Vec3::new(x, 6.6, 0.0), Vec3::new(x + 10.0, 0.0, 0.0), Vec3::new(x, 6.6, 20.0)];
        let tile: Vec<[Vec3; 3]> = [river.to_vec(), vec![bank(15.0), bank(25.0), bank(-10.0)]].concat();
        assert!(!is_water(&tile, &levels));
        assert_eq!(water_mask(&tile, &levels, &wet), Some(WaterMask::Faces(vec![true, true, false, false, false])));
        // Sand at the waterline (0.1 under) or dry above it: no water face.
        assert_eq!(water_mask(&[bed(0.0, 0.0, 10.0, 6.1).to_vec(), vec![bank(15.0)]].concat(), &levels, &wet), None);
        assert_eq!(water_mask(&[bed(0.0, 0.0, 10.0, 5.0).to_vec(), vec![bank(15.0)]].concat(), &levels, &wet), None);
        // A model wholly on the water stays whole.
        assert_eq!(water_mask(&bed(0.0, 0.0, 10.0, 6.1), &levels, &wet), Some(WaterMask::Whole));
        // A placement wholly 0.75 to 1.25 under the water (out of the level's reach) may still hold a mixed tile's
        // water faces; one wholly above the water or too deep may not.
        let none: [Level; 0] = [];
        let bx = |x: f32, ylo: f32, yhi: f32| (Vec3::new(x, ylo, 0.0), Vec3::new(x + 10.0, yhi, 10.0));
        let (a, b) = bx(0.0, 6.8, 7.2);
        assert!(may_hold_water(&none, &wet, a, b));
        let (a, b) = bx(0.0, 2.0, 5.0);
        assert!(!may_hold_water(&none, &wet, a, b));
        let (a, b) = bx(0.0, 7.5, 9.0);
        assert!(!may_hold_water(&none, &wet, a, b));
        // At the right depth but far from any water face (dry ground elsewhere in the zone): not walked.
        let (a, b) = bx(100.0, 6.8, 7.2);
        assert!(!may_hold_water(&none, &wet, a, b));
        let (a, b) = bx(0.0, 5.5, 5.9);
        assert!(may_hold_water(&levels, &WetGrid::default(), a, b));
        // Faces kept: a mixed tile's face whose corner normals lean toward its banks still points up; one facing
        // down is not.
        let m = Mat4::IDENTITY;
        let mask = WaterMask::Faces(vec![true, false]);
        let leaning = [[0.0, -0.7, 0.7], [0.0, -0.7, 0.7], [0.0, -1.0, 0.0]];
        assert!(mask.keeps(0, &m, leaning));
        assert!(!mask.keeps(1, &m, leaning));
        assert!(!mask.keeps(0, &m, [[0.0, 1.0, 0.0]; 3]));
        assert!(!WaterMask::Whole.keeps(0, &m, leaning));
    }

    #[test]
    fn water_colour_from_texture_and_corners() {
        assert_eq!(mean_rgba(&[0, 100, 200, 255, 100, 100, 0, 1]), [50, 100, 100, 128]);
        // Vertex colours as MODULATE2X (0x80 is 1), alpha as is.
        assert_eq!(water_color([100, 50, 200, 255], [[0x80, 0x80, 0x80, 0xff]; 3]), [100, 50, 200, 255]);
        assert_eq!(water_color([100, 100, 100, 200], [[0x40, 0xff, 0x80, 0x80]; 3]), [50, 199, 100, 100]);
    }

    #[test]
    fn tiles_cull_by_view_and_reach() {
        let s = WaterSurface::from_faces(
            [flat(0.0, 0.0), flat(40.0, 0.0), flat(1000.0, 0.0)].into_iter().map(|t| face(t, SEE_THROUGH)).collect(),
        );
        assert_eq!(s.tiles.len(), 3);
        // Looking down +x from above (y is down): the first two tiles are in view, the far one is past REACH.
        let eye = Vec3::new(-10.0, -5.0, 0.5);
        let view = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(20.0, 0.0, 0.5), Vec3::NEG_Y);
        let proj = glam::camera::rh::proj::directx::perspective(1.0, 1.5, 0.1, 2000.0);
        let vis = s.visible(&(proj * view), eye);
        assert_eq!(vis, vec![0..6]);
        // Looking the other way: none.
        let back = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(-40.0, 0.0, 0.5), Vec3::NEG_Y);
        assert!(s.visible(&(proj * back), eye).is_empty());
    }

    fn read(gpu: &Gpu, tex: &wgpu::Texture, w: u32, h: u32) -> Vec<u8> {
        let row = (w * 4).div_ceil(256) * 256;
        let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        gpu.queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        let d = buf.slice(..).get_mapped_range().unwrap();
        (0..h).flat_map(|y| d[(y * row) as usize..(y * row + w * 4) as usize].to_vec()).collect()
    }

    /// A large pond under the camera, the frame black: with nothing in the depth (far) the water takes the sky's
    /// colour (red here) at the Fresnel weight; with scenery in front of it everywhere (depth 0), nothing changes; with ground
    /// just under the surface (a shore) it is faint.
    #[test]
    fn gpu_sky_on_open_water_none_behind_scenery() {
        let Ok(gpu) = Gpu::headless() else { return };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let pond = [Vec3::new(-500.0, 0.0, -500.0), Vec3::new(500.0, 0.0, -500.0), Vec3::new(0.0, 0.0, 500.0)];
        let water = WaterSurface::from_faces(vec![face(pond, SEE_THROUGH)]);
        let mut r = Reflections::new(&gpu, format, std::sync::Arc::new(water), Default::default(), Default::default());
        let n = 32u32;
        let cam = crate::render::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::new(0.0, -3.0, -20.0),
            target: Vec3::new(0.0, 0.0, 0.0),
            up: Vec3::NEG_Y,
            fov_y: 0.8,
        };
        let mut params = params(&cam, [1.0, 0.0, 0.0, 1.0]);
        // The depth of ground 0.2 under the water at the pixel checked: shallow, so the reflection there is faint.
        let vp = cam.view_proj(1.0);
        let ndc = glam::Vec2::new(0.0 + 1.0 / n as f32, -0.5 - 1.0 / n as f32);
        let (a, b) = (vp.inverse().project_point3(ndc.extend(0.0)), vp.inverse().project_point3(ndc.extend(1.0)));
        let ground = a + (b - a) * ((0.2 - a.y) / (b.y - a.y));
        let shallow = vp.project_point3(ground).z;
        let mut centre = Vec::new();
        for d in [1.0f32, 0.0, shallow] {
            let depth = crate::render::depth_view(&gpu.device, n, n);
            let color = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = color.create_view(&Default::default());
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(d), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            params.info[3] = 0.0;
            // No frame copy: every ray takes the sky, so the colour shows where the water drew.
            r.draw(&gpu, &mut enc, &view, None, &depth, params, true, None);
            gpu.queue.submit([enc.finish()]);
            let px = read(&gpu, &color, n, n);
            // The lower middle of the screen looks at the water.
            let at = ((n * 3 / 4) * n + n / 2) as usize * 4;
            centre.push([px[at], px[at + 1], px[at + 2]]);
        }
        assert!(centre[0][0] > 20 && centre[0][1] == 0 && centre[0][2] == 0, "open water: {:?}", centre[0]);
        assert_eq!(centre[1], [0, 0, 0], "behind scenery");
        assert!(centre[2][0] * 4 < centre[0][0], "shallow water at the shore: {:?}", centre[2]);
    }

    /// One frame of a pond under the camera (`gpu_sky_on_open_water_none_behind_scenery`'s), the frame black and the
    /// depth cleared to `d`: the colour at the pixel checked (the lower middle).
    fn pond_frame(gpu: &Gpu, r: &mut Reflections, params: Params, d: f32, n: u32) -> [u8; 3] {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let depth = crate::render::depth_view(&gpu.device, n, n);
        let color = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = color.create_view(&Default::default());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(d), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        r.draw(gpu, &mut enc, &view, None, &depth, params, true, None);
        gpu.queue.submit([enc.finish()]);
        let px = read(gpu, &color, n, n);
        let at = ((n * 3 / 4) * n + n / 2) as usize * 4;
        [px[at], px[at + 1], px[at + 2]]
    }

    /// Water's surface alone (Reflections off): open water shows the sun's highlight only where the sun lies along the
    /// reflected view, and none at night; the shallows at a shore take foam; with Water off too nothing draws.
    #[test]
    fn gpu_water_surface_without_reflections() {
        let Ok(gpu) = Gpu::headless() else { return };
        let pond = [Vec3::new(-500.0, 0.0, -500.0), Vec3::new(500.0, 0.0, -500.0), Vec3::new(0.0, 0.0, 500.0)];
        let water = std::sync::Arc::new(WaterSurface::from_faces(vec![face(pond, SEE_THROUGH)]));
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut r = Reflections::new(&gpu, format, water.clone(), Default::default(), Default::default());
        r.reflect = false;
        let n = 32u32;
        let cam = crate::render::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::new(0.0, -3.0, -20.0),
            target: Vec3::new(0.0, 0.0, 0.0),
            up: Vec3::NEG_Y,
            fov_y: 0.8,
        };
        // The pixel checked looks at the surface here; the sun along the view mirrored in it.
        let vp = cam.view_proj(1.0);
        let ndc = glam::Vec2::new(0.0 + 1.0 / n as f32, -0.5 - 1.0 / n as f32);
        let (a, b) = (vp.inverse().project_point3(ndc.extend(0.0)), vp.inverse().project_point3(ndc.extend(1.0)));
        let on = a + (b - a) * ((0.0 - a.y) / (b.y - a.y));
        let v = (on - cam.eye).normalize();
        let mirrored = Vec3::new(v.x, -v.y, v.z);
        let mut params = params(&cam, [0.0, 0.0, 0.0, 1.0]);
        params.water = [1.0, 0.0, 0.0, 0.0];
        params.sun = mirrored.extend(1.0).to_array();
        params.sun_color = [1.0, 0.9, 0.8, 1.0];
        params.ambient = [0.5, 0.5, 0.5, 1.0];
        // Open water (nothing under it in reach): the depth's own colour, plus the highlight.
        let glint = pond_frame(&gpu, &mut r, params, 1.0, n);
        let mut away = params;
        away.sun = Vec3::new(-mirrored.x, mirrored.y, -mirrored.z).normalize().extend(1.0).to_array();
        let off_path = pond_frame(&gpu, &mut r, away, 1.0, n);
        assert!(
            glint[0] > off_path[0] + 8 && glint[0] > glint[2],
            "the sun's warm highlight: {glint:?} against {off_path:?}"
        );
        let mut night = params;
        night.sun[3] = 0.0;
        let dark = pond_frame(&gpu, &mut r, night, 1.0, n);
        assert!(dark.iter().zip(off_path).all(|(a, b)| a.abs_diff(b) < 4), "no glint: {dark:?} {off_path:?}");
        // The same pond with the collision's shore all along it (render/shore.rs: no distance, a shallow bed).
        let field = crate::render::shore::ShoreField {
            origin: [-600.0, -600.0],
            cell: 1200.0,
            size: [1, 1],
            texels: vec![[0, 40]],
            open: None,
        };
        let mut r2 = Reflections::new(&gpu, format, water, Default::default(), std::sync::Arc::new(field.into()));
        r2.surface = true;
        r2.reflect = false;
        let mut foam = night;
        foam.info[2] = 0.0;
        // Drawn fine enough for the foam (it fades out under a pixel wide); the same spot's depth.
        let fine = 256;
        let ndc = glam::Vec2::new(1.0 / fine as f32, -0.5 - 1.0 / fine as f32);
        let (a, b) = (vp.inverse().project_point3(ndc.extend(0.0)), vp.inverse().project_point3(ndc.extend(1.0)));
        let ground = a + (b - a) * ((0.03 - a.y) / (b.y - a.y));
        let shallow = vp.project_point3(ground).z;
        let shore = pond_frame(&gpu, &mut r2, foam, shallow, fine);
        let mut none = foam;
        none.water = [0.0; 4];
        assert_eq!(pond_frame(&gpu, &mut r2, none, shallow, fine), [0, 0, 0], "Water and Reflections off");
        // Foam, lit by the ambient light and the sun's colour.
        assert!(shore[0] > 40 && shore[0] >= shore[2], "foam at the shore: {shore:?}");
    }

    /// The water's highlight never flashes (photosensitive epilepsy): reflect.wgsl's glint, run here on the CPU from
    /// the shader's own tables and constants (`calm` and the footprint retyped), over a stretch of water under the sun
    /// path at 75 frames a second: the camera standing, running and on a chocobo (5 and 10 units a second, along x and
    /// z, 1.5 to 6 units up) and turning (1.6 and 3 radians a second); the water dark, middling and bright, the
    /// highlight added in gamma or in linear. Counted per pixel as WCAG 2.3.1's general flash (a pair of opposing
    /// changes of 10% of luminance, the darker under 0.8): at most once a second anywhere. Before this, standing: 7.8.
    /// The reflection's ripples are as slow.
    #[test]
    fn glint_is_slow_and_soft() {
        use std::f32::consts::TAU;
        let wgsl = WGSL;
        let consts = |name: &str| -> Vec<f32> {
            let at = wgsl.find(&format!("const {name}:")).unwrap_or_else(|| panic!("{name}"));
            let line = &wgsl[at..at + wgsl[at..].find(';').unwrap()];
            line[line.find('=').unwrap() + 1..]
                .split(['(', ')', ','])
                .filter_map(|x| x.trim().parse::<f32>().ok())
                .collect()
        };
        let table = |name: &str| -> Vec<[f32; 4]> {
            let body = &wgsl[wgsl.find(&format!("// {name}")).unwrap()..wgsl.find(&format!("// END {name}")).unwrap()];
            body.lines()
                .filter_map(|l| l.trim().strip_prefix("vec4<f32>("))
                .map(|l| {
                    let v: Vec<f32> = l.split([',', ')']).filter_map(|x| x.trim().parse().ok()).collect();
                    [v[0], v[1], v[2], v[3]]
                })
                .collect()
        };
        let (glints, ripples) = (table("GLINT_WAVES"), table("RIPPLE_WAVES"));
        assert_eq!((glints.len(), ripples.len()), (4, 4));
        for w in glints.iter().chain(&ripples) {
            assert!(w[3] / TAU <= 0.3, "a ripple passes a point too often: {w:?}");
        }
        let (highlight, cap, slope) = (consts("HIGHLIGHT")[0], consts("GLINT_MAX")[0], consts("GLINT_SLOPE")[0]);
        let (fine, hz) = (consts("RIPPLE_FINE"), consts("RIPPLE_HZ"));
        let smooth = |a: f32, b: f32, x: f32| {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let proj11 = 1.0 / 0.5f32.tan();
        // reflect.wgsl calm, glint_normal and glint, at 1080 lines.
        let glint = |eye: Vec3, sun: Vec3, p: Vec3, t: f32, motion: [f32; 2]| -> f32 {
            let to_p = p - eye;
            let dist = to_p.length();
            let v = to_p / dist;
            let foot = dist * 2.0 / (proj11 * 1080.0) / v.y.max(0.05);
            let mut g = glam::Vec2::ZERO;
            for w in &glints {
                let calm = (1.0 - smooth(fine[0], fine[1], foot * w[2] / TAU))
                    * (1.0
                        - smooth(hz[0], hz[1], (w[3] + w[2] * (motion[0] + motion[1] * dist) / v.y.max(0.05)) / TAU));
                let ph = (w[0] * p.x + w[1] * p.z) * w[2] + t * w[3];
                g += glam::Vec2::new(w[0], w[1]) * (ph.cos() * slope * calm);
            }
            let n = Vec3::new(g.x, -1.0, g.y).normalize();
            let h = (sun - v).normalize();
            let shine = 220.0 + (60.0 - 220.0) * (dist / 150.0).clamp(0.0, 1.0);
            (highlight * n.dot(h).max(0.0).powf(shine)).min(cap)
        };
        // (speed, direction x / z, height, turn, pitch: radians a second, the camera nodding as a sine).
        let cases = [
            (0.0, [1.0, 0.0], 3.0, 0.0, 0.0),
            (5.0, [1.0, 0.0], 3.0, 0.0, 0.0),
            (5.0, [0.0, 1.0], 1.5, 0.0, 0.0),
            (10.0, [1.0, 0.0], 6.0, 0.0, 0.0),
            (10.0, [0.0, 1.0], 3.0, 0.0, 0.0),
            (0.0, [1.0, 0.0], 3.0, 1.6, 0.0),
            (0.0, [1.0, 0.0], 3.0, 3.0, 0.0),
            (0.0, [1.0, 0.0], 3.0, 0.0, 0.4),
        ];
        let (fps, secs) = (75.0f32, 6.0f32);
        let frames = (fps * secs) as usize;
        let mut brightest = 0.0f32;
        for (speed, dir, height, turn, pitch) in cases {
            let mut worst = (0.0f32, 0.0f32, false, Vec3::ZERO);
            for zi in 0..60 {
                for xi in 0..12 {
                    // A pixel's ray, fixed on screen while the camera moves and turns; the sun 20 units out on the path.
                    let local = Vec3::new(-6.0 + xi as f32, height, 4.0 + zi as f32);
                    let mut light = Vec::with_capacity(frames);
                    for k in 0..frames {
                        let t = k as f32 / fps;
                        // Nodding 0.2 radians each way at `pitch` radians a second at most.
                        let nod = if pitch > 0.0 { 0.2 * (pitch / 0.2 * t).sin() } else { 0.0 };
                        let rot = glam::Quat::from_rotation_y(-turn * t) * glam::Quat::from_rotation_x(nod);
                        let eye = Vec3::new(dir[0], 0.0, dir[1]) * speed * t + Vec3::new(0.0, -height, 0.0);
                        let sun_ray = Vec3::new(0.0, height, 20.0).normalize();
                        let sun = rot * Vec3::new(sun_ray.x, -sun_ray.y, sun_ray.z);
                        let ray = rot * local.normalize();
                        if ray.y <= 0.02 {
                            light.push(0.0);
                            continue;
                        }
                        let p = eye + ray * (height / ray.y);
                        let s = glint(eye, sun, p, t, [speed, turn.max(pitch)]);
                        brightest = brightest.max(s);
                        light.push(s);
                    }
                    for base in [0.2f32, 0.5, 0.8] {
                        for linear in [false, true] {
                            let lum = |s: f32| if linear { base.powf(2.2) + s } else { (base + s).min(1.0).powf(2.2) };
                            let (mut lo, mut hi, mut dir, mut changes) = (lum(light[0]), lum(light[0]), 0i32, 0u32);
                            for &s in &light[1..] {
                                let l = lum(s);
                                lo = lo.min(l);
                                hi = hi.max(l);
                                // A change counts once the light has moved 0.1 from its last extreme the other way.
                                if dir >= 0 && hi - l >= 0.1 && l < 0.8 {
                                    (changes, dir, lo) = (changes + 1, -1, l);
                                } else if dir <= 0 && l - lo >= 0.1 && lo < 0.8 {
                                    (changes, dir, hi) = (changes + 1, 1, l);
                                }
                                if dir < 0 {
                                    hi = l;
                                } else if dir > 0 {
                                    lo = l;
                                }
                            }
                            let rate = changes as f32 / 2.0 / secs;
                            if rate > worst.0 {
                                worst = (rate, base, linear, local);
                            }
                        }
                    }
                }
            }
            assert!(
                worst.0 <= 1.0,
                "{} flashes a second (water {}, linear {}, pixel {:?}) moving {speed} along {dir:?}, {height} up, \
                 turning {turn}, nodding {pitch}",
                worst.0,
                worst.1,
                worst.2,
                worst.3
            );
        }
        assert!(brightest <= cap + 1e-6, "{brightest}");
        assert!(brightest > 0.05, "the sun path still shows: {brightest}");
    }

    /// The camera's motion counts at once and settles back.
    #[test]
    fn motion_jumps_and_settles() {
        let m = motion_after([0.0; 2], 8.0, 2.0, 1.0 / 60.0);
        assert_eq!(m, [8.0, 2.0]);
        // A cut counts as fast, not as a teleport's speed.
        assert_eq!(motion_after([0.0; 2], 40_000.0, 300.0, 1.0 / 60.0), MOTION_MAX);
        let mut m = m;
        for _ in 0..60 {
            m = motion_after(m, 0.0, 0.0, 1.0 / 60.0);
        }
        assert!(m[0] < 8.0 * 0.1 && m[0] > 0.0, "{m:?}");
    }

    /// The effect meshes' water takes off the bias the effects drew their depth with (render/effects.rs PROJ_BIAS).
    #[test]
    fn proj_bias_matches_the_effects() {
        let want = format!("const PROJ_BIAS: f32 = {:?};", crate::render::effects::PROJ_BIAS);
        assert!(WGSL.contains(&want), "reflect.wgsl must say {want}");
        assert!(include_str!("effects.wgsl").contains(&want), "effects.wgsl must say {want}");
    }

    /// The effect meshes' water reads the effects' per-element output with the effects' own stride.
    #[test]
    fn out_words_match_the_effects() {
        let want = format!("const OUT_WORDS: u32 = {}u;", crate::fx::elem::OUT_WORDS);
        assert!(WGSL.contains(&want), "reflect.wgsl must say {want}");
    }

    #[test]
    fn faces_up_through_the_placement() {
        let up = [[0.0, -1.0, 0.0]; 3];
        assert!(faces_up(&Mat4::IDENTITY, up));
        assert!(!faces_up(&Mat4::IDENTITY, [[0.0, 1.0, 0.0]; 3]));
        // A placement turned over: its "up" normals now point down.
        assert!(!faces_up(&Mat4::from_rotation_x(std::f32::consts::PI), up));
    }

    /// A pond with a wall of scenery standing across the view far off (constant depth), seen low over the water on a
    /// large screen, where the march's steps are long: every water pixel near the wall's foot reflects the wall (the
    /// copy is red), none takes the sky (blue). Judged at the step, the steps landing far behind the wall missed it, and
    /// its reflection was rows of dots with the sky between.
    #[test]
    fn gpu_far_wall_reflects_whole_not_in_dots() {
        let Ok(gpu) = Gpu::headless() else { return };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let n = 256u32;
        let cam = crate::render::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::new(0.0, -2.0, -40.0),
            target: Vec3::new(0.0, -1.0, 0.0),
            up: Vec3::NEG_Y,
            fov_y: 0.8,
        };
        let pond = [Vec3::new(-500.0, 0.0, -500.0), Vec3::new(500.0, 0.0, -500.0), Vec3::new(0.0, 0.0, 500.0)];
        let water = WaterSurface::from_faces(vec![face(pond, SEE_THROUGH)]);
        let mut r = Reflections::new(&gpu, format, std::sync::Arc::new(water), Default::default(), Default::default());
        let vp = cam.view_proj(1.0);
        // The wall: everything 30 units in front of the eye.
        let wall = vp.project_point3(cam.eye + (cam.target - cam.eye).normalize() * 30.0).z;
        let params = params(&cam, [0.0, 0.0, 1.0, 1.0]);
        let tex = |clear: wgpu::Color, enc: &mut wgpu::CommandEncoder| {
            let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let v = t.create_view(&Default::default());
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &v,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            (t, v)
        };
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let (target, view) = tex(wgpu::Color::BLACK, &mut enc);
        let (red, _) = tex(wgpu::Color::RED, &mut enc);
        let depth = crate::render::depth_view(&gpu.device, n, n);
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(wall), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        r.draw(&gpu, &mut enc, &view, Some(&red), &depth, params, true, None);
        gpu.queue.submit([enc.finish()]);
        let px = read(&gpu, &target, n, n);
        // The water's top rows on screen (from the wall's foot), whose reflected rays meet the wall on screen; not near
        // the screen's sides, where a reflection fades to the sky by design.
        let top = (0..n).find(|&y| px[((y * n + n / 2) * 4) as usize..][..3] != [0, 0, 0]).expect("water drawn");
        let (mut wall_px, mut other) = (0, 0);
        for y in top..top + 24 {
            for x in n / 8..n - n / 8 {
                let at = ((y * n + x) * 4) as usize;
                if px[at] > 0 && px[at + 2] == 0 {
                    wall_px += 1;
                } else {
                    other += 1;
                }
            }
        }
        assert_eq!(other, 0, "the wall's reflection: {wall_px} pixels, the sky or nothing between: {other}");
    }

    /// An effect water sheet in front of a wall: its reflection marches the depth from before the effects drew, not the
    /// depth as it is when the sheet's turn comes. Only the first holds the wall here (the copy is green, the sky blue).
    #[test]
    fn gpu_fx_water_marches_the_depth_before_the_effects() {
        let Ok(gpu) = Gpu::headless() else { return };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let Ok(eg) = crate::render::effects::EffectsGpu::new(&gpu, format) else { return };
        let n = 32u32;
        let cam = crate::render::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::new(0.0, -1.6, -6.0),
            target: Vec3::new(0.0, -1.0, 0.0),
            up: Vec3::NEG_Y,
            fov_y: 0.9,
        };
        let sea = Level { y: 0.0, exact: true, lo: [-50.0; 2], hi: [50.0; 2], faces: 1 };
        let mut r =
            Reflections::new(&gpu, format, Default::default(), std::sync::Arc::new(vec![sea]), Default::default());
        let params = params(&cam, [0.0, 0.0, 1.0, 1.0]);
        // Everything 5 units in front of the eye.
        let wall = cam.view_proj(1.0).project_point3(cam.eye + (cam.target - cam.eye).normalize() * 5.0).z;
        // The sheet: element 0, placed by the view alone, white and visible, at alpha `a`.
        let v = |x: f32, z: f32, a: u8| crate::fx::lib::MeshVertex {
            pos: [x, 0.0, z],
            normal: [0.0, -1.0, 0.0],
            rgba: [255, 255, 255, a],
            uv: [0.0; 2],
        };
        let mut out = [0.0f32; 48];
        out[..16].copy_from_slice(&cam.view().to_cols_array());
        out[16..20].fill(1.0);
        out[23] = 1.0;
        let buffer = |bytes: &[u8], usage| {
            use wgpu::util::DeviceExt;
            gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytes, usage })
        };
        let outs = buffer(bytemuck::cast_slice(&out), wgpu::BufferUsages::STORAGE);
        let mesh = |a: u8| {
            let tri = [v(-50.0, -50.0, a), v(50.0, -50.0, a), v(0.0, 50.0, a)];
            buffer(bytemuck::cast_slice(&tri), wgpu::BufferUsages::VERTEX)
        };
        let texture = |size: u32, usage| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let white = texture(1, wgpu::TextureUsages::TEXTURE_BINDING);
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: None };
        gpu.queue.write_texture(white.as_image_copy(), &[255; 4], layout, white.size());
        let sampler = gpu.device.create_sampler(&Default::default());
        let tex_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: eg.tex_layout(),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&white.create_view(&Default::default())),
                },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        // A frame: the depth before the effects and at the sheet's turn, the sheet's alpha, its pipeline.
        let drawn = |r: &mut Reflections, params: Params, before: f32, live: f32, alpha: u8, opaque: usize| {
            let mesh = mesh(alpha);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            let depth = crate::render::depth_view(&gpu.device, n, n);
            let color = texture(n, wgpu::TextureUsages::RENDER_ATTACHMENT);
            let copy = texture(n, wgpu::TextureUsages::RENDER_ATTACHMENT);
            let (view, copy_view) = (color.create_view(&Default::default()), copy.create_view(&Default::default()));
            let clear = |enc: &mut wgpu::CommandEncoder, d: f32| {
                let target = |view, c| {
                    Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(c), store: wgpu::StoreOp::Store },
                    })
                };
                enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[target(&view, wgpu::Color::BLACK), target(&copy_view, wgpu::Color::GREEN)],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(d), store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            };
            clear(&mut enc, before);
            r.draw(&gpu, &mut enc, &view, Some(&copy), &depth, params, true, None);
            // The effects' turn: the depth is another by now.
            clear(&mut enc, live);
            let w = r.fx_water(&gpu, eg.tex_layout(), &outs, &depth).expect("pipelines");
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&w.pipes[opaque]);
                pass.set_bind_group(0, &w.group, &[]);
                pass.set_bind_group(1, &tex_group, &[]);
                pass.set_vertex_buffer(0, mesh.slice(..));
                pass.draw(0..3, 0..1);
            }
            gpu.queue.submit([enc.finish()]);
            let px = read(&gpu, &color, n, n);
            let at = ((n - 3) * n + n / 2) as usize * 4;
            [px[at], px[at + 1], px[at + 2]]
        };
        let mut frame = |before, live, alpha, opaque| drawn(&mut r, params, before, live, alpha, opaque);
        let held = frame(wall, 1.0, 255, 1);
        assert!(held[1] > 4 && held[2] == 0, "the wall, held before the effects: {held:?}");
        let sky = frame(1.0, 1.0, 255, 1);
        assert!(sky[1] == 0 && sky[2] > 4, "nothing then: the sky: {sky:?}");
        // A blended sheet on one that wrote its depth (where the pixel meets the surface) takes the look by its share.
        let ndc = glam::Vec2::new(1.0 / n as f32, -1.0 + 5.0 / n as f32);
        let inv = cam.view_proj(1.0).inverse();
        let (a, b) = (inv.project_point3(ndc.extend(0.0)), inv.project_point3(ndc.extend(1.0)));
        let on = a + (b - a) * ((0.0 - a.y) / (b.y - a.y));
        let at = cam.view_proj(1.0).project_point3(on).z;
        let whole = frame(1.0, at, 64, 0);
        let share = frame(1.0, at, 16, 0);
        assert!(whole[2].abs_diff(sky[2]) < 3, "a share of 1: {whole:?} {sky:?}");
        assert!(share[2] > 0 && share[2] * 3 < whole[2], "a quarter: {share:?} of {whole:?}");
        // Something an effect drew well under the surface is no sheet it lies on: the shore fade for that depth.
        let under = cam.view_proj(1.0).project_point3(a + (b - a) * ((0.5 - a.y) / (b.y - a.y))).z;
        let apart = frame(1.0, under, 64, 0);
        assert!(apart[2] > 0 && apart[2] * 3 < whole[2] * 2, "half: {apart:?} of {whole:?}");
        // The same depth there before the effects (a bank at the surface): no look.
        assert_eq!(frame(at, at, 64, 0), [0, 0, 0]);
        // Water alone, on the zone's sea: the far sea takes the sky where the fog covers it, not in thick fog.
        let horizon = |open: Option<(f32, f32)>, fog_end: f32| {
            let field = crate::render::shore::ShoreField {
                size: [1, 1],
                cell: 1.0,
                texels: vec![[255; 2]],
                open,
                ..Default::default()
            };
            let mut r = Reflections::new(
                &gpu,
                format,
                Default::default(),
                std::sync::Arc::new(vec![sea]),
                std::sync::Arc::new(field.into()),
            );
            (r.surface, r.reflect) = (true, false);
            let mut p = params;
            p.water = [1.0, 0.0, 0.0, 0.0];
            (p.fog[0], p.fog[1]) = (-10000.0, fog_end);
            drawn(&mut r, p, 1.0, 1.0, 255, 1)
        };
        let far = horizon(Some((0.0, 100.0)), 300.0);
        assert!(far[2] > 150 && far[1] == 0, "the sky on the far sea: {far:?}");
        // A sea within SEA_TOL of its collision height; another water's height; a lake; thick fog.
        assert_eq!(horizon(Some((2.5, 100.0)), 300.0), far);
        for (open, fog_end) in
            [(Some((4.0, 100.0)), 300.0), (Some((0.0, 10.0)), 300.0), (None, 300.0), (Some((0.0, 100.0)), 99.0)]
        {
            assert_eq!(horizon(open, fog_end)[2], 0, "{open:?} {fog_end}");
        }
    }

    #[test]
    fn planes_under_feet_and_the_mirror() {
        let water = WaterSurface::from_faces(vec![face(flat(0.0, 2.0), SEE_THROUGH)]);
        let g = PlaneGrid::build(&water, &[]);
        // Standing at y 0: the water 2 below.
        assert_eq!(g.under(Vec3::new(0.2, 0.0, 0.2)), Some(2.0));
        // Far above it (y grows downward), or away from it: none.
        assert_eq!(g.under(Vec3::new(0.2, -10.0, 0.2)), None);
        assert_eq!(g.under(Vec3::new(40.0, 0.0, 0.2)), None);
        // In the face's cell but outside the triangle (a dry bank by a diagonal shore): none.
        assert_eq!(g.under(Vec3::new(0.9, 0.0, 0.9)), None);
        // A sloped face: the height under the feet, not the corners' mean.
        let slope = WaterSurface::from_faces(vec![face(
            [Vec3::new(0.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.0), Vec3::new(0.0, 2.0, 4.0)],
            SEE_THROUGH,
        )]);
        let g = PlaneGrid::build(&slope, &[]);
        let h = g.under(Vec3::new(1.0, 0.0, 0.5)).unwrap();
        assert!((h - 0.25).abs() < 1e-5, "{h}");
        // Over effect water (no faces): an exact level whose box holds the feet, within reach; not a bed level.
        let sea = Level { y: 20.0, exact: true, lo: [0.0, 0.0], hi: [100.0, 100.0], faces: 1 };
        let bed = Level { y: 10.0, exact: false, ..sea };
        let g = PlaneGrid::build(&Default::default(), &[sea, bed]);
        assert_eq!(g.under(Vec3::new(50.0, 19.5, 50.0)), Some(20.0));
        assert_eq!(g.under(Vec3::new(50.0, 10.0, 50.0)), None);
        assert_eq!(g.under(Vec3::new(150.0, 19.5, 50.0)), None);
        // The mirror in y = 1 takes a point 1 above the plane (y 0) to 1 below it (y 2), x and z kept.
        assert!(mirror(1.0).transform_point3(Vec3::new(3.0, 0.0, -4.0)).abs_diff_eq(Vec3::new(3.0, 2.0, -4.0), 1e-6));
    }

    /// Water's High: water on the plane the whole scene is mirrored in takes that layer (here green), with Reflections
    /// off too; without the scene flag the layer is characters only, which Reflections off leaves out.
    #[test]
    fn gpu_scene_mirror_on_the_water() {
        let Ok(gpu) = Gpu::headless() else { return };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let n = 32u32;
        let cam = crate::render::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::new(0.0, -1.6, -6.0),
            target: Vec3::new(0.0, -1.0, 0.0),
            up: Vec3::NEG_Y,
            fov_y: 0.9,
        };
        let corners = [Vec3::new(-50.0, 0.0, -50.0), Vec3::new(50.0, 0.0, -50.0), Vec3::new(0.0, 0.0, 50.0)];
        let water = std::sync::Arc::new(WaterSurface::from_faces(vec![face(corners, OPAQUE)]));
        let shot = |scene: bool| {
            let mut r = Reflections::new(&gpu, format, water.clone(), Default::default(), Default::default());
            let mut p = params(&cam, [0.0, 0.0, 1.0, 1.0]);
            p.water = [0.0; 4];
            p.scene = [scene as u32 as f32, 1.0, 0.0, 0.0];
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = target.create_view(&Default::default());
            let depth = crate::render::depth_view(&gpu.device, n, n);
            let green = r.layer(&gpu, [n, n], format).0[0].clone();
            for (v, c) in [(&view, wgpu::Color::BLACK), (&green, wgpu::Color::GREEN)] {
                enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: v,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(c), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            }
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            r.draw(&gpu, &mut enc, &view, None, &depth, p, true, Some([0.0, NO_PLANE, NO_PLANE, NO_PLANE]));
            gpu.queue.submit([enc.finish()]);
            let px = read(&gpu, &target, n, n);
            let at = ((n - 3) * n + n / 2) as usize * 4;
            [px[at], px[at + 1], px[at + 2]]
        };
        let whole = shot(true);
        assert!(whole[1] > 10 && whole[0] == 0 && whole[2] == 0, "the mirrored scene: {whole:?}");
        assert_eq!(shot(false), [0, 0, 0], "characters only, Reflections off");
    }

    /// The water faces of some zones and the time to find them (by hand: `cargo test --release water_census --
    /// --ignored --nocapture`).
    /// Per zone: its water levels and the scenery textures with upward faces on one (`cargo test --release
    /// level_census -- --ignored --nocapture`; FFXI_ZONES=a,b,.. for others).
    /// The effect-water pipelines build against the effects' own texture layout and output buffer (both backends'
    /// shader translation), and only in a zone with a water level.
    #[test]
    fn gpu_fx_water_pipelines() {
        let Ok(gpu) = Gpu::headless() else { return };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        // A GPU short of what the effects need has no effect water either.
        let Ok(eg) = crate::render::effects::EffectsGpu::new(&gpu, format) else { return };
        let depth = crate::render::depth_view(&gpu.device, 8, 8);
        let mut none = Reflections::new(&gpu, format, Default::default(), Default::default(), Default::default());
        assert!(none.fx_water(&gpu, eg.tex_layout(), eg.outs(), &depth).is_none());
        let sea = Level { y: 20.0, exact: true, lo: [0.0; 2], hi: [1.0; 2], faces: 1 };
        let mut r =
            Reflections::new(&gpu, format, Default::default(), std::sync::Arc::new(vec![sea]), Default::default());
        let w = r.fx_water(&gpu, eg.tex_layout(), eg.outs(), &depth).expect("pipelines");
        assert!(w.near_level(25.0) && !w.near_level(40.0));
        // The march's depth from before the effects: taken with the frame copy, kept for its size.
        let cam = crate::render::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::new(0.0, 10.0, -20.0),
            target: Vec3::new(0.0, 20.0, 0.0),
            up: Vec3::NEG_Y,
            fov_y: 0.8,
        };
        let color = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: 8, height: 8, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = color.create_view(&Default::default());
        let draw = |r: &mut Reflections, depth: &wgpu::TextureView, reflect: bool| {
            r.reflect = reflect;
            r.surface = true;
            let mut p = params(&cam, [0.0, 0.0, 1.0, 1.0]);
            p.water = [1.0, reflect as u32 as f32, 0.0, 0.0];
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            r.draw(&gpu, &mut enc, &view, Some(&color), depth, p, true, None);
            gpu.queue.submit([enc.finish()]);
            r.before.as_ref().filter(|_| r.before_copied).map(|b| b.0.size())
        };
        assert_eq!(draw(&mut r, &depth, true), Some(color.size()));
        assert_eq!(draw(&mut r, &depth, false), Some(color.size()), "Water alone tells stacked sheets by it");
        let wide = crate::render::depth_view(&gpu.device, 16, 8);
        assert_eq!(draw(&mut r, &wide, true).map(|s| s.width), Some(16), "a new size");
        assert!(r.fx_water(&gpu, eg.tex_layout(), eg.outs(), &depth).is_some());
    }

    /// The sky clouds in the water (render/clouds.rs) flash nowhere (photosensitive epilepsy): the GPU's own frames of
    /// a pond under the camera, 75 a second for 6 seconds, its ripples moving, in fair weather, clouds, thunder and
    /// rain (Water's surface on, its rings falling) at the most amount and the fastest wind, by day and by night, the camera standing or turning (1.6 and 3 radians a
    /// second). Both ways the water shows the sky: the screen-space reflections' sky (every ray misses: no frame copy)
    /// and Water's High mirrored scene (its layer the clouds' sky alone). Counted as clouds.rs `no_pixel_flashes`
    /// does (WCAG 2.3.1's general flash: at most one a second on average and three in any second; turning, on blocks
    /// of about 10 degrees of view). The clouds must show: the frames differ from the same with none.
    #[test]
    fn gpu_sky_clouds_in_the_water_never_flash() {
        use super::super::clouds::{CloudFrame, Clouds, Sky, Want};
        use super::super::scenefx::test_util::{changes, luminance};
        let Ok(gpu) = Gpu::headless() else { return };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let n = 64u32;
        let pond = [Vec3::new(-500.0, 0.0, -500.0), Vec3::new(500.0, 0.0, -500.0), Vec3::new(0.0, 0.0, 500.0)];
        let water = std::sync::Arc::new(WaterSurface::from_faces(vec![face(pond, SEE_THROUGH)]));
        let clouds = Clouds::new(&gpu, format);
        let (fps, secs) = (75usize, 6usize);
        let frames = fps * secs;
        let row = (n * 4).div_ceil(256) * 256;
        let frame_bytes = u64::from(row * n);
        let stops = [0.0, 0.1, 0.2, 0.3, 0.5, 0.7, 0.85, 1.0];
        let day = (Vec3::new(0.55, 0.6, 0.85), Vec3::new(1.0, 0.95, 0.8));
        let night = (Vec3::new(0.08, 0.08, 0.16), Vec3::new(0.5, 0.55, 0.7));
        let want = Want { strength: 2, amount: 200, speed: 400, shadows: false };
        let mut failed = Vec::new();
        let mut shown = [0u32; 2];
        for mirror in [false, true] {
            for tag in ["suny", "clod", "thdr", "rain"] {
                for (sky_c, light) in [day, night] {
                    for turn in [0.0f32, 1.6, 3.0] {
                        let mut r =
                            Reflections::new(&gpu, format, water.clone(), Default::default(), Default::default());
                        r.surface = tag == "rain";
                        let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                            label: None,
                            size: frame_bytes * 2 * frames as u64,
                            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                            mapped_at_creation: false,
                        });
                        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
                            label: None,
                            size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format,
                            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                            view_formats: &[],
                        });
                        let view = target.create_view(&Default::default());
                        let depth = crate::render::depth_view(&gpu.device, n, n);
                        let mut s = Sky::default();
                        for _ in 0..fps * 4 {
                            s.step(tag, Some(102), want, 1.0 / fps as f32, true);
                        }
                        for f in 0..frames {
                            let t = f as f32 / fps as f32;
                            s.step(tag, Some(102), want, 1.0 / fps as f32, true);
                            let a = turn * t;
                            let cam = crate::render::Camera {
                                jitter: glam::Vec2::ZERO,
                                eye: Vec3::new(0.0, -12.0, 0.0),
                                target: Vec3::new(0.0, -12.0, 0.0) + Vec3::new(a.sin(), 0.45, a.cos()),
                                up: Vec3::NEG_Y,
                                fov_y: 0.8,
                            };
                            s.turn_step(cam.target - cam.eye);
                            let mut p = params(&cam, [0.0, 0.0, 0.0, 1.0]);
                            p.info = [1.0, 1.0, t, 0.0];
                            // In rain, Water's surface with its rings (they tilt the reflection too).
                            if tag == "rain" {
                                p.water = [1.0, 1.0, 1.0, t];
                            }
                            for k in 0..8 {
                                p.sky_colors[k] = sky_c.extend(1.0).to_array();
                                p.sky_stops[k / 4][k % 4] = stops[k];
                            }
                            let m = super::mirror(0.0);
                            let (vp, eye) = if mirror {
                                (cam.proj(1.0) * cam.view() * m, m.transform_point3(cam.eye))
                            } else {
                                (cam.view_proj(1.0), cam.eye)
                            };
                            let frame = CloudFrame {
                                view_proj: vp,
                                eye,
                                gamma: true,
                                sky: ([sky_c; 8], stops),
                                light_dir: Vec3::new(0.3, 1.0, 0.2).normalize(),
                                light,
                                moon: false,
                            };
                            for (k, on) in [true, false].into_iter().enumerate() {
                                let wc = if on { clouds.prepare_water(&gpu, Some(&frame), &s) } else { None };
                                assert_eq!(wc.is_some(), on);
                                let sky_on = wc.is_some();
                                r.set_clouds(wc);
                                let mut enc = gpu.device.create_command_encoder(&Default::default());
                                let mut p = p;
                                let mut heights = None;
                                if mirror {
                                    // The mirrored scene's layer: its dome (the clear colour here: the dome's one
                                    // colour), then the clouds' sky over it as ZoneRenderer::mirror_actors draws it.
                                    let (layers, ldepth) = r.layer(&gpu, [n, n], format);
                                    let (lv, ld) = (layers[0].clone(), ldepth.clone());
                                    let c = sky_c.as_dvec3();
                                    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                        label: None,
                                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                            view: &lv,
                                            depth_slice: None,
                                            resolve_target: None,
                                            ops: wgpu::Operations {
                                                load: wgpu::LoadOp::Clear(wgpu::Color {
                                                    r: c.x,
                                                    g: c.y,
                                                    b: c.z,
                                                    a: 1.0,
                                                }),
                                                store: wgpu::StoreOp::Store,
                                            },
                                        })],
                                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                            view: &ld,
                                            depth_ops: Some(wgpu::Operations {
                                                load: wgpu::LoadOp::Clear(1.0),
                                                store: wgpu::StoreOp::Discard,
                                            }),
                                            stencil_ops: None,
                                        }),
                                        timestamp_writes: None,
                                        occlusion_query_set: None,
                                        multiview_mask: None,
                                    });
                                    if sky_on {
                                        clouds.draw_water(&mut pass);
                                    }
                                    drop(pass);
                                    p.scene = [1.0, 1.0, 0.0, 0.0];
                                    heights = Some([0.0, NO_PLANE, NO_PLANE, NO_PLANE]);
                                }
                                enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                    label: None,
                                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                        view: &view,
                                        depth_slice: None,
                                        resolve_target: None,
                                        ops: wgpu::Operations {
                                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                            store: wgpu::StoreOp::Store,
                                        },
                                    })],
                                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                        view: &depth,
                                        depth_ops: Some(wgpu::Operations {
                                            load: wgpu::LoadOp::Clear(1.0),
                                            store: wgpu::StoreOp::Store,
                                        }),
                                        stencil_ops: None,
                                    }),
                                    timestamp_writes: None,
                                    occlusion_query_set: None,
                                    multiview_mask: None,
                                });
                                r.draw(&gpu, &mut enc, &view, None, &depth, p, true, heights);
                                enc.copy_texture_to_buffer(
                                    target.as_image_copy(),
                                    wgpu::TexelCopyBufferInfo {
                                        buffer: &buf,
                                        layout: wgpu::TexelCopyBufferLayout {
                                            offset: frame_bytes * (2 * f + k) as u64,
                                            bytes_per_row: Some(row),
                                            rows_per_image: Some(n),
                                        },
                                    },
                                    wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                                );
                                gpu.queue.submit([enc.finish()]);
                            }
                        }
                        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                        gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
                        let data = buf.slice(..).get_mapped_range().unwrap();
                        let at = |f: usize, k: usize, p: usize| -> [f32; 3] {
                            let (x, y) = (p % n as usize, p / n as usize);
                            let o = frame_bytes as usize * (2 * f + k) + y * row as usize + x * 4;
                            [0, 1, 2].map(|c| f32::from(data[o + c]) / 255.0)
                        };
                        // Standing, each pixel; turning, blocks of 14 x 14 pixels (about 10 degrees of view).
                        let b = if turn == 0.0 { 1usize } else { 14 };
                        let nb = n as usize / b;
                        let mut lum = vec![vec![0.0f32; frames]; nb * nb];
                        for p in 0..(n * n) as usize {
                            let (x, y) = (p % n as usize, p / n as usize);
                            if x / b >= nb || y / b >= nb {
                                continue;
                            }
                            for f in 0..frames {
                                let (with, without) = (at(f, 0, p), at(f, 1, p));
                                if (0..3).any(|c| (with[c] - without[c]).abs() > 3.0 / 255.0) {
                                    shown[mirror as usize] += 1;
                                }
                                lum[(y / b) * nb + x / b][f] += luminance(with) / (b * b) as f32;
                            }
                        }
                        let mut worst = (0.0f32, 0u32);
                        for l in &lum {
                            let rate = changes(l) as f32 / 2.0 / secs as f32;
                            let most = (0..secs)
                                .map(|s| changes(&l[s * fps..((s + 1) * fps + 1).min(frames)]))
                                .max()
                                .unwrap_or(0);
                            worst = (worst.0.max(rate), worst.1.max(most));
                        }
                        let case = format!("mirror {mirror} {tag} sky {sky_c} turning {turn}");
                        if std::env::var_os("FFXI_FLASH_REPORT").is_some() {
                            eprintln!("{case}: {} a second, {} changes in one second", worst.0, worst.1);
                        }
                        if worst.0 > 1.0 || worst.1 > 6 {
                            failed.push(format!("{case}: {} a second, {} in one second", worst.0, worst.1));
                        }
                    }
                }
            }
        }
        assert!(shown.iter().all(|&k| k > 1000), "the clouds show in the water: {shown:?}");
        assert!(failed.is_empty(), "{failed:#?}");
    }

    #[test]
    #[ignore]
    fn level_census() {
        use crate::dat::zone::{Keys, file_id, load_scene};
        let cfg = crate::config::Config::load();
        let Ok(index) = crate::dat::DatIndex::open(&cfg.ffxi_dir()) else { return };
        let Some(keys) =
            std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir())).ok().and_then(|b| Keys::from_ffximain(&b).ok())
        else {
            return;
        };
        let zones: Vec<u32> = std::env::var("FFXI_ZONES").map_or(
            vec![4, 26, 50, 102, 103, 104, 106, 115, 118, 230, 231, 232, 234, 236, 238, 240, 243, 245, 246, 248],
            |v| v.split(',').filter_map(|z| z.parse().ok()).collect(),
        );
        for zone in zones {
            let Ok(file) = index.read(file_id(zone)) else { continue };
            let Ok(scene) = load_scene(&keys, &file) else { continue };
            let Some(col) = &scene.collision else { continue };
            let t = std::time::Instant::now();
            let levels = water_levels(col);
            let lt = t.elapsed().as_secs_f64() * 1000.0;
            let desc: Vec<String> = levels
                .iter()
                .map(|l| {
                    format!(
                        "{}{:.2}x{} [{:.0},{:.0}..{:.0},{:.0}]",
                        if l.exact { "=" } else { "~" },
                        l.y,
                        l.faces,
                        l.lo[0],
                        l.lo[1],
                        l.hi[0],
                        l.hi[1]
                    )
                })
                .collect();
            println!("zone {zone}: {} levels ({lt:.1} ms): {}", levels.len(), desc.join(" "));
            let names: std::collections::HashSet<&str> = scene.meshes.iter().map(|m| m.name.as_str()).collect();
            let mut by_tex: std::collections::BTreeMap<String, (u32, u16, f32)> = Default::default();
            let mut water: std::collections::BTreeMap<String, u32> = Default::default();
            for p in scene.placements.iter().filter(|p| p.drawn()) {
                let [_, _, h] = p.lod_names(|n| names.contains(n));
                let Some(mesh) = scene.meshes.iter().find(|m| m.name == h) else { continue };
                let m = Mat4::from_cols_array_2d(&p.matrix());
                for model in &mesh.models {
                    let li =
                        if model.strip { crate::render::strip_to_list(&model.indices) } else { model.indices.clone() };
                    let tris: Vec<[Vec3; 3]> = li
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .filter(|t| t.iter().all(|&k| (k as usize) < model.vertices.len()))
                        .map(|t| t.map(|k| m.transform_point3(Vec3::from(model.vertices[k as usize].pos))))
                        .collect();
                    if is_water(&tris, &levels) {
                        *water.entry(format!("{} {}", mesh.name, model.texture)).or_default() += tris.len() as u32;
                    }
                    let idx =
                        if model.strip { crate::render::strip_to_list(&model.indices) } else { model.indices.clone() };
                    for tri in idx.as_chunks::<3>().0 {
                        let Some(v) = tri.iter().map(|&k| model.vertices.get(k as usize)).collect::<Option<Vec<_>>>()
                        else {
                            continue;
                        };
                        if !faces_up(&m, [v[0].normal, v[1].normal, v[2].normal]) {
                            continue;
                        }
                        let c = v.iter().map(|c| m.transform_point3(Vec3::from(c.pos))).sum::<Vec3>() / 3.0;
                        if let Some(l) = level_at(&levels, c, 4.0) {
                            let e = by_tex.entry(model.texture.clone()).or_insert((0, model.blending, 0.0));
                            e.0 += 1;
                            e.2 = c.y - l.y;
                        }
                    }
                }
            }
            for (tex, (n, blend, dy)) in by_tex.iter().filter(|e| e.1.0 >= 4) {
                let mean = scene.textures.iter().find(|t| &t.name == tex).map(|t| mean_rgba(t.rgba()));
                println!("    {tex:?} blend {blend:#06x}: {n} faces, last dy {dy:.2}, mean {mean:?}");
            }
            for (k, n) in &water {
                println!("    water: {k:?} {n} faces");
            }
        }
    }
}
