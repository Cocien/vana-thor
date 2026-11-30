//! Enhanced Graphics' grass (ours, not retail; config `grass`, Off by default): blades on the zone's ground where
//! grass.rs places them, around the camera, in front of which nothing of the scenery changes. Off, none of this exists.
//!
//! A worker thread reads the zone's file again and builds its ground (nothing is kept from the zone's own load), then
//! makes the squares asked for, nearest first, each once; a square goes to the GPU as one instance buffer and stays
//! until it is out of reach. A frame draws a prefix of each square in view (the tufts are in rank order, so the prefix
//! is a density), thinner with distance; the vertex shader eases what the prefix cuts, so nothing pops. Costs are bound
//! by the range: the squares in it are looked at one by one, nothing else.
//!
//! Each tuft is the blades or a plant of the library (grasslib.rs) by its pick and the plants' shares. A plant with a
//! share is read from the game's files on the worker, once, into its layers of one texture; until it is there (or if
//! it can't be read) the others take its part. A square's buffer holds its blades and then its plants, each in rank
//! order, so both draw as a prefix.

use super::Gpu;
use crate::grass::{Field, SQUARE, Tuft};
use crate::grasslib::{self, COUNT, LAYERS, MIPS, PLANTS, Picture, SIDE, Shares};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc;

/// How a frame's grass looks past its level: the blades' height and width against as made, the sway (0 still, 1) and
/// the light it keeps (1; less on wet ground, rain::grass_light).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub height: f32,
    pub width: f32,
    pub sway: f32,
    pub light: f32,
}

impl Shape {
    /// From the config's percents.
    pub fn of(height: u32, width: u32, sway: f32, light: f32) -> Self {
        let part = |v: u32| (v as f32 / 100.0).clamp(MIN_SIZE, MAX_SIZE);
        Self { height: part(height), width: part(width), sway, light }
    }
}

/// The motion pass's uniform in group 3 (zone.wgsl motion_u; the skinned actors' is the same).
const MOTION_BINDING: u32 = 21;
const MOTION_BYTES: u64 = 208;
/// A gap between two motion frames longer than this (ticks) is no motion: the pass was off meanwhile.
const MOTION_GAP: f32 = 30.0;
const MIN_SIZE: f32 = 0.25;
pub const MAX_SIZE: f32 = 3.0;

/// A level's look: the share of the places grown near by, and how far it reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub density: f32,
    pub range: f32,
}

/// The farthest the config's `grass_range` reaches.
pub const MAX_RANGE: u32 = 128;

/// Config `grass` 1 Low, 2 Medium, 3 High; None off. `range`: config `grass_range`, how far instead of as the level
/// has it (0).
pub fn level(setting: u32, range: u32) -> Option<Level> {
    let level = match setting {
        0 => return None,
        1 => Level { density: 0.25, range: 32.0 },
        2 => Level { density: 0.5, range: 48.0 },
        _ => Level { density: 1.0, range: 64.0 },
    };
    Some(if range == 0 { level } else { Level { range: range.clamp(16, MAX_RANGE) as f32, ..level } })
}

/// The grass as the config has it (`grass`, `grass_range`, `grass_plants`) and the frame's shape of it.
pub struct Look {
    pub setting: u32,
    pub range: u32,
    pub shares: Shares,
    pub shape: Shape,
}

/// What the worker reads from: the scene's ground, once, and a plant's pictures.
pub struct Source {
    pub field: Box<dyn FnOnce() -> anyhow::Result<Field> + Send>,
    pub plant: Box<dyn Fn(usize) -> anyhow::Result<Vec<Picture>> + Send>,
}

impl Source {
    /// Scene `scene` of the game's files.
    pub fn game(index: std::sync::Arc<crate::dat::DatIndex>, scene: u32) -> Self {
        let files = index.clone();
        Self {
            field: Box::new(move || Field::read(&files, scene)),
            plant: Box::new(move |i| grasslib::read(&index, i)),
        }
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
/// What a plant at size 1 stays within, up and aside (the largest it is drawn, zone.wgsl plant_corner).
const PLANT_REACH: f32 = 1.75;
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
    /// RGB, and a plant's layer (255 the blades).
    ground: [u8; 4],
    /// RGB, and the area slot.
    light: [u8; 4],
    lights: [u8; 4],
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
            light: [lr, lg, lb, t.area],
            lights: t.lights,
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
    /// The blades' width (1 as made), the light they keep, the plants' height (1 as made), unused.
    more: [f32; 4],
    /// The plants' width and height by layer.
    sizes: [[f32; 4]; LAYERS],
}

type Key = (i32, i32);

enum Ask {
    Square(Key),
    Plant(usize),
}

/// What the worker made; a plant that can't be read is None.
enum Made {
    Square(Key, Vec<Placed>),
    Plant(usize, Option<Vec<Picture>>),
}

/// A tuft, and what decides its plant (Tuft::pick and `own`, 0..65535).
#[derive(Clone, Copy)]
struct Placed {
    tuft: Instance,
    pick: u16,
    own: u16,
}

impl Placed {
    fn of(t: &Tuft) -> Self {
        let u = |v: f32| (v * 65536.0) as u16;
        Self { tuft: Instance::of(t), pick: u(t.pick), own: u(t.own) }
    }
}

/// What grows: each plant with a share that is there, up to the end of its part of 0..1.
#[derive(Clone, Debug, Default, PartialEq)]
struct Mix(Vec<(f32, usize)>);

impl Mix {
    /// The plants of `shares` that are `there`; none, the blades alone.
    fn of(shares: &Shares, there: impl Fn(usize) -> bool) -> Self {
        let parts: Vec<(usize, f32)> =
            (0..COUNT).filter(|&i| shares[i] > 0 && there(i)).map(|i| (i, shares[i] as f32)).collect();
        let total: f32 = parts.iter().map(|p| p.1).sum();
        if total <= 0.0 {
            return Self(vec![(1.0, 0)]);
        }
        let mut end = 0.0;
        let part = |(i, s): (usize, f32)| {
            end += s / total;
            (end, i)
        };
        Self(parts.into_iter().map(part).collect())
    }

    /// Whether any of it is a plant.
    fn plants(&self) -> bool {
        self.0.iter().any(|p| p.1 != 0)
    }

    /// A tuft's layer: none the blades; nothing at all where a wide plant leaves the place bare.
    fn layer(&self, t: &Placed) -> Option<Option<u8>> {
        let pick = t.pick as f32 / 65536.0;
        let i = self.0.iter().find(|p| pick < p.0).or(self.0.last())?.1;
        if i == 0 {
            return Some(None);
        }
        let p = &PLANTS[i];
        let stands = (t.own as f32) < p.thin() * 65536.0;
        stands.then(|| Some((grasslib::first_layer(i) + t.own as usize % p.pictures()) as u8))
    }
}

struct Square {
    buf: Option<wgpu::Buffer>,
    /// The blades' ranks and the plants', as the buffer has them after one another.
    ranks: [Vec<u8>; 2],
    /// The tufts as their ground has them, for the lamps put into their free light places and for another mix.
    tufts: Vec<Placed>,
    lamps: Vec<Lamp>,
    mix: Mix,
    due: bool,
    lo: Vec3,
    hi: Vec3,
}

/// The field's worker: it ends when the sender is dropped.
struct Worker {
    ask: mpsc::Sender<Ask>,
    made: mpsc::Receiver<Made>,
}

/// A library plant here: not asked for, asked, on the GPU, or not to be had.
#[derive(Clone, Copy, PartialEq)]
enum Plant {
    Unread,
    Asked,
    There,
    Missing,
}

pub struct Grass {
    scene: u16,
    level: Level,
    sway: f32,
    worker: Worker,
    asked: HashMap<Key, ()>,
    squares: HashMap<Key, Square>,
    pipes: Pipes,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    motion_uniform: wgpu::Buffer,
    motion_group: wgpu::BindGroup,
    /// The last motion frame: the clock it moved from and the clock it was drawn at.
    motion: std::cell::Cell<Option<(f32, f32)>>,
    /// The lamps lit (position, table slot).
    lamps: Vec<(Vec3, u32)>,
    indices: wgpu::Buffer,
    shares: Shares,
    plants: [Plant; COUNT],
    mix: Mix,
    /// The plants' pictures, made with the first plant there (a clear texel in their place before).
    art: Option<wgpu::Texture>,
    sampler: wgpu::Sampler,
}

/// One uniform at `binding`; `art`: the plants' texture and its sampler after it too.
fn layout(device: &wgpu::Device, binding: u32, art: bool) -> wgpu::BindGroupLayout {
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let uniform = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let texture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let entries = [
        entry(binding, wgpu::ShaderStages::VERTEX_FRAGMENT, uniform),
        entry(binding + 1, wgpu::ShaderStages::FRAGMENT, texture),
        entry(binding + 2, wgpu::ShaderStages::FRAGMENT, sampler),
    ];
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("grass"),
        entries: if art { &entries } else { &entries[..1] },
    })
}

/// The plants' texture array, `layers` of `side` and its mips.
fn art_texture(gpu: &Gpu, side: u32, layers: u32, mips: u32) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("grass plants"),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: layers },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Group 2: the uniform and the plants' texture.
fn group(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    art: &wgpu::Texture,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let view = art.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("grass"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

/// The grass's group 2 layout, its pipeline over the scene's globals and texture groups (zone.wgsl fs_grass), and the
/// upscaler's motion of its sway (vs_grass_motion): of the blades and of the plants.
#[derive(Clone)]
pub struct Pipes {
    layout: wgpu::BindGroupLayout,
    motion_layout: wgpu::BindGroupLayout,
    draw: [wgpu::RenderPipeline; 2],
    motion: [wgpu::RenderPipeline; 2],
}

const ATTRIBUTES: [wgpu::VertexAttribute; 5] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Unorm8x4, 3 => Unorm8x4, 4 => Uint8x4];

pub fn pipes(
    device: &wgpu::Device,
    globals: &wgpu::BindGroupLayout,
    texture: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> Pipes {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("grass"),
        source: wgpu::ShaderSource::Wgsl(include_str!("zone.wgsl").into()),
    });
    let (own, motion_layout) = (layout(device, 0, true), layout(device, MOTION_BINDING, false));
    let make = |name: &str, layouts: &[Option<&wgpu::BindGroupLayout>], entry: [&str; 2], format, motion: bool| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(name),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: layouts,
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(entry[0]),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &ATTRIBUTES,
                })],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: super::DEPTH_FORMAT,
                depth_write_enabled: Some(!motion),
                depth_compare: Some(if motion {
                    wgpu::CompareFunction::LessEqual
                } else {
                    wgpu::CompareFunction::Less
                }),
                stencil: Default::default(),
                // Over its own depth (the same corners, through another shader); no more, or a blade behind shows.
                bias: if motion {
                    wgpu::DepthBiasState { constant: -4, slope_scale: 0.0, clamp: 0.0 }
                } else {
                    Default::default()
                },
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(entry[1]),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let draw = [["vs_grass", "fs_grass"], ["vs_plant", "fs_plant"]]
        .map(|e| make("grass", &[Some(globals), Some(texture), Some(&own)], e, format, false));
    let layouts = [Some(globals), None, Some(&own), Some(&motion_layout)];
    let motion = [["vs_grass_motion", "fs_motion"], ["vs_plant_motion", "fs_plant_motion"]]
        .map(|e| make("grass motion", &layouts, e, super::upscale::OBJECT_MOTION_FORMAT, true));
    Pipes { layout: own, motion_layout, draw, motion }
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

/// A plant's two crossed quads (each its picture).
const PLANT: [u16; 12] = [0, 1, 2, 2, 1, 3, 4, 5, 6, 6, 5, 7];

/// The blades' indices, then the plant's.
fn indices() -> Vec<u16> {
    (0..BLADES).flat_map(|b| BLADE.map(|i| b * 5 + i)).chain(PLANT).collect()
}

/// The worker's loop: the field first, then a square or a plant an ask. Returns when the asker is gone.
fn work(source: Source, ask: mpsc::Receiver<Ask>, made: mpsc::Sender<Made>) {
    let field = match (source.field)() {
        Ok(f) => f,
        Err(e) => {
            log::warn!("grass: {e:#}");
            Field::default()
        }
    };
    // The squares go before the plants: blades stand while those are read.
    let (mut squares, mut plants) = (VecDeque::new(), VecDeque::new());
    loop {
        let idle = squares.is_empty() && plants.is_empty();
        let first = if idle { ask.recv().ok() } else { None };
        if idle && first.is_none() {
            return;
        }
        for a in first.into_iter().chain(ask.try_iter()) {
            match a {
                Ask::Square(_) => squares.push_back(a),
                Ask::Plant(_) => plants.push_back(a),
            }
        }
        let Some(a) = squares.pop_front().or_else(|| plants.pop_front()) else { continue };
        let done = match a {
            Ask::Square(key) => Made::Square(key, field.square(key.0, key.1).iter().map(Placed::of).collect()),
            Ask::Plant(i) => {
                let art = (source.plant)(i).inspect_err(|e| log::warn!("grass: {e:#}")).ok();
                Made::Plant(i, art.filter(|a| a.len() == PLANTS[i].pictures()))
            }
        };
        if made.send(done).is_err() {
            return;
        }
    }
}

impl Grass {
    /// For scene `scene`, read from `source` on the worker.
    pub fn new(gpu: &Gpu, pipes: Pipes, scene: u16, level: Level, source: Source) -> Self {
        let (ask, asks) = mpsc::channel();
        let (send, made) = mpsc::channel();
        std::thread::spawn(move || work(source, asks, send));
        let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grass"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("grass plants"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let group = group(gpu, &pipes.layout, &uniform, &art_texture(gpu, 1, 1, 1), &sampler);
        let motion_uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grass motion"),
            size: MOTION_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let motion_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grass motion"),
            layout: &pipes.motion_layout,
            entries: &[wgpu::BindGroupEntry { binding: MOTION_BINDING, resource: motion_uniform.as_entire_binding() }],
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
        Self {
            scene,
            level,
            sway: 0.0,
            worker,
            asked: HashMap::new(),
            squares: HashMap::new(),
            pipes,
            uniform,
            group,
            motion_uniform,
            motion_group,
            motion: Default::default(),
            lamps: Vec::new(),
            indices,
            shares: grasslib::DEFAULT,
            plants: [Plant::Unread; COUNT],
            mix: Mix::of(&grasslib::DEFAULT, |i| i == 0),
            art: None,
            sampler,
        }
    }

    /// The plants' shares: those that need reading are asked for, and the squares take the mix at the next updates.
    pub fn set_shares(&mut self, shares: Shares) {
        self.shares = shares;
        for (i, p) in self.plants.iter_mut().enumerate().skip(1) {
            if shares[i] > 0 && *p == Plant::Unread && self.worker.ask.send(Ask::Plant(i)).is_ok() {
                *p = Plant::Asked;
            }
        }
        self.mix_now();
    }

    /// The mix of the plants that are there; the squares take a new one at the next updates.
    fn mix_now(&mut self) {
        let mix = Mix::of(&self.shares, |i| i == 0 || self.plants[i] == Plant::There);
        if mix != self.mix {
            self.mix = mix;
            for s in self.squares.values_mut() {
                s.due = true;
            }
        }
    }

    /// Plant `i`'s pictures into its layers (none: it can't be had).
    fn take_plant(&mut self, gpu: &Gpu, i: usize, art: Option<Vec<Picture>>) {
        let Some(art) = art else {
            self.plants[i] = Plant::Missing;
            return;
        };
        let texture = self.art.get_or_insert_with(|| {
            let t = art_texture(gpu, SIDE, LAYERS as u32, MIPS);
            self.group = group(gpu, &self.pipes.layout, &self.uniform, &t, &self.sampler);
            t
        });
        for (k, picture) in art.iter().enumerate() {
            for (mip, data) in picture.iter().enumerate().take(MIPS as usize) {
                let side = SIDE >> mip;
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: mip as u32,
                        origin: wgpu::Origin3d { x: 0, y: 0, z: (grasslib::first_layer(i) + k) as u32 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    data,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(side * 4),
                        rows_per_image: Some(side),
                    },
                    wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
                );
            }
        }
        self.plants[i] = Plant::There;
        self.mix_now();
    }

    /// The plants that are there, by PLANTS' index (tests).
    #[cfg(test)]
    pub fn there(&self) -> Vec<usize> {
        (0..COUNT).filter(|&i| self.plants[i] == Plant::There).collect()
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
    /// all in reach are there (the shot tools).
    pub fn update(&mut self, gpu: &Gpu, eye: Vec3, shape: Shape, wait: bool) {
        self.sway = shape.sway;
        let want = self.reach(eye);
        self.squares.retain(|k, _| distance(*k, eye) < self.level.range + KEEP);
        let (mut asking, mut taken) = (want.iter().map(|w| w.1), 0);
        let mut next = None;
        loop {
            while self.asked.len() < IN_FLIGHT {
                next = next.or_else(|| asking.find(|k| !self.squares.contains_key(k) && !self.asked.contains_key(k)));
                let Some(k) = next.take() else { break };
                if self.worker.ask.send(Ask::Square(k)).is_err() {
                    break;
                }
                self.asked.insert(k, ());
            }
            if wait && self.asked.is_empty() && !self.plants.contains(&Plant::Asked) {
                break;
            }
            let got = if wait { self.worker.made.recv().ok() } else { self.worker.made.try_recv().ok() };
            match got {
                Some(Made::Square(k, tufts)) => {
                    self.asked.remove(&k);
                    let lamps = near_lamps(k, &self.lamps);
                    self.squares.insert(k, Square::new(gpu, tufts, lamps, &self.mix));
                }
                Some(Made::Plant(i, art)) => self.take_plant(gpu, i, art),
                None => break,
            }
            taken += 1;
            if !wait && taken >= UPLOADS {
                break;
            }
        }
        // Lamps coming on or going out, and another mix of plants, reach a few squares a frame.
        let due = if wait { usize::MAX } else { UPLOADS };
        for (k, s) in self.squares.iter_mut().filter(|(_, s)| s.due).take(due) {
            s.take(gpu, near_lamps(*k, &self.lamps), &self.mix);
        }
        let info = [self.level.density, self.level.range, HEIGHT * shape.height, shape.sway];
        let more = [shape.width, shape.light, shape.height, 0.0];
        let sizes = plant_sizes();
        gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&Uniform { info, more, sizes }));
    }

    /// The squares in view, with how many of their blades and of their plants draw.
    fn shown(&self, view_proj: Mat4, eye: Vec3) -> Vec<(&Square, [u32; 2])> {
        let planes = frustum(view_proj);
        self.reach(eye)
            .into_iter()
            .filter_map(|(d, k)| {
                let s = self.squares.get(&k)?;
                s.buf.as_ref()?;
                let n = s.ranks.each_ref().map(|r| prefix(r, keep(self.level, d)));
                (n != [0; 2] && planes.iter().all(|p| in_front(*p, s.lo, s.hi))).then_some((s, n))
            })
            .collect()
    }

    /// Draws into a pass with the globals in group 0 and a plain white texture in group 1.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, view_proj: Mat4, eye: Vec3) {
        self.draw_with(pass, &self.pipes.draw, view_proj, eye);
    }

    /// The upscaler's motion of the swaying blades at clock `now`, into its pass with the globals in group 0; none
    /// while they stand still.
    pub fn draw_motion(
        &self,
        gpu: &Gpu,
        pass: &mut wgpu::RenderPass,
        target: &super::upscale::MotionTarget,
        now: f32,
        (view_proj, eye): (Mat4, Vec3),
    ) {
        if self.sway <= 0.0 {
            self.motion.set(None);
            return;
        }
        let last = motion_start(self.motion.get(), now);
        self.motion.set(Some((last, now)));
        let mut u = Vec::with_capacity(MOTION_BYTES as usize / 4);
        u.extend_from_slice(&target.vp.to_cols_array());
        u.extend_from_slice(&target.prev_vp.to_cols_array());
        u.extend_from_slice(&[target.size[0] as f32, target.size[1] as f32, last, 0.0]);
        u.extend_from_slice(&Mat4::IDENTITY.to_cols_array());
        gpu.queue.write_buffer(&self.motion_uniform, 0, bytemuck::cast_slice(&u));
        pass.set_bind_group(3, &self.motion_group, &[]);
        self.draw_with(pass, &self.pipes.motion, view_proj, eye);
    }

    /// The clock the last motion frame moved from (tests).
    #[cfg(test)]
    pub fn motion_from(&self) -> Option<f32> {
        self.motion.get().map(|m| m.0)
    }

    /// The lamps lit now; the squares take theirs at the next update.
    pub fn set_lamps(&mut self, lamps: &[(Vec3, u32)]) {
        if self.lamps != lamps {
            self.lamps = lamps.to_vec();
            for s in self.squares.values_mut() {
                s.due = true;
            }
        }
    }

    fn draw_with(&self, pass: &mut wgpu::RenderPass, pipes: &[wgpu::RenderPipeline; 2], view_proj: Mat4, eye: Vec3) {
        pass.set_bind_group(2, &self.group, &[]);
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        let shown = self.shown(view_proj, eye);
        let blades = BLADES as u32 * BLADE.len() as u32;
        for (kind, list) in [0..blades, blades..blades + PLANT.len() as u32].into_iter().enumerate() {
            let mut set = false;
            for (s, n) in shown.iter().filter(|(_, n)| n[kind] > 0) {
                let Some(buf) = &s.buf else { continue };
                if !std::mem::replace(&mut set, true) {
                    pass.set_pipeline(&pipes[kind]);
                }
                let from = if kind == 0 { 0 } else { s.ranks[0].len() * std::mem::size_of::<Instance>() };
                pass.set_vertex_buffer(0, buf.slice(from as u64..));
                pass.draw_indexed(list.clone(), 0, 0..n[kind]);
            }
        }
    }

    /// Squares and tufts held, and tufts a frame draws (diagnostics).
    pub fn stats(&self, view_proj: Mat4, eye: Vec3) -> (usize, usize, u32) {
        let held = self.squares.values().map(|s| s.ranks.iter().map(Vec::len).sum::<usize>()).sum();
        (self.squares.len(), held, self.shown(view_proj, eye).iter().map(|s| s.1.iter().sum::<u32>()).sum())
    }
}

impl Square {
    fn new(gpu: &Gpu, tufts: Vec<Placed>, lamps: Vec<Lamp>, mix: &Mix) -> Self {
        let buf = (!tufts.is_empty()).then(|| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("grass square"),
                size: (tufts.len() * std::mem::size_of::<Instance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let mut s = Self {
            buf,
            ranks: Default::default(),
            tufts,
            lamps,
            mix: mix.clone(),
            due: false,
            lo: Vec3::ZERO,
            hi: Vec3::ZERO,
        };
        s.fill(gpu);
        s
    }

    /// The lamps near it into its tufts' free light places, and the mix into what they are.
    fn take(&mut self, gpu: &Gpu, lamps: Vec<Lamp>, mix: &Mix) {
        self.due = false;
        if lamps == self.lamps && *mix == self.mix {
            return;
        }
        (self.lamps, self.mix) = (lamps, mix.clone());
        self.fill(gpu);
    }

    /// The buffer, from the tufts, the lamps and the mix.
    fn fill(&mut self, gpu: &Gpu) {
        // A blade reaches its height up (y points down) and leans about as far aside.
        let reach = if self.mix.plants() { PLANT_REACH } else { 2.0 * HEIGHT };
        let margin = Vec3::splat(reach * MAX_SIZE);
        let points = || self.tufts.iter().map(|t| Vec3::from(t.tuft.pos));
        self.lo = points().fold(Vec3::splat(f32::MAX), Vec3::min) - margin;
        self.hi = points().fold(Vec3::splat(f32::MIN), Vec3::max) + margin;
        let (list, ranks) = arrange(&self.tufts, &self.lamps, &self.mix);
        self.ranks = ranks;
        if let Some(b) = self.buf.as_ref().filter(|_| !list.is_empty()) {
            gpu.queue.write_buffer(b, 0, bytemuck::cast_slice(&list));
        }
    }
}

/// The blades and then the plants of `tufts` (each still lowest rank first), lit, with the two's ranks.
fn arrange(tufts: &[Placed], lamps: &[Lamp], mix: &Mix) -> (Vec<Instance>, [Vec<u8>; 2]) {
    let (mut blades, mut plants) = (Vec::new(), Vec::new());
    for p in tufts {
        let Some(layer) = mix.layer(p) else { continue };
        let mut t = p.tuft;
        t.lights = with_lamps(t.lights, Vec3::from(t.pos), lamps);
        match layer {
            None => blades.push(t),
            Some(l) => {
                t.ground[3] = l;
                plants.push(t);
            }
        }
    }
    let ranks = |l: &[Instance]| l.iter().map(|t| t.shape[3]).collect::<Vec<u8>>();
    let both = [ranks(&blades), ranks(&plants)];
    blades.append(&mut plants);
    (blades, both)
}

/// The plants' sizes by layer.
fn plant_sizes() -> [[f32; 4]; LAYERS] {
    let mut out = [[0.0; 4]; LAYERS];
    for (i, p) in PLANTS.iter().enumerate() {
        let first = grasslib::first_layer(i);
        out[first..first + p.pictures()].fill([p.size[0], p.size[1], 0.0, 0.0]);
    }
    out
}

/// A lit lamp: where, and its light slot (+ 1).
type Lamp = (Vec3, u8);

/// The lamps within reach of a square (those whose slot a byte holds), in slot order.
fn near_lamps(k: Key, lamps: &[(Vec3, u32)]) -> Vec<Lamp> {
    let mut near: Vec<Lamp> = lamps
        .iter()
        .filter(|(p, _)| distance(k, *p) < super::LAMP_REACH)
        .filter_map(|(p, slot)| Some((*p, u8::try_from(slot + 1).ok()?)))
        .collect();
    near.sort_by_key(|l| l.1);
    near
}

/// `own` with its free places filled with the lamps nearest the tuft at `at` (the ones it has not already), as
/// render/mod.rs lamp_slots fills the ground's placements.
fn with_lamps(own: [u8; 4], at: Vec3, lamps: &[Lamp]) -> [u8; 4] {
    if lamps.is_empty() || !own.contains(&0) {
        return own;
    }
    let mut near: Vec<(f32, u8)> =
        lamps.iter().filter(|l| !own.contains(&l.1)).map(|l| (l.0.distance(at), l.1)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut more = near.into_iter();
    own.map(|l| if l == 0 { more.next().map_or(0, |n| n.1) } else { l })
}

/// The clock a motion frame at `now` moves from, after the last one (`from`, `at`): that one's clock; a second render of
/// the same tick (a crossfade's capture before the live frame) moves from where the first did; still after a gap.
fn motion_start(last: Option<(f32, f32)>, now: f32) -> f32 {
    match last {
        Some((from, at)) if at == now => from,
        Some((_, at)) if (0.0..MOTION_GAP).contains(&(now - at)) => at,
        _ => now,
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
        assert_eq!((level(0, 0), level(0, 64)), (None, None));
        let all: Vec<_> = (1..=3).filter_map(|s| level(s, 0)).collect();
        assert!(all.windows(2).all(|w| w[0].density < w[1].density && w[0].range < w[1].range));
    }

    /// Range set: that far at any level, held to what it may be.
    #[test]
    fn range_set() {
        let far = |s, r| level(s, r).map(|l| l.range);
        assert_eq!(
            (far(1, 96), far(3, 96), far(3, 1), far(1, 9999)),
            (Some(96.0), Some(96.0), Some(16.0), Some(128.0))
        );
        assert_eq!(level(1, 96).map(|l| l.density), level(1, 0).map(|l| l.density));
    }

    /// A short draw distance (the Clipping option) holds the range; none or a longer one leaves it.
    #[test]
    fn range_within_draw_distance() {
        assert_eq!(L.within(43.0), Level { range: 43.0, ..L });
        assert_eq!((L.within(0.0), L.within(302.0)), (L, L));
    }

    #[test]
    fn sizes() {
        assert_eq!(Shape::of(100, 100, 1.0, 0.5), Shape { height: 1.0, width: 1.0, sway: 1.0, light: 0.5 });
        // A config out of range is held to what the squares' boxes allow for.
        assert_eq!(Shape::of(9999, 0, 0.0, 1.0), Shape { height: MAX_SIZE, width: MIN_SIZE, sway: 0.0, light: 1.0 });
    }

    /// Lamps fill the free light places, the tuft's nearest first; out of the square's reach none.
    #[test]
    fn lamps_fill_free_places() {
        let at = |x: f32| Vec3::new(x, 0.0, 8.0);
        let lamps = near_lamps((0, 0), &[(at(30.0), 5), (at(1.0), 6), (at(40.0), 7), (at(14.0), 8), (at(18.0), 400)]);
        assert_eq!(lamps.iter().map(|l| l.1).collect::<Vec<_>>(), [6, 7, 9]);
        assert_eq!(with_lamps([1, 2, 3, 0], at(14.0), &lamps), [1, 2, 3, 9]);
        assert_eq!(with_lamps([1, 2, 3, 0], at(2.0), &lamps), [1, 2, 3, 7]);
        assert_eq!(with_lamps([9, 0, 0, 0], at(14.0), &lamps), [9, 7, 6, 0]);
        assert_eq!(with_lamps([1, 2, 3, 4], at(1.0), &lamps), [1, 2, 3, 4]);
        assert_eq!(with_lamps([0; 4], at(1.0), &[]), [0; 4]);
    }

    #[test]
    fn motion_history() {
        assert_eq!(motion_start(None, 10.0), 10.0);
        let first = (motion_start(Some((8.0, 9.0)), 10.0), 10.0);
        assert_eq!(first.0, 9.0);
        // The same tick again keeps what it moved from, and the next frame moves from that tick.
        assert_eq!(motion_start(Some(first), 10.0), 9.0);
        assert_eq!(motion_start(Some((9.0, 10.0)), 11.0), 10.0);
        // A gap, or a clock that went back, is no motion.
        assert_eq!((motion_start(Some(first), 100.0), motion_start(Some(first), 5.0)), (100.0, 5.0));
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
        let source = Source {
            field: Box::new(|| anyhow::bail!("no file")),
            plant: Box::new(|i| if i == 1 { Ok(vec![vec![]]) } else { anyhow::bail!("no plant") }),
        };
        let t = std::thread::spawn(move || work(source, asks, send));
        ask.send(Ask::Square((1, 2))).unwrap();
        assert!(matches!(made.recv().unwrap(), Made::Square((1, 2), t) if t.is_empty()));
        ask.send(Ask::Plant(1)).unwrap();
        assert!(matches!(made.recv().unwrap(), Made::Plant(1, Some(a)) if a.len() == 1));
        ask.send(Ask::Plant(2)).unwrap();
        assert!(matches!(made.recv().unwrap(), Made::Plant(2, None)));
        drop(ask);
        t.join().unwrap();
    }

    #[test]
    fn instance_packs() {
        let t = Tuft {
            pos: Vec3::ONE,
            normal: Vec3::NEG_Y,
            rank: 1.0,
            size: 0.5,
            ground: [1, 2, 3],
            light: [4, 5, 6],
            lights: [7, 0, 0, 1],
            area: 9,
            pick: 0.5,
            own: 0.25,
        };
        let i = Instance::of(&t);
        assert_eq!((i.shape, i.ground, i.light), ([128, 128, 127, 255], [1, 2, 3, 255], [4, 5, 6, 9]));
        assert_eq!((i.lights, std::mem::size_of::<Instance>()), ([7, 0, 0, 1], 28));
        assert_eq!(indices().len() as u16, BLADES * BLADE.len() as u16 + PLANT.len() as u16);
        let p = Placed::of(&t);
        assert_eq!((p.pick, p.own), (0x8000, 0x4000));
    }

    /// Squares asked for after plants are made first.
    #[test]
    fn squares_before_plants() {
        let (ask, asks) = mpsc::channel();
        let (send, made) = mpsc::channel();
        for a in [Ask::Plant(1), Ask::Plant(2), Ask::Square((0, 0)), Ask::Square((1, 0))] {
            ask.send(a).unwrap();
        }
        drop(ask);
        let source =
            Source { field: Box::new(|| Ok(Field::default())), plant: Box::new(|_| anyhow::bail!("no plant")) };
        work(source, asks, send);
        let got: Vec<_> = made.iter().map(|m| matches!(m, Made::Square(..))).collect();
        assert_eq!(got, [true, true, false, false]);
    }

    fn placed(pick: f32, own: f32, rank: u8) -> Placed {
        let t = Instance {
            pos: [0.0; 3],
            shape: [128, 128, 255, rank],
            ground: [1, 2, 3, 255],
            light: [0; 4],
            lights: [0; 4],
        };
        Placed { tuft: t, pick: (pick * 65535.0) as u16, own: (own * 65535.0) as u16 }
    }

    /// Plants take their shares of the picks, only those that are there; with none, the blades.
    #[test]
    fn mixes() {
        let mut shares = [0; COUNT];
        let blades = Mix(vec![(1.0, 0)]);
        assert_eq!(Mix::of(&shares, |_| true), blades);
        assert_eq!(Mix::of(&grasslib::DEFAULT, |i| i == 0), blades);
        assert!(!blades.plants());
        (shares[0], shares[6], shares[9]) = (50, 25, 25);
        assert_eq!(Mix::of(&shares, |_| true), Mix(vec![(0.5, 0), (0.75, 6), (1.0, 9)]));
        assert_eq!(Mix::of(&shares, |i| i != 6), Mix(vec![(50.0 / 75.0, 0), (1.0, 9)]));
        // A plant alone is there: no blades. Not there: the blades meanwhile.
        shares[0] = 0;
        assert_eq!(Mix::of(&shares, |i| i == 6), Mix(vec![(1.0, 6)]));
        assert_eq!(Mix::of(&shares, |i| i == 0), blades);
    }

    /// A tuft is the plant its pick falls to, one of its pictures; a wide plant leaves places bare.
    #[test]
    fn layers_of_tufts() {
        let mix = Mix(vec![(0.5, 0), (1.0, 6)]);
        let first = grasslib::first_layer(6) as u8;
        assert_eq!(mix.layer(&placed(0.2, 0.9, 0)), Some(None));
        assert_eq!(mix.layer(&placed(0.9, 0.99, 0)), None);
        let got: std::collections::HashSet<_> =
            (0..40).filter_map(|k| mix.layer(&placed(0.9, k as f32 * 0.002, 0))).flatten().collect();
        assert_eq!(got, [first, first + 1].into());
        assert_eq!(mix.layer(&placed(1.0, 0.0, 0)), Some(Some(first)));
    }

    /// Blades then plants, each still in rank order; the blades alone are the tufts as they were.
    #[test]
    fn arranged() {
        let tufts: Vec<_> = (0..200).map(|k| placed(k as f32 * 0.37 % 1.0, k as f32 * 0.01 % 0.1, k as u8)).collect();
        let (list, ranks) = arrange(&tufts, &[], &Mix(vec![(0.5, 0), (1.0, 6)]));
        assert_eq!(list.len(), ranks[0].len() + ranks[1].len());
        assert!(ranks.iter().all(|r| !r.is_empty() && r.is_sorted()));
        let n = ranks[0].len();
        assert!(
            list[..n].iter().all(|t| t.ground[3] == 255) && list[n..].iter().all(|t| (t.ground[3] as usize) < LAYERS)
        );
        let (list, ranks) = arrange(&tufts, &[], &Mix(vec![(1.0, 0)]));
        assert!(ranks[1].is_empty() && list.len() == tufts.len());
        assert!(list.iter().zip(&tufts).all(|(a, b)| bytemuck::bytes_of(a) == bytemuck::bytes_of(&b.tuft)));
    }

    /// Every plant stays within what the squares' boxes allow for (its height and its foot's lift along the steepest
    /// slope that grows it whole; aside it reaches less), and every layer has a size the shader's array holds.
    #[test]
    fn plants_fit() {
        assert!(
            super::plant_sizes()
                .iter()
                .all(|s| s[0] > 0.0 && s[1] > 0.0 && 1.25 * (s[1] + 0.5 * s[0] * 0.37 + 0.02) <= PLANT_REACH)
        );
        let wgsl = include_str!("zone.wgsl");
        assert!(wgsl.contains(&format!("sizes: array<vec4<f32>, {LAYERS}>")), "{LAYERS} layers");
    }
}
