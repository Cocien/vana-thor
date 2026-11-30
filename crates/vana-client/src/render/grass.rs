//! Enhanced Graphics' grass (ours, not retail; config `grass`, Off by default): blades on the zone's ground where
//! grass.rs places them, around the camera, in front of which nothing of the scenery changes. Off, none of this exists.
//!
//! A worker thread reads the zone's file again and builds its ground (nothing is kept from the zone's own load), then
//! makes the squares asked for, nearest first, each once; a square goes to the GPU as one instance buffer and stays
//! until it is out of reach. A frame draws a prefix of each square in view (the tufts are in rank order, so the prefix
//! is a density), thinner with distance; the vertex shader eases what the prefix cuts, so nothing pops. Costs are bound
//! by the range: the squares in it are looked at one by one, nothing else.

use super::Gpu;
use crate::grass::{Field, SQUARE, Tuft};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use std::collections::HashMap;
use std::sync::mpsc;

/// A level's look: the share of the places grown near by, and how far it reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub density: f32,
    pub range: f32,
}

/// Config `grass` 1 Low, 2 Medium, 3 High; None off.
pub fn level(setting: u32) -> Option<Level> {
    match setting {
        0 => None,
        1 => Some(Level { density: 0.25, range: 32.0 }),
        2 => Some(Level { density: 0.5, range: 48.0 }),
        _ => Some(Level { density: 1.0, range: 64.0 }),
    }
}

impl Level {
    /// Kept within the zone's draw distance (0 none): no blades where the ground itself is not drawn.
    pub fn within(self, draw_distance: f32) -> Self {
        let far = if draw_distance > 0.0 { draw_distance } else { f32::MAX };
        Self { range: self.range.min(far), ..self }
    }
}

/// A blade's height at size 1, world units.
const HEIGHT: f32 = 0.42;
/// Squares asked of the worker and not back yet, at most; and taken up in a frame.
const IN_FLIGHT: usize = 12;
const UPLOADS: usize = 4;
/// Squares this far past the range are let go (walking back and forth keeps them).
const KEEP: f32 = 2.0 * SQUARE;

/// A tuft as the GPU takes it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Instance {
    pos: [f32; 3],
    /// The ground's normal x, z and (both unorm, 0.5 = 0), the size, the rank.
    shape: [u8; 4],
    ground: [u8; 4],
    light: [u8; 4],
}

impl Instance {
    fn of(t: &Tuft) -> Self {
        let s = |v: f32| ((v * 0.5 + 0.5) * 255.0 + 0.5) as u8;
        let u = |v: f32| (v * 255.0) as u8;
        let [r, g, b] = t.ground;
        let [lr, lg, lb] = t.light;
        Self {
            pos: t.pos.into(),
            shape: [s(t.normal.x), s(t.normal.z), u(t.size), u(t.rank)],
            ground: [r, g, b, 255],
            light: [lr, lg, lb, 255],
        }
    }
}

/// How much of the places grows at distance `d` (zone.wgsl grass_keep is the same).
fn keep(l: Level, d: f32) -> f32 {
    let t = ((d - 0.3 * l.range) / (0.6 * l.range)).clamp(0.0, 1.0);
    l.density * (1.0 - 0.75 * t * t * (3.0 - 2.0 * t))
}

/// How many of `ranks` (ascending) grow with keep `k`.
fn prefix(ranks: &[u8], k: f32) -> u32 {
    ranks.partition_point(|&r| r as f32 / 255.0 <= k) as u32
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    /// Density, range, height, sway (0 still).
    info: [f32; 4],
}

type Key = (i32, i32);
/// A square's box and its tufts.
type Made = (Key, Vec<Instance>);

struct Square {
    buf: Option<wgpu::Buffer>,
    ranks: Vec<u8>,
    lo: Vec3,
    hi: Vec3,
}

/// The field's worker: it ends when the sender is dropped.
struct Worker {
    ask: mpsc::Sender<Key>,
    made: mpsc::Receiver<Made>,
}

pub struct Grass {
    scene: u16,
    level: Level,
    worker: Worker,
    asked: HashMap<Key, ()>,
    squares: HashMap<Key, Square>,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    indices: wgpu::Buffer,
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("grass"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

/// The grass's group 2 layout and its pipeline over the scene's globals and texture groups (zone.wgsl fs_grass).
pub fn pipeline(
    device: &wgpu::Device,
    globals: &wgpu::BindGroupLayout,
    texture: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("grass"),
        source: wgpu::ShaderSource::Wgsl(include_str!("zone.wgsl").into()),
    });
    let own = layout(device);
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("grass"),
        bind_group_layouts: &[Some(globals), Some(texture), Some(&own)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("grass"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_grass"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Unorm8x4, 3 => Unorm8x4],
            })],
        },
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: super::DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_grass"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    });
    (own, pipeline)
}

/// The pass the grass draws in, over the opaque scenery. It borrows the views only.
pub fn pass_over<'a>(
    color: &'a [Option<wgpu::RenderPassColorAttachment<'a>>; 1],
    depth: &'a wgpu::TextureView,
) -> wgpu::RenderPassDescriptor<'a> {
    wgpu::RenderPassDescriptor {
        label: Some("grass"),
        color_attachments: color,
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    }
}

/// A tuft's blades, each of five corners (two pairs up the blade and its tip).
const BLADES: u16 = 5;
const BLADE: [u16; 9] = [0, 1, 2, 2, 1, 3, 2, 3, 4];

fn indices() -> Vec<u16> {
    (0..BLADES).flat_map(|b| BLADE.map(|i| b * 5 + i)).collect()
}

/// The worker's loop: the field first (`load` reads it), then a square an ask. Returns when the asker is gone.
fn work(load: impl FnOnce() -> anyhow::Result<Field>, ask: mpsc::Receiver<Key>, made: mpsc::Sender<Made>) {
    let field = match load() {
        Ok(f) => f,
        Err(e) => {
            log::warn!("grass: {e:#}");
            Field::default()
        }
    };
    while let Ok(key) = ask.recv() {
        let tufts = field.square(key.0, key.1).iter().map(Instance::of).collect();
        if made.send((key, tufts)).is_err() {
            return;
        }
    }
}

impl Grass {
    /// For scene `scene`; `load` builds its field on the worker.
    pub fn new(
        gpu: &Gpu,
        (layout, pipeline): (wgpu::BindGroupLayout, wgpu::RenderPipeline),
        scene: u16,
        level: Level,
        load: impl FnOnce() -> anyhow::Result<Field> + Send + 'static,
    ) -> Self {
        let (ask, asks) = mpsc::channel();
        let (send, made) = mpsc::channel();
        std::thread::spawn(move || work(load, asks, send));
        let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grass"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grass"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let list = indices();
        let indices = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grass blades"),
            size: (list.len() as u64 * 2).next_multiple_of(4),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut bytes = bytemuck::cast_slice::<u16, u8>(&list).to_vec();
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        gpu.queue.write_buffer(&indices, 0, &bytes);
        let worker = Worker { ask, made };
        Self { scene, level, worker, asked: HashMap::new(), squares: HashMap::new(), pipeline, uniform, group, indices }
    }

    /// Made for this scene and level (a level change keeps the squares: they hold every rank).
    pub fn matches(&self, scene: u16) -> bool {
        self.scene == scene
    }

    pub fn set_level(&mut self, level: Level) {
        self.level = level;
    }

    /// The squares in reach of `eye`, nearest first, with their distance.
    fn reach(&self, eye: Vec3) -> Vec<(f32, Key)> {
        let r = self.level.range;
        let span = |v: f32| ((v - r) / SQUARE).floor() as i32..=((v + r) / SQUARE).floor() as i32;
        let mut out: Vec<(f32, Key)> = span(eye.z)
            .flat_map(|z| span(eye.x).map(move |x| (x, z)))
            .map(|k| (distance(k, eye), k))
            .filter(|(d, _)| *d < r)
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        out
    }

    /// A frame: squares made come up (`UPLOADS` of them), missing ones are asked for, far ones let go. `wait`: until
    /// all in reach are there (the shot tools). `sway` 0 (still) to 1.
    pub fn update(&mut self, gpu: &Gpu, eye: Vec3, sway: f32, wait: bool) {
        let want = self.reach(eye);
        self.squares.retain(|k, _| distance(*k, eye) < self.level.range + KEEP);
        let (mut asking, mut taken) = (want.iter().map(|w| w.1), 0);
        let mut next = None;
        loop {
            while self.asked.len() < IN_FLIGHT {
                next = next.or_else(|| asking.find(|k| !self.squares.contains_key(k) && !self.asked.contains_key(k)));
                let Some(k) = next.take() else { break };
                if self.worker.ask.send(k).is_err() {
                    break;
                }
                self.asked.insert(k, ());
            }
            if wait && self.asked.is_empty() {
                break;
            }
            let got = if wait { self.worker.made.recv().ok() } else { self.worker.made.try_recv().ok() };
            let Some((k, tufts)) = got else { break };
            self.asked.remove(&k);
            self.squares.insert(k, Square::new(gpu, &tufts));
            taken += 1;
            if !wait && taken >= UPLOADS {
                break;
            }
        }
        let info = [self.level.density, self.level.range, HEIGHT, sway];
        gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&Uniform { info }));
    }

    /// The squares in view, with how many of their tufts draw.
    fn shown(&self, view_proj: Mat4, eye: Vec3) -> Vec<(&Square, u32)> {
        let planes = frustum(view_proj);
        self.reach(eye)
            .into_iter()
            .filter_map(|(d, k)| {
                let s = self.squares.get(&k)?;
                s.buf.as_ref()?;
                let n = prefix(&s.ranks, keep(self.level, d));
                (n > 0 && planes.iter().all(|p| in_front(*p, s.lo, s.hi))).then_some((s, n))
            })
            .collect()
    }

    /// Draws into a pass with the globals in group 0 and a plain white texture in group 1.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, view_proj: Mat4, eye: Vec3) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(2, &self.group, &[]);
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        for (s, n) in self.shown(view_proj, eye) {
            let Some(buf) = &s.buf else { continue };
            pass.set_vertex_buffer(0, buf.slice(..));
            pass.draw_indexed(0..BLADES as u32 * BLADE.len() as u32, 0, 0..n);
        }
    }

    /// Squares and tufts held, and tufts a frame draws (diagnostics).
    pub fn stats(&self, view_proj: Mat4, eye: Vec3) -> (usize, usize, u32) {
        let held = self.squares.values().map(|s| s.ranks.len()).sum();
        (self.squares.len(), held, self.shown(view_proj, eye).iter().map(|s| s.1).sum())
    }
}

impl Square {
    fn new(gpu: &Gpu, tufts: &[Instance]) -> Self {
        let buf = (!tufts.is_empty()).then(|| {
            let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("grass square"),
                size: std::mem::size_of_val(tufts) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.queue.write_buffer(&buf, 0, bytemuck::cast_slice(tufts));
            buf
        });
        // A blade reaches its height up (y points down) and leans about as far aside.
        let margin = Vec3::splat(2.0 * HEIGHT);
        let points = || tufts.iter().map(|t| Vec3::from(t.pos));
        let lo = points().fold(Vec3::splat(f32::MAX), Vec3::min) - margin;
        let hi = points().fold(Vec3::splat(f32::MIN), Vec3::max) + margin;
        Self { buf, ranks: tufts.iter().map(|t| t.shape[3]).collect(), lo, hi }
    }
}

/// From the eye to a square's nearest point, over the ground.
fn distance((x, z): Key, eye: Vec3) -> f32 {
    let gap = |k: i32, v: f32| (k as f32 * SQUARE - v).max(v - (k + 1) as f32 * SQUARE).max(0.0);
    gap(x, eye.x).hypot(gap(z, eye.z))
}

/// The left, right, bottom, top and near planes (wgpu's clip space), inside positive.
fn frustum(m: Mat4) -> [Vec4; 5] {
    let [x, y, z, w] = [m.row(0), m.row(1), m.row(2), m.row(3)];
    [w + x, w - x, w + y, w - y, z]
}

/// Whether any of the box lies on the plane's inside.
fn in_front(p: Vec4, lo: Vec3, hi: Vec3) -> bool {
    let n = p.truncate();
    let far = Vec3::select(n.cmpge(Vec3::ZERO), hi, lo);
    n.dot(far) + p.w >= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: Level = Level { density: 0.5, range: 48.0 };

    #[test]
    fn levels() {
        assert_eq!(level(0), None);
        let all: Vec<_> = (1..=3).filter_map(level).collect();
        assert!(all.windows(2).all(|w| w[0].density < w[1].density && w[0].range < w[1].range));
    }

    /// A short draw distance (the Clipping option) holds the range; none or a longer one leaves it.
    #[test]
    fn range_within_draw_distance() {
        assert_eq!(L.within(43.0), Level { range: 43.0, ..L });
        assert_eq!((L.within(0.0), L.within(302.0)), (L, L));
    }

    #[test]
    fn keep_falls_with_distance() {
        assert_eq!(keep(L, 0.0), 0.5);
        assert!((keep(L, 48.0) - 0.125).abs() < 1e-6);
        assert!((0..48).all(|d| keep(L, d as f32) >= keep(L, d as f32 + 1.0)));
        let ranks = [0, 50, 100, 200, 255];
        assert_eq!([0.0, 0.2, 0.5, 1.0].map(|k| prefix(&ranks, k)), [1, 2, 3, 5]);
    }

    #[test]
    fn distances() {
        assert_eq!(distance((0, 0), Vec3::new(8.0, 5.0, 8.0)), 0.0);
        assert_eq!(distance((1, 0), Vec3::new(13.0, 5.0, 8.0)), 3.0);
        assert_eq!(distance((-1, -1), Vec3::new(3.0, 0.0, 4.0)), 5.0);
    }

    #[test]
    fn boxes_in_view() {
        let (eye, target, up) = (Vec3::ZERO, Vec3::Z, Vec3::NEG_Y);
        let vp = crate::render::Camera { jitter: glam::Vec2::ZERO, eye, target, up, fov_y: 1.0 }.view_proj(1.0);
        let see = |at: Vec3| frustum(vp).iter().all(|p| in_front(*p, at - 1.0, at + 1.0));
        assert!(see(Vec3::new(0.0, 0.0, 10.0)) && !see(Vec3::new(0.0, 0.0, -10.0)));
        assert!(!see(Vec3::new(20.0, 0.0, 10.0)) && !see(Vec3::new(0.0, 20.0, 10.0)));
        assert!(see(Vec3::new(6.0, 0.0, 10.0)));
    }

    /// The worker answers each ask once and ends with its asker; a field that fails to load grows nothing.
    #[test]
    fn worker() {
        let (ask, asks) = mpsc::channel();
        let (send, made) = mpsc::channel();
        let t = std::thread::spawn(move || work(|| anyhow::bail!("no file"), asks, send));
        ask.send((1, 2)).unwrap();
        let (k, tufts) = made.recv().unwrap();
        assert!(k == (1, 2) && tufts.is_empty());
        drop(ask);
        t.join().unwrap();
    }

    #[test]
    fn instance_packs() {
        let t = Tuft { pos: Vec3::ONE, normal: Vec3::NEG_Y, rank: 1.0, size: 0.5, ground: [1, 2, 3], light: [4, 5, 6] };
        let i = Instance::of(&t);
        assert_eq!((i.shape, i.ground, i.light), ([128, 128, 127, 255], [1, 2, 3, 255], [4, 5, 6, 255]));
        assert_eq!(std::mem::size_of::<Instance>(), 24);
        assert_eq!(indices().len() as u16, BLADES * BLADE.len() as u16);
    }
}
