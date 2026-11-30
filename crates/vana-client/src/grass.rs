//! Grass placement (ours, not retail; the base of Enhanced Graphics' grass, which is not drawn yet): where extra
//! tufts grow on a zone's ground. Built on a loader thread from what the zone already holds, nothing else read.
//!
//! The ground is the drawn scenery's up-facing triangles, its blended layers laid over its solid ones as they are drawn
//! (the game paints most meadows as layers): a spot grows where the colour it comes out as is grass, so a dirt path
//! through a meadow stays bare. The collision then has its say: a spot whose floor is stone, metal, wood or water, is
//! under cover, or lies under another floor, grows nothing; a spot with no floor at all (the hills round a zone) keeps
//! what its picture says. In a few zones dry grass counts too (DRY).
//!
//! A tuft's place comes from a jittered grid fixed to the world, one candidate a cell, so the same spot grows the same
//! tuft however the square it is in was reached, and its rank (0..1) orders the tufts of any spot: a density of d keeps
//! the ranks under d, so raising it only adds. Work is a square at a time (`Field::square`): each triangle walks the
//! cells its own box covers and each candidate looks at one collision cell's faces, so the cost follows the ground's
//! area and nothing compares tufts or triangles with each other.

use crate::dat::collision::Collision;
use crate::dat::zone::{Texture, ZoneScene};
use glam::{Mat3, Mat4, Vec3};
use std::collections::HashMap;

/// A square's side in world units: what is built, kept and culled as one.
pub const SQUARE: f32 = 16.0;
/// Candidates along a square's side: 16 / 48 = 0.33 apart, 9 a square unit.
pub const CELLS: i32 = 48;
/// Candidates past the square's border, so a tuft near it sees what grows on the other side (`spread`).
const MARGIN: i32 = EDGE;
/// How far, in cells, a tuft looks for the edge of the grass.
const EDGE: i32 = 3;
/// Cells in `EDGE`'s ring that must grow too: fewer and the spot is a speck or a thread.
const MIN_SPREAD: u32 = 3;
/// The steepest ground that grows, as its normal's height (40 degrees).
const MIN_UP: f32 = 0.766;
/// Two candidates of a cell this close in height are one (layers of ground laid over each other).
const SAME: f32 = 0.5;
/// A blended layer this little under the solid ground still shows on it (laid on it, from other triangles).
const LAID: f32 = 0.05;
/// A collision floor this near the drawn ground, above or below, is its floor.
const FLOOR_NEAR: f32 = 1.5;
/// A collision floor this far over the ground covers it (a building's floor, a bridge).
const COVER: f32 = 3.0;
/// A triangle longer than this along x or z is no ground to grow on (a backdrop, or bad data): it is left out, so none
/// is listed under more squares than a zone has.
const MAX_SPAN: f32 = 1024.0;
/// The collision grid's cells (dat/collision.rs).
const CELL: f32 = 4.0;
/// A ground texture is kept as MAP x MAP colours (many are atlases of several tiles).
const MAP: u32 = 128;
/// Ground with no solid layer under it counts from this much of it showing.
const MIN_ALPHA: f32 = 0.5;

/// Which of a texture's colours are grass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colours {
    /// Green.
    #[default]
    Green,
    /// Green, and the yellow-olive of dry grass.
    Dry,
}

/// The zones whose grass is dry: green alone leaves their meadows in specks (looked over with grass-map).
const DRY: &[u32] = &[115, 116];

/// Which colours are grass in a zone.
pub fn colours_of(zone: u32) -> Colours {
    if DRY.contains(&zone) { Colours::Dry } else { Colours::Green }
}

/// A tuft's place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuft {
    pub pos: Vec3,
    /// The ground's normal there, up (y negative).
    pub normal: Vec3,
    /// 0..1: drawn at a density above it.
    pub rank: f32,
    /// 0..1: shorter toward the edge of the grass and up a slope.
    pub size: f32,
    /// The ground texture's colour there, and its baked vertex light (RGB, 0x80 neutral as the game's).
    pub ground: [u8; 3],
    pub light: [u8; 3],
    /// The ground's point lights (slot + 1 in the zone's table, 0 none) and its area's slot (0 the zone's), as
    /// render/mod.rs gives its placement.
    pub lights: [u8; 4],
    pub area: u8,
    /// Which plant it is (0..1 over the plants' shares; alike within a patch for half the tufts, so plants stand in
    /// drifts), and a draw of its own.
    pub pick: f32,
    pub own: f32,
}

/// A ground texture's small copy, RGBA (a solid layer's alpha is not coverage and is not read).
struct Picture(Vec<[u8; 4]>);

impl Picture {
    fn of(t: &Texture) -> Option<Self> {
        let (w, h) = (t.width as usize, t.height as usize);
        let px = t.pixels();
        if w == 0 || h == 0 || px.len() < w * h * 4 {
            return None;
        }
        let n = MAP as usize;
        let mut out = Vec::with_capacity(n * n);
        for y in 0..n {
            for x in 0..n {
                // The texels this one stands for, averaged (at least one).
                let (x0, y0) = (x * w / n, y * h / n);
                let (x1, y1) = (((x + 1) * w / n).max(x0 + 1), ((y + 1) * h / n).max(y0 + 1));
                let (mut sum, mut count) = ([0u32; 4], 0u32);
                for row in y0..y1 {
                    for p in px[(row * w + x0) * 4..(row * w + x1) * 4].as_chunks::<4>().0 {
                        for (s, &v) in sum.iter_mut().zip(p) {
                            *s += v as u32;
                        }
                        count += 1;
                    }
                }
                out.push(sum.map(|s| (s / count.max(1)) as u8));
            }
        }
        Some(Self(out))
    }

    fn at(&self, uv: [f32; 2]) -> [u8; 4] {
        let k = |v: f32| (((v - v.floor()) * MAP as f32) as usize).min(MAP as usize - 1);
        self.0[k(uv[1]) * MAP as usize + k(uv[0])]
    }
}

/// Whether a ground colour is grass.
pub fn is_grass(c: [u8; 3], colours: Colours) -> bool {
    let [r, g, b] = c.map(|v| v as f32);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    if hi < 10.0 {
        return false;
    }
    let (chroma, sat) = (hi - lo, (hi - lo) / hi);
    if chroma < 1.0 {
        return false;
    }
    let hue = 60.0
        * if hi == r {
            (g - b) / chroma
        } else if hi == g {
            2.0 + (b - r) / chroma
        } else {
            4.0 + (r - g) / chroma
        };
    match colours {
        Colours::Green => (58.0..=160.0).contains(&hue) && sat >= 0.15,
        Colours::Dry => (58.0..=160.0).contains(&hue) && sat >= 0.15 || (40.0..58.0).contains(&hue) && sat >= 0.33,
    }
}

/// A ground triangle in the world.
struct Tri {
    p: [Vec3; 3],
    uv: [[f32; 2]; 3],
    /// RGBA
    light: [[u8; 4]; 3],
    normal: [Vec3; 3],
    picture: u32,
    lights: [u8; 4],
    area: u8,
    /// A layer blended over the ground by its texture's and its vertices' alpha.
    blended: bool,
}

/// A zone's ground that can grow.
#[derive(Default)]
pub struct Field {
    colours: Colours,
    pictures: Vec<Picture>,
    tris: Vec<Tri>,
    /// The triangles over each square (grown by the margin), by its x / z.
    squares: HashMap<(i32, i32), Vec<u32>>,
    floors: Floors,
}

/// The collision's up-facing faces by cell, and whether each is open-air soil: 1 path, 2 grass or 3 sand (not 0 an
/// object's, 4 snow, 5 stone, 6 metal, 7 wood, 8 / 9 water) that the weather reaches.
#[derive(Default)]
struct Floors {
    faces: Vec<([Vec3; 3], bool)>,
    cells: HashMap<(i32, i32), Vec<u32>>,
}

/// A layer of ground at a candidate's place.
struct Layer {
    pos: Vec3,
    normal: Vec3,
    light: [u8; 3],
    lights: [u8; 4],
    area: u8,
    colour: [f32; 3],
    /// How much of a blended layer shows; none for a solid one.
    alpha: Option<f32>,
}

/// What layers at one place (highest first) come out as, and the one a tuft stands on: the highest solid one with the
/// blended ones on or over it drawn over it in turn; with no solid one, the blended ones where they show enough together.
fn compose(run: &[Layer]) -> Option<(&Layer, [u8; 3])> {
    let base = run.iter().find(|l| l.alpha.is_none());
    // Premultiplied, over nothing.
    let (mut colour, mut shown) = base.map_or(([0.0; 3], 0.0), |l| (l.colour, 1.0));
    for l in run.iter().rev() {
        let Some(a) = l.alpha else { continue };
        // y points down: one under the solid ground is hidden by it.
        if base.is_some_and(|b| l.pos.y - b.pos.y > LAID) {
            continue;
        }
        colour = std::array::from_fn(|k| l.colour[k] * a + colour[k] * (1.0 - a));
        shown = a + shown * (1.0 - a);
    }
    let alpha = |l: &Layer| l.alpha.unwrap_or(1.0);
    let top = base.or_else(|| run.iter().max_by(|a, b| alpha(a).total_cmp(&alpha(b))))?;
    (shown >= MIN_ALPHA).then(|| (top, colour.map(|v| (v / shown + 0.5) as u8)))
}

/// A candidate: its cell and the tuft it would be.
struct Spot {
    cell: (i32, i32),
    tuft: Tuft,
}

/// The triangle's box, if it is one to list (MAX_SPAN; not for a number that isn't one).
fn span(t: &[Vec3; 3]) -> Option<(Vec3, Vec3)> {
    let (lo, hi) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
    let ok = t.iter().all(|v| v.is_finite() && v.abs().max_element() < 1e5);
    (ok && hi.x - lo.x <= MAX_SPAN && hi.z - lo.z <= MAX_SPAN).then_some((lo, hi))
}

fn cell_range(lo: f32, hi: f32, side: f32) -> std::ops::RangeInclusive<i32> {
    (lo / side).floor() as i32..=(hi / side).floor() as i32
}

/// Barycentric weights of (x, z) in the triangle seen from above, if inside it.
pub fn inside(p: &[Vec3; 3], x: f32, z: f32) -> Option<[f32; 3]> {
    let (a, b, c) = (p[0], p[1], p[2]);
    let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
    if d.abs() < 1e-6 {
        return None;
    }
    let u = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
    let v = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
    let w = 1.0 - u - v;
    (u >= 0.0 && v >= 0.0 && w >= 0.0).then_some([u, v, w])
}

/// Four draws 0..1 for a cell.
fn draws(x: i32, z: i32) -> [f32; 4] {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (z as u32).wrapping_mul(0x85eb_ca77);
    std::array::from_fn(|_| {
        h = h.wrapping_add(0x9e37_79b9);
        let mut v = (h ^ (h >> 16)).wrapping_mul(0x21f0_aaad);
        v = (v ^ (v >> 15)).wrapping_mul(0x735a_2d97);
        ((v ^ (v >> 15)) >> 8) as f32 / (1u32 << 24) as f32
    })
}

/// The zone's area slots, in the order its scenery's are given (render::ZoneGeometry::area_keys).
fn area_keys(scene: &ZoneScene) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for p in scene.placements.iter().filter(|p| p.drawn() && p.area != 0) {
        if !out.contains(&p.area) && out.len() + 1 < crate::render::AREAS {
            out.push(p.area);
        }
    }
    out
}

/// A placement's light key as its slot + 1 in the zone's table (those that fit a byte); 0 none, nor for the keys the
/// scenery pass skips ('c', FUN_10175ac0).
fn light_slot(keys: &[u32], key: u32) -> u8 {
    let known = keys.iter().take(255).position(|&k| k == key);
    known.filter(|_| key != 0 && key as u8 != b'c').map_or(0, |i| i as u8 + 1)
}

/// A patch's side in cells (3 units), over which the tufts of one mind pick alike.
const PATCH: i32 = 9;

/// Which plant a cell's tuft is (0..1): for half of them its own draw `d`, else its patch's, the patches' edges torn.
fn pick(d: f32, own: f32, cell: (i32, i32)) -> f32 {
    if d < 0.5 {
        return 2.0 * d;
    }
    // The rest of `d` and `own` shift it, up to half a patch.
    let shift = |v: f32| ((v - v.floor() - 0.5) * PATCH as f32) as i32;
    let (x, z) = (cell.0 + shift(2.0 * d), cell.1 + shift(own * 16.0));
    draws(x.div_euclid(PATCH) ^ 0x51_7cc1, z.div_euclid(PATCH))[0]
}

/// Where a cell's candidate stands (x, z).
fn candidate(x: i32, z: i32) -> [f32; 2] {
    let (d, side) = (draws(x, z), SQUARE / CELLS as f32);
    [(x as f32 + d[0]) * side, (z as f32 + d[1]) * side]
}

impl Floors {
    fn build(c: &Collision) -> Self {
        let mut out = Self::default();
        for (i, t) in c.tris.iter().enumerate() {
            let Some((lo, hi)) = span(t) else { continue };
            let up = c.normals.get(i).is_some_and(|n| n.y < -0.2);
            if !up {
                continue;
            }
            let id = out.faces.len() as u32;
            // Object flag bit 2: under cover, where no weather falls (client/ground.rs `covered`).
            let covered = c.object.get(i).and_then(|&o| c.objects.get(o as usize)).is_some_and(|o| o.flags & 4 != 0);
            let soil = !covered && matches!(c.kinds.get(i), Some(1..=3));
            out.faces.push((*t, soil));
            for z in cell_range(lo.z, hi.z, CELL) {
                for x in cell_range(lo.x, hi.x, CELL) {
                    out.cells.entry((x, z)).or_default().push(id);
                }
            }
        }
        out
    }

    /// Whether the floors let `p` grow: the nearest is soil and none covers it. With floors over or under it but none
    /// near, it is a roof, a tree's boughs or under the ground.
    fn grows(&self, p: Vec3) -> bool {
        let Some(ids) = self.cells.get(&((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32)) else {
            return true;
        };
        let (mut any, mut near) = (false, None::<(f32, bool)>);
        for &i in ids {
            let (t, soil) = &self.faces[i as usize];
            let Some(w) = inside(t, p.x, p.z) else { continue };
            any = true;
            // y points down: `over` is how far the floor lies above the ground.
            let over = p.y - (t[0].y * w[0] + t[1].y * w[1] + t[2].y * w[2]);
            if over > FLOOR_NEAR && over <= COVER {
                return false;
            }
            if over.abs() <= FLOOR_NEAR && near.is_none_or(|n| over.abs() < n.0) {
                near = Some((over.abs(), *soil));
            }
        }
        near.map_or(!any, |(_, soil)| soil)
    }
}

impl Field {
    /// The zone's ground, linear in its drawn triangles (each listed under the squares its box touches).
    pub fn build(scene: &ZoneScene, colours: Colours) -> Self {
        let mut out = Self { colours, ..Self::default() };
        let textures: HashMap<&str, &Texture> = scene.textures.iter().map(|t| (t.name.as_str(), t)).collect();
        let meshes: HashMap<&str, &crate::dat::zone::Mmb> = scene.meshes.iter().map(|m| (m.name.as_str(), m)).collect();
        let mut pictures: HashMap<&str, Option<u32>> = HashMap::new();
        // Doors and lifts move, a voyage's world sails, a stand-in goes when its sub-area loads: none of them is ground.
        let areas = area_keys(scene);
        for p in scene.placements.iter().filter(|p| p.id == 0 && !p.world && p.link == 0) {
            let area = areas.iter().position(|&k| k == p.area).map_or(0, |i| i as u8 + 1);
            let lights = p.lights.map(|k| light_slot(&scene.light_keys, k));
            let high = &p.lod_names(|n| meshes.contains_key(n))[2];
            let Some(mesh) = meshes.get(high.as_ref()) else { continue };
            // `_` meshes are the alpha-tested ones, animated ones sway: plants.
            if mesh.animated || mesh.name.starts_with('_') {
                continue;
            }
            let m = Mat4::from_cols_array_2d(&p.matrix());
            let turn = Mat3::from_mat4(m).inverse().transpose();
            if !turn.is_finite() {
                continue;
            }
            for model in &mesh.models {
                let Some((name, texture)) = textures.get_key_value(model.texture.as_str()) else { continue };
                let slot = *pictures.entry(name).or_insert_with(|| {
                    let pic = Picture::of(texture)?;
                    out.pictures.push(pic);
                    Some(out.pictures.len() as u32 - 1)
                });
                let Some(picture) = slot else { continue };
                let step = if model.strip { 1 } else { 3 };
                for k in (0..model.indices.len().saturating_sub(2)).step_by(step) {
                    let ids = [0, 1, 2].map(|j| model.indices[k + j] as usize);
                    let Some(v) = ids.iter().map(|&i| model.vertices.get(i)).collect::<Option<Vec<_>>>() else {
                        continue;
                    };
                    let pos = [0, 1, 2].map(|j| m.transform_point3(Vec3::from(v[j].pos)));
                    // A ground lies level enough and its corners' normals face up (a ceiling's face down).
                    let face = (pos[1] - pos[0]).cross(pos[2] - pos[0]).normalize_or_zero();
                    let normal = [0, 1, 2].map(|j| (turn * Vec3::from(v[j].normal)).normalize_or_zero());
                    if face.y.abs() < MIN_UP || (normal[0] + normal[1] + normal[2]).y >= 0.0 {
                        continue;
                    }
                    out.push(Tri {
                        p: pos,
                        uv: [0, 1, 2].map(|j| v[j].uv),
                        // BGRA
                        light: [0, 1, 2].map(|j| {
                            let c = v[j].color.to_le_bytes();
                            [c[2], c[1], c[0], c[3]]
                        }),
                        normal,
                        picture,
                        lights,
                        area,
                        blended: model.blending & 0x8000 != 0,
                    });
                }
            }
        }
        if !out.tris.is_empty()
            && let Some(c) = &scene.collision
        {
            out.floors = Floors::build(c);
        }
        out
    }

    /// Scene `zone`'s field from the game's files (a whole scene is read, and dropped again).
    pub fn read(index: &crate::dat::DatIndex, zone: u32) -> anyhow::Result<Self> {
        use crate::dat::zone;
        let keys = zone::Keys::from_ffximain(&std::fs::read(crate::dat::ffximain(index.root()))?)?;
        let scene = zone::load_scene(&keys, &index.read(zone::file_id(zone))?)?;
        Ok(Self::build(&scene, colours_of(zone)))
    }

    fn push(&mut self, t: Tri) {
        let Some((lo, hi)) = span(&t.p) else { return };
        let m = Vec3::splat((MARGIN + 1) as f32 * SQUARE / CELLS as f32);
        let id = self.tris.len() as u32;
        for z in cell_range(lo.z - m.z, hi.z + m.z, SQUARE) {
            for x in cell_range(lo.x - m.x, hi.x + m.x, SQUARE) {
                self.squares.entry((x, z)).or_default().push(id);
            }
        }
        self.tris.push(t);
    }

    /// The squares that have ground (some may still grow nothing).
    pub fn squares(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.squares.keys().copied()
    }

    /// What the field holds (textures, triangles), for the log.
    pub fn size(&self) -> (usize, usize) {
        (self.pictures.len(), self.tris.len())
    }

    /// Square (sx, sz)'s tufts, lowest rank first (a density is a prefix of them).
    pub fn square(&self, sx: i32, sz: i32) -> Vec<Tuft> {
        let Some(ids) = self.squares.get(&(sx, sz)) else { return Vec::new() };
        let (x0, z0) = (sx * CELLS, sz * CELLS);
        let (cx, cz) = (x0 - MARGIN..x0 + CELLS + MARGIN, z0 - MARGIN..z0 + CELLS + MARGIN);
        let side = SQUARE / CELLS as f32;
        // What covers each cell's candidate, then what it all comes out as (nearly always one height a cell).
        let mut layers: HashMap<(i32, i32), Vec<Layer>> = HashMap::new();
        for &id in ids {
            let t = &self.tris[id as usize];
            let (lo, hi) = (t.p[0].min(t.p[1]).min(t.p[2]), t.p[0].max(t.p[1]).max(t.p[2]));
            // A cell's candidate lies inside the cell, so the triangle's own box names the cells to try.
            let (rx, rz) = (cell_range(lo.x, hi.x, side), cell_range(lo.z, hi.z, side));
            for z in (*rz.start()).max(cz.start)..=(*rz.end()).min(cz.end - 1) {
                for x in (*rx.start()).max(cx.start)..=(*rx.end()).min(cx.end - 1) {
                    let [px, pz] = candidate(x, z);
                    let Some(w) = inside(&t.p, px, pz) else { continue };
                    let mix = |f: &dyn Fn(usize) -> f32| f(0) * w[0] + f(1) * w[1] + f(2) * w[2];
                    let [r, g, b, a] =
                        self.pictures[t.picture as usize].at([mix(&|j| t.uv[j][0]), mix(&|j| t.uv[j][1])]);
                    let va = mix(&|j| t.light[j][3] as f32);
                    layers.entry((x, z)).or_default().push(Layer {
                        pos: Vec3::new(px, mix(&|j| t.p[j].y), pz),
                        normal: (t.normal[0] * w[0] + t.normal[1] * w[1] + t.normal[2] * w[2])
                            .normalize_or(Vec3::NEG_Y),
                        light: std::array::from_fn(|k| mix(&|j| t.light[j][k] as f32) as u8),
                        lights: t.lights,
                        area: t.area,
                        colour: [r, g, b].map(|v| v as f32),
                        alpha: t.blended.then(|| (a as f32 * va * 2.0 / (255.0 * 255.0)).min(1.0)),
                    });
                }
            }
        }
        let mut spots: Vec<Spot> = Vec::new();
        let mut by_cell: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (cell, mut here) in layers {
            // Highest first (y points down); a run of layers close in height is one ground.
            here.sort_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
            for run in here.chunk_by(|a, b| b.pos.y - a.pos.y < SAME) {
                let Some((top, ground)) = compose(run) else { continue };
                if !is_grass(ground, self.colours) || !self.floors.grows(top.pos) {
                    continue;
                }
                let d = draws(cell.0, cell.1);
                let (rank, own) = (d[2], draws(cell.1 ^ 0x2f_6e2b, cell.0)[0]);
                let slope = ((-top.normal.y - MIN_UP) / (0.94 - MIN_UP)).clamp(0.0, 1.0);
                let size = 0.4 + 0.6 * slope;
                let tuft = Tuft {
                    pos: top.pos,
                    normal: top.normal,
                    rank,
                    size,
                    ground,
                    light: top.light,
                    lights: top.lights,
                    area: top.area,
                    pick: pick(d[3], own, cell),
                    own,
                };
                by_cell.entry(cell).or_default().push(spots.len() as u32);
                spots.push(Spot { cell, tuft });
            }
        }
        let mut out: Vec<Tuft> = spots
            .iter()
            .filter(|s| (x0..x0 + CELLS).contains(&s.cell.0) && (z0..z0 + CELLS).contains(&s.cell.1))
            .filter_map(|s| {
                let spread = spread(s, &spots, &by_cell);
                let mut t = s.tuft;
                t.size *= (0.35 + 0.65 * (spread as f32 - 3.0) / 5.0).clamp(0.35, 1.0);
                (spread >= MIN_SPREAD).then_some(t)
            })
            .collect();
        out.sort_by(|a, b| a.rank.total_cmp(&b.rank).then(a.pos.y.total_cmp(&b.pos.y)));
        out
    }
}

/// How many of the 8 cells EDGE away grow too, on ground no steeper from here than a slope that grows.
fn spread(s: &Spot, spots: &[Spot], by_cell: &HashMap<(i32, i32), Vec<u32>>) -> u32 {
    const RING: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];
    let grows = |(dx, dz): (i32, i32)| {
        let at = (s.cell.0 + dx * EDGE, s.cell.1 + dz * EDGE);
        by_cell.get(&at).is_some_and(|v| {
            v.iter().any(|&i| {
                let d = spots[i as usize].tuft.pos - s.tuft.pos;
                d.y.abs() <= 0.9 * d.x.hypot(d.z) + 0.1
            })
        })
    };
    RING.iter().filter(|&&d| grows(d)).count() as u32
}

/// A flat green field over x / z 0..32 (the renderer's tests).
#[cfg(test)]
pub fn test_meadow() -> Field {
    tests::meadow_field()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dat::zone::{Mmb, Model, Placement, SwayCurves, Vertex};

    const GREEN: [u8; 3] = [70, 110, 50];
    const DIRT: [u8; 3] = [110, 85, 60];

    fn texture(name: &str, f: impl Fn(u32, u32) -> [u8; 4]) -> Texture {
        let rgba = (0..64 * 64).flat_map(|i| f(i % 64, i / 64)).collect();
        Texture::new(name.into(), 0, 64, 64, rgba)
    }

    fn plain(name: &str, [r, g, b]: [u8; 3]) -> Texture {
        texture(name, |_, _| [r, g, b, 0])
    }

    /// A quad over x / z 0..32 at height `y` of (x, z), one texture across it.
    fn quad(name: &str, texture: &str, blending: u16, alpha: u8, y: impl Fn(f32, f32) -> f32) -> Mmb {
        let corner = |x: f32, z: f32| Vertex {
            pos: [x, y(x, z), z],
            normal: [0.0, -1.0, 0.0],
            color: u32::from_le_bytes([0x80, 0x80, 0x80, alpha]),
            uv: [x / 32.0, z / 32.0],
            delta: [0.0; 3],
        };
        let vertices = vec![corner(0.0, 0.0), corner(32.0, 0.0), corner(0.0, 32.0), corner(32.0, 32.0)];
        let model =
            Model { texture: texture.into(), blending, vertices, indices: vec![0, 1, 2, 2, 1, 3], strip: false };
        Mmb { name: name.into(), min: [0.0; 3], max: [32.0; 3], models: vec![model], animated: false, mesh_type: 0 }
    }

    fn placement(name: &str) -> Placement {
        Placement {
            name: name.into(),
            translate: [0.0; 3],
            rotate: [0.0; 3],
            scale: [1.0; 3],
            lights: [0; 4],
            link: 0,
            area: 0,
            id: 0,
            lod: [0.0; 2],
            world: false,
            own_dist: None,
            normalize: false,
            deferred: false,
        }
    }

    fn scene(meshes: Vec<Mmb>, textures: Vec<Texture>, floors: &[(f32, u8, u32)]) -> ZoneScene {
        let mut c = Collision::empty((1, 1));
        for &(y, kind, flags) in floors {
            let object = c.objects.len() as u32;
            c.objects.push(crate::dat::collision::Object {
                flags,
                y_range: (f32::MIN, f32::MAX),
                area: 0,
                lights: [0; 4],
                link: 0,
                door: 0,
                vis: 0,
            });
            let v = |x, z| Vec3::new(x, y, z);
            for t in [[v(0., 0.), v(32., 0.), v(0., 32.)], [v(0., 32.), v(32., 0.), v(32., 32.)]] {
                c.tris.push(t);
                c.kinds.push(kind);
                c.normals.push(Vec3::NEG_Y);
                c.object.push(object);
            }
        }
        ZoneScene {
            regions: Vec::new(),
            collision: Some(c),
            placements: meshes.iter().map(|m| placement(&m.name)).collect(),
            meshes,
            textures,
            warnings: Vec::new(),
            light_keys: Vec::new(),
            paths: [None, None, None, None],
            camera_lists: HashMap::new(),
            list_base: 0,
            sway: SwayCurves::default(),
            bumps: Vec::new(),
            floors: Vec::new(),
        }
    }

    fn meadow(floors: &[(f32, u8, u32)]) -> Vec<Tuft> {
        let s = scene(vec![quad("g", "t", 0, 0x80, |_, _| 0.0)], vec![plain("t", GREEN)], floors);
        Field::build(&s, Colours::Green).square(0, 0)
    }

    pub fn meadow_field() -> Field {
        let s = scene(vec![quad("g", "t", 0, 0x80, |_, _| 0.0)], vec![plain("t", GREEN)], &[]);
        Field::build(&s, Colours::Green)
    }

    #[test]
    fn colours() {
        assert!(is_grass(GREEN, Colours::Green) && !is_grass(DIRT, Colours::Dry));
        let dry = [114, 108, 75];
        assert!(is_grass([110, 100, 60], Colours::Dry) && !is_grass([110, 100, 60], Colours::Green));
        assert!(is_grass(dry, Colours::Dry));
        assert!(![[128, 128, 128], [4, 6, 3], [60, 80, 200], [0, 0, 0]].iter().any(|&c| is_grass(c, Colours::Dry)));
    }

    /// A flat green square grows a tuft a cell: lowest rank first, the same each time, so a density is a prefix.
    #[test]
    fn meadow_grows_everywhere() {
        let t = meadow(&[(0.0, 2, 0)]);
        // All but the corner away from the quad's far side: cells whose candidate falls off the edge lose neighbours.
        assert!(t.len() > (CELLS * CELLS) as usize * 9 / 10, "{}", t.len());
        assert!(t.is_sorted_by(|a, b| a.rank <= b.rank));
        assert_eq!(t, meadow(&[(0.0, 2, 0)]));
        let half = t.iter().filter(|t| t.rank < 0.5).count() as f32 / t.len() as f32;
        assert!((half - 0.5).abs() < 0.05, "{half}");
        assert!(t.iter().all(|t| t.ground == GREEN && t.light == [0x80; 3] && t.normal == Vec3::NEG_Y));
        // Away from the quad's edge every tuft stands whole; along it they are shorter.
        assert!(t.iter().filter(|t| t.pos.x > 2.0 && t.pos.z > 2.0).all(|t| t.size == 1.0));
        assert!(t.iter().filter(|t| t.pos.x < 0.3).all(|t| t.size < 1.0));
    }

    /// The plants' picks fill 0..1 evenly, and tufts near each other pick alike more than far ones.
    #[test]
    fn picks() {
        let mut bins = [0u32; 4];
        let (mut near, mut all) = (0, 0);
        let at = |x: i32, z: i32| pick(draws(x, z)[3], draws(z, x)[0], (x, z));
        for z in 0..300 {
            for x in 0..300 {
                let p = at(x, z);
                assert!((0.0..1.0).contains(&p));
                bins[(p * 4.0) as usize] += 1;
                near += ((p - at(x + 1, z)).abs() < 0.01) as u32;
                all += ((p - at(x + 60, z)).abs() < 0.01) as u32;
            }
        }
        assert!(bins.iter().all(|&b| (b as f32 / 22500.0 - 1.0).abs() < 0.12), "{bins:?}");
        assert!(near > 3 * all, "{near} {all}");
    }

    /// Neighbouring squares share no place and leave no seam: a tuft by the border knows what grows past it.
    #[test]
    fn squares_meet() {
        let s = scene(vec![quad("g", "t", 0, 0x80, |_, _| 0.0)], vec![plain("t", GREEN)], &[(0.0, 2, 0)]);
        let f = Field::build(&s, Colours::Green);
        let (a, b) = (f.square(0, 0), f.square(1, 0));
        assert!(a.iter().all(|t| t.pos.x < SQUARE) && b.iter().all(|t| t.pos.x >= SQUARE));
        let border = |t: &&Tuft| (t.pos.x - SQUARE).abs() < 1.0 && t.pos.z > 2.0;
        assert!(a.iter().chain(&b).filter(border).all(|t| t.size == 1.0));
        assert!(f.square(5, 5).is_empty());
    }

    /// The floors' say: soil grows, stone and water don't, nor under cover, under a bridge or on a roof; with no floor
    /// the picture decides.
    #[test]
    fn floors_decide() {
        for kind in [1, 2, 3] {
            assert!(!meadow(&[(0.0, kind, 0)]).is_empty(), "{kind}");
        }
        for kind in [0, 4, 5, 6, 7, 8, 9] {
            assert!(meadow(&[(0.0, kind, 0)]).is_empty(), "{kind}");
        }
        assert!(meadow(&[(0.0, 2, 4)]).is_empty());
        // y points down: a floor 2.5 over it, then one 8 over it (a high bridge), then only one 8 under it.
        assert!(meadow(&[(0.0, 2, 0), (-2.5, 7, 0)]).is_empty());
        assert!(!meadow(&[(0.0, 2, 0), (-8.0, 7, 0)]).is_empty());
        assert!(meadow(&[(8.0, 2, 0)]).is_empty());
        assert!(!meadow(&[]).is_empty());
    }

    /// A dirt path in the picture stays bare, with the grass beside it shorter.
    #[test]
    fn path_stays_bare() {
        let t = texture("t", |x, _| {
            let [r, g, b] = if (12..20).contains(&x) { DIRT } else { GREEN };
            [r, g, b, 0]
        });
        let s = scene(vec![quad("g", "t", 0, 0x80, |_, _| 0.0)], vec![t], &[(0.0, 2, 0)]);
        let t = Field::build(&s, Colours::Green).square(0, 0);
        // 32 units to the 64 texels: dirt over x 6..10.
        assert!(!t.is_empty() && t.iter().all(|t| !(6.05..9.95).contains(&t.pos.x)));
        assert!(t.iter().filter(|t| (5.5..6.0).contains(&t.pos.x)).all(|t| t.size < 1.0));
    }

    /// A blended layer over solid ground: where it shows, its colour; where its vertices hide it, the ground's.
    #[test]
    fn layers_compose() {
        let tex = || vec![plain("dirt", DIRT), texture("grass", |_, _| [GREEN[0], GREEN[1], GREEN[2], 255])];
        let grow = |alpha| {
            let m = vec![quad("a", "dirt", 0, 0x80, |_, _| 0.0), quad("b", "grass", 0x8000, alpha, |_, _| -0.01)];
            Field::build(&scene(m, tex(), &[(0.0, 2, 0)]), Colours::Green).square(0, 0).len()
        };
        assert!(grow(0x80) > 1500);
        assert_eq!(grow(0), 0);
        // Alone, the layer counts from half showing.
        let alone = |alpha| {
            let m = vec![quad("b", "grass", 0x8000, alpha, |_, _| 0.0)];
            Field::build(&scene(m, tex(), &[(0.0, 2, 0)]), Colours::Green).square(0, 0).len()
        };
        assert!(alone(0x60) > 1500);
        assert_eq!(alone(0x20), 0);
        // A layer under the solid ground is hidden by it, whichever is the grass; one just under it is laid on it.
        let pair = |base: &str, over: &str, y: f32| {
            let m = vec![quad("a", base, 0, 0x80, |_, _| 0.0), quad("b", over, 0x8000, 0x80, move |_, _| y)];
            let t = vec![texture("dirt", |_, _| [DIRT[0], DIRT[1], DIRT[2], 255]), tex().remove(1)];
            Field::build(&scene(m, t, &[(0.0, 2, 0)]), Colours::Green).square(0, 0).len()
        };
        assert_eq!(pair("dirt", "grass", 0.4), 0);
        assert!(pair("grass", "dirt", 0.4) > 1500);
        assert!(pair("dirt", "grass", 0.02) > 1500);
        assert_eq!(pair("grass", "dirt", 0.0), 0);
    }

    /// With no solid ground: an invisible layer gives no colour, and layers show together.
    #[test]
    fn blended_alone() {
        let l = |colour: [f32; 3], alpha: f32, y: f32| Layer {
            pos: Vec3::new(0.0, y, 0.0),
            normal: Vec3::NEG_Y,
            light: [0x80; 3],
            lights: [0; 4],
            area: 0,
            colour,
            alpha: Some(alpha),
        };
        let (green, red) = ([70.0, 110.0, 50.0], [200.0, 0.0, 0.0]);
        assert_eq!(compose(&[l(green, 0.6, 0.0), l(red, 0.0, 0.1)]).unwrap().1, GREEN);
        assert_eq!(compose(&[l(green, 0.4, 0.0), l(green, 0.4, 0.1)]).unwrap().1, GREEN);
        assert!(compose(&[l(green, 0.4, 0.0)]).is_none());
    }

    /// Too steep grows nothing; a ceiling's underside neither.
    #[test]
    fn slopes_and_ceilings() {
        let tex = || vec![plain("t", GREEN)];
        let grow = |m: Mmb| Field::build(&scene(vec![m], tex(), &[]), Colours::Green).square(0, 0);
        let flat = grow(quad("g", "t", 0, 0x80, |_, _| 0.0));
        let gentle = grow(quad("g", "t", 0, 0x80, |x, _| -0.5 * x));
        assert!(!gentle.is_empty() && gentle.len() <= flat.len());
        assert!(grow(quad("g", "t", 0, 0x80, |x, _| -1.2 * x)).is_empty());
        let mut ceiling = quad("g", "t", 0, 0x80, |_, _| 0.0);
        ceiling.models[0].vertices.iter_mut().for_each(|v| v.normal = [0.0, 1.0, 0.0]);
        assert!(grow(ceiling).is_empty());
    }

    /// Plants, doors, voyages' worlds and sub-area stand-ins are no ground.
    #[test]
    fn only_the_ground() {
        let tex = || vec![plain("t", GREEN)];
        let flat = |name: &str| quad(name, "t", 0, 0x80, |_, _| 0.0);
        let grow = |m: Mmb, f: &dyn Fn(&mut Placement)| {
            let mut s = scene(vec![m], tex(), &[]);
            f(&mut s.placements[0]);
            Field::build(&s, Colours::Green).square(0, 0).len()
        };
        assert!(grow(flat("g"), &|_| ()) > 0);
        assert_eq!(grow(flat("_g"), &|_| ()), 0);
        assert_eq!(grow(flat("g"), &|p| p.id = u32::from_le_bytes(*b"_abc")), 0);
        assert_eq!(grow(flat("g"), &|p| p.world = true), 0);
        assert_eq!(grow(flat("g"), &|p| p.link = 7), 0);
        assert_eq!(grow(flat("g"), &|p| p.scale[1] = 0.0), 0);
    }

    /// The ground's lights and area come from its placement, in the slots the scenery's geometry gives them.
    #[test]
    fn lights_and_areas() {
        let c = u32::from_le_bytes(*b"c001");
        let mut s = scene(vec![quad("g", "t", 0, 0x80, |_, _| 0.0)], vec![plain("t", GREEN)], &[]);
        s.light_keys = vec![5, 6, c];
        s.placements[0].lights = [6, 0, c, 9];
        s.placements[0].area = 77;
        s.placements.insert(0, Placement { area: 11, ..placement("none") });
        let t = Field::build(&s, Colours::Green).square(0, 0);
        assert!(!t.is_empty() && t.iter().all(|t| t.lights == [2, 0, 0, 0] && t.area == 2));
        assert_eq!(area_keys(&s), crate::render::ZoneGeometry::build(&s).area_keys);
    }

    /// A triangle too long or not finite is left out, of the ground and of the floors.
    #[test]
    fn bad_triangles_left_out() {
        let tex = || vec![plain("t", GREEN)];
        let mut m = quad("g", "t", 0, 0x80, |_, _| 0.0);
        m.models[0].vertices[3].pos[0] = 1e6;
        m.models[0].vertices[0].pos[1] = f32::NAN;
        let f = Field::build(&scene(vec![m], tex(), &[(0.0, 2, 0)]), Colours::Green);
        assert_eq!((f.size().1, f.squares().count()), (0, 0));
        let mut s = scene(vec![quad("g", "t", 0, 0x80, |_, _| 0.0)], tex(), &[(0.0, 5, 0)]);
        s.collision.as_mut().unwrap().tris.iter_mut().for_each(|t| t[1].x = f32::INFINITY);
        assert!(!Field::build(&s, Colours::Green).square(0, 0).is_empty());
    }

    /// The installed game (skipped without it): La Theine's plateau grows, its paths' and Jeuno's stone doesn't.
    #[test]
    fn real_zones() {
        let cfg = crate::config::Config::load();
        let Ok(index) = crate::dat::DatIndex::open(&cfg.ffxi_dir()) else { return };
        let Ok(dll) = std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir())) else { return };
        let keys = crate::dat::zone::Keys::from_ffximain(&dll).unwrap();
        let field = |zone: u32| {
            let file = index.read(crate::dat::zone::file_id(zone)).unwrap();
            Field::build(&crate::dat::zone::load_scene(&keys, &file).unwrap(), colours_of(zone))
        };
        let tufts = |f: &Field| f.squares().map(|(x, z)| f.square(x, z).len()).sum::<usize>();
        let la_theine = field(102);
        let mut squares: Vec<_> = la_theine.squares().collect();
        squares.sort();
        let some: usize = squares.iter().step_by(40).map(|&(x, z)| la_theine.square(x, z).len()).sum();
        assert!(some > 50_000, "{some}");
        assert_eq!(tufts(&field(246)), 0, "Port Jeuno");
        assert!(tufts(&field(197)) < 1000, "Crawlers' Nest");
    }
}
