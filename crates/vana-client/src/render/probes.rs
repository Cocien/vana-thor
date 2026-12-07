//! Indirect Light (ours, Enhanced Graphics): a grid of probes around our character, each holding how much of the
//! sky a point at chest height above the floor sees in each direction, baked on the CPU from the zone's collision
//! mesh. Characters take their ambient through it (zone.wgsl probe_ambient), so in an alley or under an arch they
//! lose the part of the sky the walls and roofs hide, as the scenery's own vertex colours already have it baked.
//! The scenery is untouched.
//!
//! The grid is a texture of SIZE x SIZE columns SPACING apart, centred on our character and on the floor nearest its
//! feet; it is baked again on a worker thread when the character moves on (columns already baked come from a cache,
//! and lie on the world's grid, so a re-centred grid shows the same values where the two meet). A probe stores its
//! visibility as one constant and one linear term (an L1 spherical harmonic of the sky it sees, scaled so that
//! `c + b . n` is the cosine-weighted share of the sky seen around n), and the shader divides it by what a probe
//! over open flat ground sees: in the open the ambient is retail's, only what hides the sky takes some of it.

use glam::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

/// Columns a side of the grid (the outer ring is left open, so what lies past it is retail's ambient).
pub const SIZE: u32 = 48;
/// Distance between columns.
pub const SPACING: f32 = 1.5;
/// Height of a probe above its floor (world y points down).
const CHEST: f32 = 1.0;
/// How far a probe looks: what hides the sky beyond it counts as open.
const REACH: f32 = 10.0;
const RAYS: usize = 64;
/// The floor a column bakes is the one nearest our character's feet, within this.
const FLOOR_SEARCH: f32 = 6.0;
/// Our character this far from the grid's centre (across, or up / down) bakes it again around it.
const RECENTRE: f32 = 12.0;
const CLIMB: f32 = 3.0;
/// A probe with this share of its rays stopped within half a column is inside a wall or pillar: its value comes
/// from its neighbours.
const INSIDE: f32 = 0.5;
/// Passes that spread seen probes into empty columns (walls, no floor).
const FILL: usize = 3;
/// The least share of its ambient a character keeps: the shader maps the ratio 0..1 onto FLOOR..1, so the shade
/// keeps its direction (a hard clamp made every normal under an arch alike) and never leaves a silhouette.
pub const FLOOR: f32 = 0.55;
/// The probes' strength at night (by day 1): with the sun gone the scenery's own shade under a roof hardly
/// darkens, and the whole ratio left characters well under the floor around them.
const NIGHT: f32 = 0.5;
/// The collision mesh's cells (as client/ground.rs).
const CELL: f32 = 4.0;
/// The shader's ratio: (seen + K) / (open + K), so a normal facing the floor (which sees no sky in the open
/// either) keeps its ambient.
pub const K: f32 = 0.25;

fn dirs() -> [Vec3; RAYS] {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    std::array::from_fn(|i| {
        let y = 1.0 - (i as f32 + 0.5) * 2.0 / RAYS as f32;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let a = golden * i as f32;
        Vec3::new(r * a.cos(), y, r * a.sin())
    })
}

/// A probe's texel from which rays reach the sky: the seen share (r) and twice the mean seen direction (g, b, a as
/// -1..1).
fn encode(seen: impl Iterator<Item = (Vec3, bool)>) -> [u8; 4] {
    let (mut c, mut b) = (0.0, Vec3::ZERO);
    for (d, s) in seen {
        if s {
            c += 1.0;
            b += d;
        }
    }
    let (c, b) = (c / RAYS as f32, b * 2.0 / RAYS as f32);
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [q(c), q(b.x * 0.5 + 0.5), q(b.y * 0.5 + 0.5), q(b.z * 0.5 + 0.5)]
}

/// What a probe over open flat ground sees: every ray going up, and those going down too shallow to reach the floor.
pub fn open() -> [u8; 4] {
    encode(dirs().into_iter().map(|d| (d, d.y * REACH < CHEST)))
}

/// Ray / triangle (both faces): the distance along `d` (unit), if it hits.
fn hit([a, b, c]: &[Vec3; 3], o: Vec3, d: Vec3) -> Option<f32> {
    let (e1, e2) = (*b - *a, *c - *a);
    let h = d.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-8 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - *a;
    let u = inv * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = inv * d.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = inv * e2.dot(q);
    (t > 1e-4).then_some(t)
}

fn cell(x: f32, z: f32) -> (i32, i32) {
    ((x / CELL).floor() as i32, (z / CELL).floor() as i32)
}

/// The zone's solid collision triangles in cells across x / z.
pub struct Occluders {
    tris: Vec<[Vec3; 3]>,
    cells: HashMap<(i32, i32), Vec<u32>>,
}

impl Occluders {
    pub fn new(tris: Vec<[Vec3; 3]>) -> Self {
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, t) in tris.iter().enumerate() {
            let (lo, hi) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            let (a, b) = (cell(lo.x, lo.z), cell(hi.x, hi.z));
            for cx in a.0..=b.0 {
                for cz in a.1..=b.1 {
                    cells.entry((cx, cz)).or_default().push(i as u32);
                }
            }
        }
        Self { tris, cells }
    }

    /// The triangles that may lie within `r` of `p` across x / z, each once.
    fn near(&self, p: Vec3, r: f32) -> Vec<u32> {
        let (a, b) = (cell(p.x - r, p.z - r), cell(p.x + r, p.z + r));
        let mut out: Vec<u32> = (a.0..=b.0)
            .flat_map(|cx| (a.1..=b.1).map(move |cz| (cx, cz)))
            .filter_map(|k| self.cells.get(&k))
            .flatten()
            .copied()
            .filter(|&i| {
                let t = &self.tris[i as usize];
                let (lo, hi) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
                p.clamp(lo, hi).distance_squared(p) <= r * r
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The floor under / over (x, z) nearest `y` (within FLOOR_SEARCH): the height of the nearest face that is not
    /// a wall.
    fn floor(&self, x: f32, z: f32, y: f32) -> Option<f32> {
        let o = Vec3::new(x, y - FLOOR_SEARCH, z);
        self.cells
            .get(&cell(x, z))?
            .iter()
            .map(|&i| &self.tris[i as usize])
            .filter(|t| (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero().y.abs() > 0.5)
            .filter_map(|t| hit(t, o, Vec3::Y).map(|d| o.y + d))
            .filter(|f| (f - y).abs() <= FLOOR_SEARCH)
            .min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()))
    }

    /// The texel of a probe at `p`; None inside a wall.
    fn probe(&self, p: Vec3, dirs: &[Vec3; RAYS]) -> Option<[u8; 4]> {
        let near = self.near(p, REACH);
        let first = |d: Vec3| near.iter().filter_map(|&i| hit(&self.tris[i as usize], p, d)).fold(REACH, f32::min);
        let dist: Vec<f32> = dirs.iter().map(|&d| first(d)).collect();
        let close = dist.iter().filter(|&&t| t < SPACING * 0.5).count();
        if close as f32 >= INSIDE * RAYS as f32 {
            return None;
        }
        Some(encode(dirs.iter().zip(&dist).map(|(d, &t)| (*d, t >= REACH))))
    }
}

/// A baked grid: the world column of texel (0, 0), the feet height it was baked about, and its texels (row by z).
pub struct Grid {
    pub base: [i32; 2],
    pub at: Vec3,
    pub texels: Vec<[u8; 4]>,
}

impl Grid {
    /// The shader's grid: texel (0, 0)'s outer corner across x / z, and 1 / the grid's side.
    fn place(&self) -> [f32; 4] {
        let edge = |c: i32| (c as f32 - 0.5) * SPACING;
        [edge(self.base[0]), edge(self.base[1]), 1.0 / (SIZE as f32 * SPACING), 0.0]
    }
}

/// The occluders with the probes baked so far (by column and floor).
pub struct Baker {
    occ: Arc<Occluders>,
    cache: HashMap<(i32, i32, i32), Option<[u8; 4]>>,
}

impl Baker {
    pub fn new(occ: Occluders) -> Self {
        Self { occ: Arc::new(occ), cache: HashMap::new() }
    }

    /// The grid around `feet`, the columns not in the cache baked over the CPU's threads.
    pub fn bake(&mut self, feet: Vec3) -> Grid {
        let half = SIZE as i32 / 2;
        let base = [(feet.x / SPACING).round() as i32 - half, (feet.z / SPACING).round() as i32 - half];
        let n = SIZE as i32;
        // Each inner column's floor and probe key.
        let cols: Vec<Option<((i32, i32, i32), Vec3)>> = (0..n * n)
            .map(|k| {
                let (i, j) = (k % n, k / n);
                if i == 0 || j == 0 || i == n - 1 || j == n - 1 {
                    return None;
                }
                let (cx, cz) = (base[0] + i, base[1] + j);
                let (x, z) = (cx as f32 * SPACING, cz as f32 * SPACING);
                let f = self.occ.floor(x, z, feet.y)?;
                Some(((cx, cz, (f * 4.0).round() as i32), Vec3::new(x, f - CHEST, z)))
            })
            .collect();
        let mut todo: Vec<((i32, i32, i32), Vec3)> =
            cols.iter().flatten().filter(|(k, _)| !self.cache.contains_key(k)).copied().collect();
        todo.dedup_by_key(|(k, _)| *k);
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4);
        let chunk = todo.len().div_ceil(threads).max(1);
        let dirs = dirs();
        let done: Vec<Vec<((i32, i32, i32), Option<[u8; 4]>)>> = std::thread::scope(|s| {
            let jobs: Vec<_> = todo
                .chunks(chunk)
                .map(|part| {
                    let occ = &self.occ;
                    let dirs = &dirs;
                    s.spawn(move || part.iter().map(|(k, p)| (*k, occ.probe(*p, dirs))).collect())
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect()
        });
        self.cache.extend(done.into_iter().flatten());
        let open = open();
        let got: Vec<Option<[u8; 4]>> = cols.iter().map(|c| c.and_then(|(k, _)| self.cache[&k])).collect();
        // A probe inside a wall, or a column with no floor (in or behind a wall, past a zone's edge), takes its
        // seen neighbours' mean, spread FILL columns out; what is still empty, and the outer ring, the open's.
        // Taking the open's at once lit characters up as they came within a column of a wall.
        let mut got = got;
        for _ in 0..FILL {
            let last = got.clone();
            for k in 0..n * n {
                let (i, j) = (k % n, k / n);
                if last[k as usize].is_some() || i == 0 || j == 0 || i == n - 1 || j == n - 1 {
                    continue;
                }
                let around: Vec<[u8; 4]> = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                    .iter()
                    .filter_map(|(di, dj)| last[((j + dj) * n + i + di) as usize])
                    .collect();
                if !around.is_empty() {
                    got[k as usize] = Some(std::array::from_fn(|c| {
                        (around.iter().map(|t| t[c] as u32).sum::<u32>() as f32 / around.len() as f32).round() as u8
                    }));
                }
            }
        }
        let texels = got.into_iter().map(|t| t.unwrap_or(open)).collect();
        Grid { base, at: feet, texels }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ProbeU {
    /// Texel (0, 0)'s outer corner (x, z), 1 / the grid's side.
    grid: [f32; 4],
    /// On, the ratio's K, its floor, the strength (NIGHT..1 by daylight).
    info: [f32; 4],
    /// What a probe over open ground sees (as a texel, 0..1).
    open: [f32; 4],
}

/// The probes' texture and uniform (zone.wgsl group 0, bindings 12 and 13), and their baking.
pub struct Probes {
    tex: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub uniform: wgpu::Buffer,
    /// The baker, or the triangles its occluders are still to be made from (on the worker, not the frame).
    source: Option<Source>,
    /// A bake on a worker, with the key of the occluders it bakes from.
    job: Option<(usize, std::thread::JoinHandle<(Baker, Grid)>)>,
    /// The occluders' source (Ground::occluder_key: the mesh and its open doors).
    key: Option<usize>,
    /// The occluders changed: bake again where the grid stands (the old grid shows till then).
    dirty: bool,
    /// Where the grid shown was baked about; None while the probes are off.
    shown: Option<Vec3>,
    /// The uniform as last written.
    u: ProbeU,
}

impl Probes {
    /// Off: every texel the open's, the uniform's on 0 (zone.wgsl then leaves the ambient alone).
    pub fn new(gpu: &super::Gpu) -> Self {
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("probes"),
            size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("probes"),
            size: std::mem::size_of::<ProbeU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let u = ProbeU { grid: [0.0; 4], info: [0.0; 4], open: [0.0; 4] };
        let mut p = Self { tex, view, uniform, source: None, job: None, key: None, dirty: false, shown: None, u };
        let open = Grid { base: [0; 2], at: Vec3::ZERO, texels: vec![open(); (SIZE * SIZE) as usize] };
        p.write(gpu, &open, false, 1.0);
        p
    }

    fn write(&mut self, gpu: &super::Gpu, g: &Grid, on: bool, strength: f32) {
        gpu.queue.write_texture(
            self.tex.as_image_copy(),
            bytemuck::cast_slice(&g.texels),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIZE * 4), rows_per_image: Some(SIZE) },
            wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        );
        self.u = ProbeU {
            grid: g.place(),
            info: [if on { 1.0 } else { 0.0 }, K, FLOOR, strength],
            open: open().map(|v| v as f32 / 255.0),
        };
        super::Put::put(&gpu.queue, &self.uniform, 0, bytemuck::bytes_of(&self.u));
    }

    /// Turns the probes off (the ambient retail's again); the baked columns are kept.
    pub fn off(&mut self, gpu: &super::Gpu) {
        if self.shown.take().is_some() {
            self.u.info[0] = 0.0;
            super::Put::put(&gpu.queue, &self.uniform, 0, bytemuck::bytes_of(&self.u));
        }
    }

    /// On, around `feet`, at `day` (daylight: 1 by day, 0 by night): the occluders made from `tris` (when `key`
    /// differs from theirs), a finished bake shown, a new one started when the character has moved on or the
    /// occluders changed. `wait` bakes in place (the shot tools).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        gpu: &super::Gpu,
        feet: Vec3,
        day: f32,
        key: usize,
        tris: impl FnOnce() -> Vec<[Vec3; 3]>,
        wait: bool,
    ) {
        let strength = NIGHT + (1.0 - NIGHT) * day.clamp(0.0, 1.0);
        if self.shown.is_some() && (self.u.info[3] - strength).abs() > 0.01 {
            self.u.info[3] = strength;
            super::Put::put(&gpu.queue, &self.uniform, 0, bytemuck::bytes_of(&self.u));
        }
        if self.key != Some(key) {
            // A door opened or closed, or a sub-area's ground: new occluders and an empty cache; a bake from the
            // old ones is dropped as it ends.
            self.key = Some(key);
            self.source = Some(Source::Tris(tris()));
            self.dirty = true;
        }
        if self.job.as_ref().is_some_and(|(_, j)| wait || j.is_finished())
            && let Some((k, j)) = self.job.take()
            && let Ok((baker, grid)) = j.join()
            && Some(k) == self.key
        {
            self.write(gpu, &grid, true, strength);
            self.shown = Some(grid.at);
            self.source = Some(Source::Ready(baker));
        }
        let moved = self
            .shown
            .is_none_or(|at| (feet.x - at.x).hypot(feet.z - at.z) > RECENTRE || (feet.y - at.y).abs() > CLIMB);
        if !(moved || self.dirty) || self.job.is_some() {
            return;
        }
        let (Some(source), Some(key)) = (self.source.take(), self.key) else { return };
        self.dirty = false;
        let run = move || {
            let mut baker = match source {
                Source::Ready(b) => b,
                Source::Tris(t) => Baker::new(Occluders::new(t)),
            };
            let grid = baker.bake(feet);
            (baker, grid)
        };
        if wait {
            let (baker, grid) = run();
            self.write(gpu, &grid, true, strength);
            self.shown = Some(grid.at);
            self.source = Some(Source::Ready(baker));
        } else {
            self.job = Some((key, std::thread::spawn(run)));
        }
    }
}

enum Source {
    Ready(Baker),
    Tris(Vec<[Vec3; 3]>),
}

/// The probes' daylight at Vana'diel `minute`: 1 from 6:45 to 17:15, 0 from 18:45 to 5:15, eased between (the sun's
/// change at 6:00 and 18:00, as worldshadow::twilight's 45 minutes).
pub fn daylight(minute: f32) -> f32 {
    let m = minute.rem_euclid(1440.0);
    let ease = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    ease((m - 315.0) / 90.0) * (1.0 - ease((m - 1035.0) / 90.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat floor at y 0 (y down) from -50 to 50, and optionally a roof at y -3 over x / z in -10..10.
    fn scene(roof: bool) -> Occluders {
        let quad = |y: f32, lo: f32, hi: f32| {
            let (a, b, c, d) = (Vec3::new(lo, y, lo), Vec3::new(hi, y, lo), Vec3::new(hi, y, hi), Vec3::new(lo, y, hi));
            [[a, b, c], [a, c, d]]
        };
        let mut tris = quad(0.0, -50.0, 50.0).to_vec();
        if roof {
            tris.extend(quad(-3.0, -10.0, 10.0));
        }
        Occluders::new(tris)
    }

    /// The decode zone.wgsl probe_ambient makes, then its ratio.
    fn ratio(t: [u8; 4], n: Vec3) -> f32 {
        let e = |t: [u8; 4]| {
            let f = t.map(|v| v as f32 / 255.0);
            f[0] + Vec3::new(f[1], f[2], f[3]).mul_add(Vec3::splat(2.0), Vec3::splat(-1.0)).dot(n)
        };
        ((e(t) + K) / (e(open()) + K)).clamp(0.0, 1.0)
    }

    #[test]
    fn open_ground_sees_the_upper_half() {
        let o = open();
        // About half the rays, the mean seen direction up (-y).
        assert!((o[0] as i32 - 128).abs() < 20, "{o:?}");
        assert!(o[2] < 100, "{o:?}");
        // Over open ground a probe bakes as the open reference: the ambient untouched.
        let t = scene(false).probe(Vec3::new(0.0, -CHEST, 0.0), &dirs()).unwrap();
        for n in [Vec3::NEG_Y, Vec3::X, Vec3::Y, Vec3::new(0.0, -0.7, 0.7)] {
            assert!((ratio(t, n) - 1.0).abs() < 0.03, "{n}: {}", ratio(t, n));
        }
    }

    #[test]
    fn a_roof_takes_the_sky_from_above() {
        let occ = scene(true);
        let t = occ.probe(Vec3::new(0.0, -CHEST, 0.0), &dirs()).unwrap();
        let up = ratio(t, Vec3::NEG_Y);
        let side = ratio(t, Vec3::X);
        assert!(up < 0.6, "facing the roof: {up}");
        assert!(side < 1.0 && side > up, "side {side}, up {up}");
        // Past the roof's edge, less so.
        let edge = occ.probe(Vec3::new(14.0, -CHEST, 0.0), &dirs()).unwrap();
        assert!(ratio(edge, Vec3::NEG_Y) > up);
    }

    #[test]
    fn floors_and_walls() {
        let occ = scene(true);
        // Under the roof, the floor nearest the feet: at the roof's height the roof itself.
        assert_eq!(occ.floor(0.0, 0.0, 0.0), Some(0.0));
        assert_eq!(occ.floor(0.0, 0.0, -2.5), Some(-3.0));
        assert_eq!(occ.floor(80.0, 0.0, 0.0), None);
        // A probe inside a closed box (a pillar) is none.
        let s = 0.4;
        let c = |x: f32, y: f32, z: f32| Vec3::new(x * s, y * s - CHEST, z * s);
        let v = [
            c(-1., -1., -1.),
            c(1., -1., -1.),
            c(1., 1., -1.),
            c(-1., 1., -1.),
            c(-1., -1., 1.),
            c(1., -1., 1.),
            c(1., 1., 1.),
            c(-1., 1., 1.),
        ];
        let faces = [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [3, 2, 6, 7], [0, 3, 7, 4], [1, 2, 6, 5]];
        let tris = faces.iter().flat_map(|f| [[v[f[0]], v[f[1]], v[f[2]]], [v[f[0]], v[f[2]], v[f[3]]]]).collect();
        assert!(Occluders::new(tris).probe(Vec3::new(0.0, -CHEST, 0.0), &dirs()).is_none());
    }

    /// A grid baked again a few columns on gives the same texels where the two meet (the world's columns, the cache),
    /// and its outer ring is open.
    #[test]
    fn grids_meet_on_the_worlds_columns() {
        let mut b = Baker::new(scene(true));
        let g1 = b.bake(Vec3::new(0.0, 0.0, 0.0));
        let g2 = b.bake(Vec3::new(3.0, 0.0, 0.0));
        let n = SIZE as i32;
        assert_eq!(g2.base[0] - g1.base[0], 2);
        let at = |g: &Grid, cx: i32, cz: i32| g.texels[((cz - g.base[1]) * n + cx - g.base[0]) as usize];
        for (cx, cz) in [(0, 0), (5, -3), (-8, 7)] {
            assert_eq!(at(&g1, cx, cz), at(&g2, cx, cz));
        }
        assert_eq!(g1.texels[0], open());
        assert!(ratio(at(&g1, 0, 0), Vec3::NEG_Y) < 0.6);
    }

    /// A column with no floor behind a wall takes its neighbours' value, not the open's: a character walking up to
    /// the wall keeps the shade it had a step back.
    #[test]
    fn columns_behind_a_wall_take_their_neighbours() {
        let (lo, hi) = (-30.0, 30.0);
        let floor = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| [[a, b, c], [a, c, d]];
        let mut tris =
            floor(Vec3::new(lo, 0.0, lo), Vec3::new(0.0, 0.0, lo), Vec3::new(0.0, 0.0, hi), Vec3::new(lo, 0.0, hi))
                .to_vec();
        // A wall 6 high along x 0.2, and a roof over x -4..0.2.
        tris.extend(floor(
            Vec3::new(0.2, 0.0, lo),
            Vec3::new(0.2, -6.0, lo),
            Vec3::new(0.2, -6.0, hi),
            Vec3::new(0.2, 0.0, hi),
        ));
        tris.extend(floor(
            Vec3::new(-4.0, -3.0, lo),
            Vec3::new(0.2, -3.0, lo),
            Vec3::new(0.2, -3.0, hi),
            Vec3::new(-4.0, -3.0, hi),
        ));
        let g = Baker::new(Occluders::new(tris)).bake(Vec3::ZERO);
        let n = SIZE as i32;
        let at = |cx: i32| g.texels[((0 - g.base[1]) * n + cx - g.base[0]) as usize];
        assert!(ratio(at(-1), Vec3::NEG_Y) < 0.8, "under the roof: {}", ratio(at(-1), Vec3::NEG_Y));
        assert_ne!(at(1), open(), "behind the wall");
        // The column against the wall, the only seen neighbour, gives its value.
        assert_eq!(at(1), at(0));
        assert!(ratio(at(1), Vec3::NEG_Y) < 0.8);
    }

    #[test]
    fn daylight_by_the_clock() {
        assert_eq!(
            [0.0, 300.0, 420.0, 720.0, 1020.0, 1140.0, 1439.0].map(daylight),
            [0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0]
        );
        assert!((daylight(360.0) - 0.5).abs() < 1e-6 && (daylight(1080.0) - 0.5).abs() < 1e-6);
    }
}
