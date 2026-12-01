//! Where the water meets the land, from the zone's collision (ours, for Enhanced Graphics' Water; render/reflect.rs).
//!
//! The drawn water carries no depth of its own: an open sea is an effect sheet over a seabed that often ends short of
//! it, and a river's faces write the depth a shore test would read. The collision knows better: its type-9 faces with a
//! water height are the bed under the water (the faces fishing and wading use), and every face that crosses a water
//! height is a waterline (a beach rising out of the sea, a quay wall, a post in a river).
//!
//! At load the zone's water is laid on a grid over x/z (`ShoreField::build`): each cell is wet (a bed under the water,
//! with its depth), dry (a bed or ground lying above the water there) or unknown, and the cells a waterline crosses
//! are shore. A two-pass distance transform then gives every cell its distance to the nearest shore or dry cell. The
//! shader reads both through one small texture (distance, depth): foam gathers along the waterline and washes in, the
//! shallows' foam is thicker than a deep quay's, and the open sea far from any shore takes none.
//!
//! Cost: linear in the collision's faces and the grid's cells (at most MAX_CELLS). Loading a zone only picks out the
//! faces (`Shore::of`); the grid is built once, on its own thread, when Water is first drawn there (`Shore::start`), so a
//! client with Water off never pays for it. Drawing is one texture read per water pixel.

use crate::dat::collision::{Collision, water_of};
use glam::Vec3;
use std::sync::{Arc, Mutex, OnceLock};

/// The distance the texture holds (world units): farther from a shore reads as this.
pub const REACH: f32 = 12.0;
/// The bed depth the texture holds (world units): deeper, or unknown, reads as this.
pub const DEPTH: f32 = 4.0;
/// The grid reaches this far past the water faces (world units), so a shore just outside them still counts.
const MARGIN: f32 = 16.0;
/// The finest cell (world units) and the most cells (the cell grows for a large zone).
const FINEST: f32 = 0.5;
const MAX_CELLS: f32 = 4.0 * 1024.0 * 1024.0;
/// A texture side may not exceed this (wgpu's default limit).
const MAX_SIDE: f32 = 8192.0;

/// A cell's state while building.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Cell {
    Unknown,
    /// Water at this height over a bed this deep.
    Wet {
        depth: f32,
        h: f32,
    },
    Dry,
    /// A waterline crosses it.
    Shore,
}

/// The zone's distance-to-shore and bed depth grid (see the module notes).
#[derive(Default)]
pub struct ShoreField {
    /// World x/z of the grid's corner, and a cell's side.
    pub origin: [f32; 2],
    pub cell: f32,
    pub size: [u32; 2],
    /// Per cell, row by row in z: the distance to the shore over REACH, and the bed depth over DEPTH, as bytes (the
    /// texture's Rg8Unorm).
    pub texels: Vec<[u8; 2]>,
    /// Where the water ends with no shore (a sea's outer edge; a lake's edges are all shore): the height of the one
    /// farthest from any shore, and that distance (world units, not capped). Far enough out it is a sea
    /// (render/reflect.rs horizon).
    pub open: Option<(f32, f32)>,
}

/// The collision's faces that make a zone's shores.
#[derive(Default)]
pub struct Faces {
    /// The beds under the water, each with its water height.
    water: Vec<([Vec3; 3], f32)>,
    /// Every other face crossing a water height near that water.
    crossing: Vec<([Vec3; 3], f32)>,
}

impl Faces {
    pub fn of(c: &Collision) -> Self {
        let height = |i: usize| -> Option<f32> {
            let h = water_of(c.objects.get(*c.object.get(i)? as usize)?.flags);
            (c.kinds.get(i) == Some(&9) && h != 0.0).then_some(h)
        };
        // Banks wholly above their own water are left out (reflect.rs water_levels).
        let water: Vec<([Vec3; 3], f32)> = (c.tris.iter().enumerate())
            .filter_map(|(i, t)| height(i).filter(|&h| t.iter().any(|v| v.y >= h - 0.05)).map(|h| (*t, h)))
            .collect();
        // The distinct water heights in order, each with the box of its faces.
        let mut heights: Vec<(f32, Extent)> = water.iter().map(|&(t, h)| (h, Extent::of(&t))).collect();
        heights.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        heights.dedup_by(|b, a| {
            let same = (a.0 - b.0).abs() < 0.05;
            if same {
                a.1 = a.1.union(&b.1);
            }
            same
        });
        for (_, e) in &mut heights {
            *e = e.grown(MARGIN);
        }
        // Everything else that crosses a water height is its shore: ground rising out of it, a wall or a post standing
        // in it. A face wholly under it or above it is neither (a pier's deck or a bridge over a river).
        let mut crossing = Vec::new();
        for (i, t) in c.tris.iter().enumerate() {
            let (top, bottom) = (t[0].y.min(t[1].y).min(t[2].y), t[0].y.max(t[1].y).max(t[2].y));
            let from = heights.partition_point(|h| h.0 < top);
            if heights.get(from).is_none_or(|h| h.0 > bottom) || height(i).is_some() {
                continue;
            }
            let e = Extent::of(t);
            let near = heights[from..].iter().take_while(|h| h.0 <= bottom).filter(|h| h.1.overlaps(&e));
            crossing.extend(near.map(|h| (*t, h.0)));
        }
        Self { water, crossing }
    }
}

/// An x/z box.
#[derive(Clone, Copy)]
struct Extent {
    lo: [f32; 2],
    hi: [f32; 2],
}

impl Extent {
    fn of(t: &[Vec3; 3]) -> Self {
        let (a, b) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
        Self { lo: [a.x, a.z], hi: [b.x, b.z] }
    }

    fn union(&self, o: &Self) -> Self {
        Self {
            lo: [self.lo[0].min(o.lo[0]), self.lo[1].min(o.lo[1])],
            hi: [self.hi[0].max(o.hi[0]), self.hi[1].max(o.hi[1])],
        }
    }

    fn grown(&self, by: f32) -> Self {
        Self { lo: self.lo.map(|v| v - by), hi: self.hi.map(|v| v + by) }
    }

    fn overlaps(&self, o: &Self) -> bool {
        (0..2).all(|k| self.lo[k] <= o.hi[k] && self.hi[k] >= o.lo[k])
    }
}

/// A zone's shore field, built when Water first needs it.
#[derive(Default)]
pub struct Shore {
    /// What to build it from; taken by the build.
    faces: Mutex<Option<Faces>>,
    field: OnceLock<ShoreField>,
}

impl Shore {
    /// A zone's shores, not built yet.
    pub fn of(c: &Collision) -> Self {
        Self { faces: Mutex::new(Some(Faces::of(c))), field: OnceLock::new() }
    }

    /// The field, once built.
    pub fn field(&self) -> Option<&ShoreField> {
        self.field.get()
    }

    /// Builds the field on its own thread, the first time only.
    pub fn start(self: &Arc<Self>) {
        let Some(faces) = self.faces.lock().ok().and_then(|mut f| f.take()) else { return };
        let shore = self.clone();
        let build = move || {
            let _ = shore.field.set(ShoreField::build(&faces));
        };
        if let Err(e) = std::thread::Builder::new().name("shore".into()).spawn(build) {
            log::warn!("shore field: {e}");
        }
    }

    /// Builds the field here and now unless a build started already (the shot tools draw a single frame).
    pub fn build_now(&self) {
        if let Some(faces) = self.faces.lock().ok().and_then(|mut f| f.take()) {
            let _ = self.field.set(ShoreField::build(&faces));
        }
    }
}

impl From<ShoreField> for Shore {
    fn from(f: ShoreField) -> Self {
        Self { faces: Mutex::new(None), field: OnceLock::from(f) }
    }
}

impl ShoreField {
    /// The field of a zone's faces; empty without water faces.
    pub fn build(faces: &Faces) -> Self {
        let started = std::time::Instant::now();
        let field = Self::build_inner(faces);
        if !field.is_empty() {
            log::info!(
                "shore field: {}x{} cells of {:.2}, open water {:?}, {:.1} ms",
                field.size[0],
                field.size[1],
                field.cell,
                field.open,
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
        field
    }

    fn build_inner(faces: &Faces) -> Self {
        let Some(all) = faces.water.iter().map(|f| Extent::of(&f.0)).reduce(|a, b| a.union(&b)) else {
            return Self::default();
        };
        let Extent { lo, hi } = all.grown(MARGIN);
        let span = [hi[0] - lo[0], hi[1] - lo[1]];
        let cell = FINEST.max((span[0] * span[1] / MAX_CELLS).sqrt()).max(span[0].max(span[1]) / MAX_SIDE);
        let size = [(span[0] / cell).ceil().max(1.0) as u32, (span[1] / cell).ceil().max(1.0) as u32];
        let mut grid = Grid { origin: lo, cell, w: size[0] as usize, h: size[1] as usize, cells: Vec::new() };
        grid.cells = vec![Cell::Unknown; grid.w * grid.h];

        // The beds: wet where they lie under their water, dry where above it; the shallowest bed wins a cell.
        for &(t, h) in &faces.water {
            grid.each_inside(&t, |cell, y| {
                let depth = y - h;
                *cell = match (*cell, depth > 0.0) {
                    (Cell::Shore, _) => Cell::Shore,
                    (Cell::Wet { depth: d, .. }, true) if depth < d => Cell::Wet { depth, h },
                    (c @ Cell::Wet { .. }, _) => c,
                    (_, true) => Cell::Wet { depth, h },
                    (_, false) => Cell::Dry,
                };
            });
            grid.waterline(&t, h);
        }
        for (t, h) in &faces.crossing {
            grid.waterline(t, *h);
        }

        let dist = grid.distances();
        let texels = grid
            .cells
            .iter()
            .zip(&dist)
            .map(|(c, &d)| {
                let depth = match *c {
                    Cell::Wet { depth, .. } => depth,
                    Cell::Unknown => DEPTH,
                    Cell::Dry | Cell::Shore => 0.0,
                };
                let byte = |v: f32, max: f32| (v / max * 255.0).round().clamp(0.0, 255.0) as u8;
                [byte(d, REACH), byte(depth, DEPTH)]
            })
            .collect();
        let open = grid.open(&dist);
        Self { origin: lo, cell, size, texels, open }
    }

    pub fn is_empty(&self) -> bool {
        self.texels.is_empty()
    }

    /// What the texture holds at world (x, z), nearest cell: (distance to the shore, bed depth), each capped.
    #[cfg(test)]
    pub fn at(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let cx = ((x - self.origin[0]) / self.cell).floor();
        let cz = ((z - self.origin[1]) / self.cell).floor();
        if cx < 0.0 || cz < 0.0 || cx >= self.size[0] as f32 || cz >= self.size[1] as f32 {
            return None;
        }
        let t = self.texels[cz as usize * self.size[0] as usize + cx as usize];
        Some((t[0] as f32 / 255.0 * REACH, t[1] as f32 / 255.0 * DEPTH))
    }

    /// The shader's look-up: (origin x, origin z, 1 / width, 1 / depth in world units).
    pub fn transform(&self) -> [f32; 4] {
        if self.is_empty() {
            return [0.0, 0.0, 0.0, 0.0];
        }
        let w = self.size[0] as f32 * self.cell;
        let d = self.size[1] as f32 * self.cell;
        [self.origin[0], self.origin[1], 1.0 / w, 1.0 / d]
    }
}

/// The grid while building.
struct Grid {
    origin: [f32; 2],
    cell: f32,
    w: usize,
    h: usize,
    cells: Vec<Cell>,
}

impl Grid {
    /// The cell range (x, z) a face's x/z box covers, clipped to the grid; None when it misses.
    fn range(&self, t: &[Vec3; 3]) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)> {
        let span = |a: f32, b: f32, c: f32, o: f32, n: usize| {
            let lo = ((a.min(b).min(c) - o) / self.cell).floor().max(0.0);
            let hi = ((a.max(b).max(c) - o) / self.cell).floor() + 1.0;
            let hi = hi.min(n as f32);
            (lo < hi).then(|| lo as usize..hi as usize)
        };
        Some((
            span(t[0].x, t[1].x, t[2].x, self.origin[0], self.w)?,
            span(t[0].z, t[1].z, t[2].z, self.origin[1], self.h)?,
        ))
    }

    /// Calls `f` with each cell whose centre lies in the face's x/z triangle, and the face's height there.
    fn each_inside(&mut self, t: &[Vec3; 3], mut f: impl FnMut(&mut Cell, f32)) {
        let Some((xs, zs)) = self.range(t) else { return };
        let (a, b, c) = (t[0], t[1], t[2]);
        let det = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
        if det.abs() < 1e-8 {
            return;
        }
        for z in zs {
            let pz = self.origin[1] + (z as f32 + 0.5) * self.cell;
            for x in xs.clone() {
                let px = self.origin[0] + (x as f32 + 0.5) * self.cell;
                let l0 = ((b.z - c.z) * (px - c.x) + (c.x - b.x) * (pz - c.z)) / det;
                let l1 = ((c.z - a.z) * (px - c.x) + (a.x - c.x) * (pz - c.z)) / det;
                let l2 = 1.0 - l0 - l1;
                // A little over the edges, so no seam between two faces stays empty.
                if l0.min(l1).min(l2) >= -1e-3 {
                    f(&mut self.cells[z * self.w + x], l0 * a.y + l1 * b.y + l2 * c.y);
                }
            }
        }
    }

    /// Marks the cells along where a face crosses the height `h` as shore.
    fn waterline(&mut self, t: &[Vec3; 3], h: f32) {
        // The crossing points on the face's edges.
        let mut pts: Vec<Vec3> = Vec::with_capacity(3);
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            if (p.y - h) * (q.y - h) <= 0.0 && p.y != q.y {
                pts.push(p + (q - p) * ((h - p.y) / (q.y - p.y)));
            } else if p.y == h {
                pts.push(p);
            }
        }
        if pts.len() < 2 {
            return;
        }
        let (p, q) = (pts[0], pts[pts.len() - 1]);
        // Half-cell steps along the segment.
        let n = ((p.distance(q) / (self.cell * 0.5)).ceil() as usize).clamp(1, 1 << 16);
        for k in 0..=n {
            let s = p + (q - p) * (k as f32 / n as f32);
            let x = ((s.x - self.origin[0]) / self.cell).floor();
            let z = ((s.z - self.origin[1]) / self.cell).floor();
            if x >= 0.0 && z >= 0.0 && (x as usize) < self.w && (z as usize) < self.h {
                self.cells[z as usize * self.w + x as usize] = Cell::Shore;
            }
        }
    }

    /// The wet cell beside an unknown one that is farthest from a shore (`ShoreField::open`).
    fn open(&self, dist: &[f32]) -> Option<(f32, f32)> {
        let mut open: Option<(f32, f32)> = None;
        for (k, (c, &d)) in self.cells.iter().zip(dist).enumerate() {
            let Cell::Wet { h, .. } = *c else { continue };
            if open.is_some_and(|o| d <= o.1) {
                continue;
            }
            // MARGIN keeps the grid's own edge clear of wet cells.
            let beside = [k.wrapping_sub(1), k + 1, k.wrapping_sub(self.w), k + self.w];
            if beside.iter().any(|&n| self.cells.get(n) == Some(&Cell::Unknown)) {
                open = Some((h, d));
            }
        }
        open
    }

    /// Each cell's distance (world units) to the nearest shore or dry cell: a two-pass chamfer transform (steps 1
    /// and sqrt 2), linear in the cells. With no such cell at all, every distance is far.
    fn distances(&self) -> Vec<f32> {
        let far = f32::MAX / 4.0;
        let mut d: Vec<f32> =
            self.cells.iter().map(|c| if matches!(c, Cell::Dry | Cell::Shore) { 0.0 } else { far }).collect();
        let (w, h) = (self.w, self.h);
        let (a, b) = (self.cell, self.cell * std::f32::consts::SQRT_2);
        for z in 0..h {
            for x in 0..w {
                let k = z * w + x;
                let mut v = d[k];
                if x > 0 {
                    v = v.min(d[k - 1] + a);
                }
                if z > 0 {
                    v = v.min(d[k - w] + a);
                    if x > 0 {
                        v = v.min(d[k - w - 1] + b);
                    }
                    if x + 1 < w {
                        v = v.min(d[k - w + 1] + b);
                    }
                }
                d[k] = v;
            }
        }
        for z in (0..h).rev() {
            for x in (0..w).rev() {
                let k = z * w + x;
                let mut v = d[k];
                if x + 1 < w {
                    v = v.min(d[k + 1] + a);
                }
                if z + 1 < h {
                    v = v.min(d[k + w] + a);
                    if x + 1 < w {
                        v = v.min(d[k + w + 1] + b);
                    }
                    if x > 0 {
                        v = v.min(d[k + w - 1] + b);
                    }
                }
                d[k] = v;
            }
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A collision with these faces, each with its kind and its object's water height (0: none).
    fn collision(faces: &[([Vec3; 3], u8, f32)]) -> Collision {
        let n = faces.len();
        let object = |h: f32| crate::dat::collision::Object {
            flags: (((h * 256.0) as i32 as u32) & 0xfffff) << 6,
            y_range: (0.0, 0.0),
            area: 0,
            lights: [0; 4],
            link: 0,
            door: 0,
            vis: 0,
        };
        Collision {
            tris: faces.iter().map(|f| f.0).collect(),
            flags: vec![0; n],
            cam_pass: vec![false; n],
            decal: vec![false; n],
            normals: vec![Vec3::NEG_Y; n],
            kinds: faces.iter().map(|f| f.1).collect(),
            object: (0..n as u32).collect(),
            objects: faces.iter().map(|f| object(f.2)).collect(),
            entries: Vec::new(),
            cells: Vec::new(),
            grid: (0, 0),
        }
    }

    fn build(c: &Collision) -> ShoreField {
        ShoreField::build(&Faces::of(c))
    }

    /// A beach: a bed rising out of water at height 2 (y grows downward) from 4 at x 20 to 1 at x 0, so the
    /// waterline runs along x = 6.67; and a post standing in the water at x 15, z 10.
    fn beach() -> Collision {
        let p = |x: f32, z: f32| Vec3::new(x, 1.0 + 3.0 * x / 20.0, z);
        let post = [Vec3::new(15.0, 0.0, 10.0), Vec3::new(15.0, 6.0, 10.0), Vec3::new(15.0, 6.0, 10.2)];
        collision(&[
            ([p(0.0, 0.0), p(20.0, 0.0), p(20.0, 20.0)], 9, 2.0),
            ([p(0.0, 0.0), p(20.0, 20.0), p(0.0, 20.0)], 9, 2.0),
            (post, 1, 0.0),
        ])
    }

    #[test]
    fn distance_to_the_waterline_and_the_post() {
        let f = build(&beach());
        assert!(!f.is_empty());
        let near = |x: f32, z: f32, want: f32, tol: f32| {
            let (d, _) = f.at(x, z).unwrap();
            assert!((d - want).abs() <= tol, "distance at ({x}, {z}): {d}, want {want}");
        };
        // On the waterline, and on the dry sand above it.
        near(6.7, 10.0, 0.0, 0.6);
        near(3.0, 10.0, 0.0, 0.1);
        // Out in the water: the waterline 3.3 away; beside the post, the post nearer than the line.
        near(10.0, 2.0, 3.3, 0.6);
        near(12.0, 10.0, 3.0, 0.6);
        // The bed's depth under the water (y 2.8 under a surface at 2), none on the sand.
        let (_, depth) = f.at(12.0, 10.0).unwrap();
        assert!((depth - 0.8).abs() < 0.1, "{depth}");
        assert_eq!(f.at(3.0, 10.0).unwrap().1, 0.0);
        // Off the field.
        assert_eq!(f.at(500.0, 0.0), None);
        // The water ends with no shore at its far corner, too near the waterline to be a sea.
        let (y, d) = f.open.unwrap();
        assert_eq!(y, 2.0);
        assert!(d > 10.0 && d < 15.0, "{d}");
    }

    /// A zone without water faces has no field; a face wholly above or below the water is not its shore.
    #[test]
    fn no_water_and_no_false_shores() {
        assert!(build(&collision(&[([Vec3::ZERO, Vec3::X, Vec3::Z], 1, 0.0)])).is_empty());
        let deep = |x: f32, z: f32| Vec3::new(x, 5.0, z);
        let bridge = [Vec3::new(4.0, -3.0, 0.0), Vec3::new(8.0, -3.0, 0.0), Vec3::new(8.0, -3.0, 20.0)];
        let f = build(&collision(&[
            ([deep(0.0, 0.0), deep(20.0, 0.0), deep(20.0, 20.0)], 9, 2.0),
            ([deep(0.0, 0.0), deep(20.0, 20.0), deep(0.0, 20.0)], 9, 2.0),
            (bridge, 1, 0.0),
        ]));
        // The pond's own edge is open water (no waterline crosses it): far everywhere under the bridge.
        assert_eq!(f.at(6.0, 10.0).unwrap().0, REACH);
        assert!((f.at(6.0, 10.0).unwrap().1 - 3.0).abs() < 0.02);
    }

    /// Water with shores all round (a lake) has no open edge, however wide; a post's and a bank's crossings off the
    /// water (a hill far from it at its height) make none.
    #[test]
    fn a_lake_is_no_sea() {
        let quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| [([a, b, c], 9u8, 2.0f32), ([a, c, d], 9, 2.0)];
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        // A bowl 300 across: a flat bed at y 6 rising to y 0 over its outer 20.
        let (i, o) = (130.0, 150.0);
        let mut faces = quad(p(-i, 6.0, -i), p(i, 6.0, -i), p(i, 6.0, i), p(-i, 6.0, i)).to_vec();
        for k in 0..4 {
            let turn = |v: Vec3| (0..k).fold(v, |v, _| p(-v.z, v.y, v.x));
            let side = [p(-i, 6.0, -i), p(i, 6.0, -i), p(o, 0.0, -o), p(-o, 0.0, -o)].map(turn);
            faces.extend(quad(side[0], side[1], side[2], side[3]));
        }
        let lake = build(&collision(&faces));
        assert_eq!(lake.open, None);
        assert!(lake.at(0.0, 0.0).unwrap().0 == REACH);
        // The same without one bank: open to that side, far from the others.
        faces.truncate(faces.len() - 2);
        let (y, d) = build(&collision(&faces)).open.unwrap();
        assert!(y == 2.0 && d > 100.0, "{y} {d}");
        // A hill crossing the height far off adds no face.
        faces.push(([p(900.0, 0.0, 0.0), p(900.0, 4.0, 0.0), p(900.0, 4.0, 9.0)], 1, 0.0));
        assert!(Faces::of(&collision(&faces)).crossing.is_empty());
    }

    /// The field is built once, off the thread that asks.
    #[test]
    fn built_once_when_asked() {
        let s = Arc::new(Shore::of(&beach()));
        assert!(s.field().is_none());
        s.start();
        s.start();
        s.build_now();
        assert!(!s.field.wait().is_empty());
        let empty = Shore::default();
        empty.build_now();
        assert!(empty.field().is_none());
    }
}
