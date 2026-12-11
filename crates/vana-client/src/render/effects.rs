//! Effect elements on the GPU: the per-frame update pass (render/effects.wgsl `update`) over the element
//! buffer, then each live element drawn back to front with its blend mode (FUN_10045950) and its mesh or sprite.
//! Sort keys and expire requests are read back a frame or two late (fx::Effects::take_back).

use super::Put;
use super::{DEPTH_FORMAT, Gpu};
use crate::fx::elem::{BACK_WORDS, OUT_WORDS, PART_WORDS, SLOT_WORDS, w};
use crate::fx::{Draw, Effects, Frame, MAX_ELEMS, MAX_PARTS, Write};
use glam::Mat4;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    time: [f32; 4],
    view: [[f32; 4]; 4],
    view_rot: [[f32; 4]; 4],
    d10: [[f32; 4]; 4],
    d50: [[f32; 4]; 4],
    c10: [[f32; 4]; 4],
    inv_view_rot: [[f32; 4]; 4],
    eye: [f32; 4],
    /// moon phase, weekday, 0, 0
    extra: [f32; 4],
    /// The zone's area light (update op 0x69), 0
    area: [f32; 4],
    /// FUN_100467e0: the background light's travel direction, 1 with a light
    light: [f32; 4],
    /// The two-light mode's second direction (the moon's), 1 in that mode
    light2: [f32; 4],
    /// The scene projection, for update op 0x53's occlusion test against the scene depth.
    proj: [[f32; 4]; 4],
    /// The focal length on the 384-line reference (cam +0x2f4, update op 0x60), whether a scene depth is bound, 0, 0
    screen: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FlareU {
    proj: [[f32; 4]; 4],
    view_rot: [[f32; 4]; 4],
    eye: [f32; 4],
    info: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DrawU {
    proj: [[f32; 4]; 4],
    fog_color: [f32; 4],
    fog: [f32; 4],
    clip: [f32; 4],
    /// "menu    dmgnum" sprites 0..10 ('0'..'9', ':'): UV rect, then (width, height) in units (dmgnum_glyphs).
    glyphs: [[f32; 4]; 22],
    view: [[f32; 4]; 4],
    /// The light colour (eased, x the light scale; w = the light count) and AMBIENT (trunc(min(a, 1) x 128) / 255).
    light_col: [f32; 4],
    ambient: [f32; 4],
    /// The two-light mode's second colour, 1 in that mode.
    light_col2: [f32; 4],
    /// x: the textures' LOD bias (render lod_bias).
    lod: [f32; 4],
}

/// The ground projections' images: 256x256 (FUN_10044270's DAT_1047bb88).
const GP_SIZE: u32 = 256;

/// The depth bias of the effect and shadow draws: retail moves the projection's near and far planes by this much
/// (world units) for them and leaves D3DRS_ZBIAS at 0. The scene object's constructor (FUN_10177d00) sets the
/// projection-bias flag at +0x39598 to 1 and +0x39590 / +0x39594 to 0.0003 (0x399d4952), and nothing clears the flag.
/// With it set, the element draw's state setup (FUN_100467e0) skips ZBIAS 15, keeps the projection at +0x39550 and
/// sets D3DXMatrixPerspectiveFovLH(fovy, aspect, near + 0.0003, far + 0.0003); its end (FUN_100472f0) puts the kept
/// one back. Every element draws inside that pair (the draw wrapper 0x10046070 calls the class's vtable +0x48
/// between them): the CMoDist / VuDist fan (FUN_100426f0) and the MMB meshes (FUN_10040ba0 -> FUN_10183760, which
/// sets no bias of its own) included. The shadow passes (FUN_10184c90, FUN_10184fe0, FUN_10185ca0) take the same
/// projection through FUN_10177420 (+0x39590). The surface comes about 0.3 % of its distance nearer, with no slope
/// term: a sea meets a quay where its plane does. effects.wgsl `to_clip`, shadow.rs `to_clip`, reflect.wgsl `own`.
pub(crate) const PROJ_BIAS: f32 = 0.0003;

/// FUN_10120730 for sprites 0..10 of "menu    dmgnum": the cell's UV rect over its texture and its size,
/// (corner x1 - x0 - 1, corner y2 - y0 - 1) (FUN_1011fa80).
pub fn dmgnum_glyphs(lib: &crate::dat::ui::SpriteLib, tw: f32, th: f32) -> [[f32; 4]; 22] {
    let mut g = [[0.0; 4]; 22];
    for k in 0..11 {
        let Some(c) = lib.sprites.get(k).and_then(|s| s.cells.first()) else { continue };
        let (u, v) = (c.uv[0] as f32, c.uv[1] as f32);
        g[2 * k] = [u / tw, v / th, (u + c.size[0] as f32) / tw, (v + c.size[1] as f32) / th];
        g[2 * k + 1] =
            [(c.corners[1][0] - c.corners[0][0] - 1) as f32, (c.corners[2][1] - c.corners[0][1] - 1) as f32, 0.0, 0.0];
    }
    g
}

/// Instances are element x PER_ELEM + (particle, or the shading variant for meshes).
const PER_ELEM: u32 = 512;

/// The camera matrices of FUN_100691d0 from the view V (MODLOG "Effect generators"), as column-major glam
/// matrices: b90 = rotation only; d50 = world x / z kept as unit axes, V's image of world y kept; d10 = yaw only
/// with world y as view y; c10 = d10 · d50.
pub fn view_set(v: Mat4) -> [Mat4; 4] {
    let mut b90 = v;
    b90.w_axis = glam::Vec4::W;
    let mut d50 = v;
    d50.x_axis = glam::Vec4::new(1.0, 0.0, 0.0, 0.0);
    d50.z_axis = glam::Vec4::new(0.0, 0.0, 1.0, 0.0);
    let mut d10 = v;
    d10.y_axis = glam::Vec4::new(0.0, 1.0, 0.0, 0.0);
    d10.x_axis.y = 0.0;
    d10.z_axis.y = 0.0;
    let c10 = d50 * d10;
    [b90, d10, d50, c10]
}

/// Dither shows as texels whose alpha is a local extreme along both axes: about 20 % of the covered texels in the
/// retail lamp glow 'light', under 10 % in hit sparks drawn with hard steps.
fn dithered(t: &crate::dat::zone::Texture) -> bool {
    let (w, h) = (t.width as usize, t.height as usize);
    let a = |x: usize, y: usize| t.rgba()[(y * w + x) * 4 + 3] as i32;
    let (mut covered, mut extreme) = (0usize, 0usize);
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let c = a(x, y);
            if c == 0 && a(x - 1, y) == 0 && a(x + 1, y) == 0 {
                continue;
            }
            covered += 1;
            if (c - a(x - 1, y)) * (c - a(x + 1, y)) > 0 && (c - a(x, y - 1)) * (c - a(x, y + 1)) > 0 {
                extreme += 1;
            }
        }
    }
    extreme * 100 >= covered * 15
}

/// Not retail: an effect texture dithered between a few alpha levels (DXT1 on / off, DXT3 4-bit; the artists faked
/// soft edges that way) gets its colour spread into the clear texels and its alpha blurred, so glows fade smoothly at
/// today's resolutions. None = leave it as it is.
pub fn soften_alpha(t: &crate::dat::zone::Texture) -> Option<crate::dat::zone::Texture> {
    let (w, h) = (t.width as usize, t.height as usize);
    if w < 4 || h < 4 || t.rgba().len() < w * h * 4 {
        return None;
    }
    let levels: std::collections::BTreeSet<u8> = t.rgba().chunks(4).map(|p| p[3]).collect();
    let clear = t.rgba().chunks(4).filter(|p| p[3] == 0).count();
    if levels.len() > 8 || levels.len() < 2 || clear == 0 || clear == w * h || !dithered(t) {
        return None;
    }
    let mut px = t.rgba().to_vec();
    let at = |x: isize, y: isize| (y.clamp(0, h as isize - 1) as usize * w + x.clamp(0, w as isize - 1) as usize) * 4;
    // Colour into the clear texels, two rings out from the opaque ones.
    let mut filled: Vec<bool> = px.chunks(4).map(|p| p[3] != 0).collect();
    for _ in 0..2 {
        let (src, was) = (px.clone(), filled.clone());
        for y in 0..h as isize {
            for x in 0..w as isize {
                let i = at(x, y);
                if was[i / 4] {
                    continue;
                }
                let (mut sum, mut n) = ([0u32; 3], 0u32);
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    let j = at(x + dx, y + dy);
                    if was[j / 4] {
                        (0..3).for_each(|c| sum[c] += src[j + c] as u32);
                        n += 1;
                    }
                }
                if n > 0 {
                    (0..3).for_each(|c| px[i + c] = (sum[c] / n) as u8);
                    filled[i / 4] = true;
                }
            }
        }
    }
    // Alpha: a 3 x 3 box three times (about 7 x 7, smooth).
    for _ in 0..3 {
        let src = px.clone();
        for y in 0..h as isize {
            for x in 0..w as isize {
                let mut s = 0u32;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        s += src[at(x + dx, y + dy) + 3] as u32;
                    }
                }
                px[at(x, y) + 3] = (s / 9) as u8;
            }
        }
    }
    Some(crate::dat::zone::Texture::new(t.name.clone(), t.format, t.width, t.height, px))
}

/// How far under a ripple layer the layer it is drawn after may lie (Port Bastok's `col1` is 0.03 under `1sea`).
const LAYER_GAP: f32 = 0.1;

/// EffectsGpu::ps2_layers' reorder: each `ripple` directly followed by a layer `under` it swaps with it and loses its
/// depth write (the returned items).
fn ps2_layer_order(
    mut items: Vec<(f32, u32)>,
    ripple: impl Fn(u32) -> bool,
    under: impl Fn(u32, u32) -> bool,
) -> (Vec<(f32, u32)>, Vec<u32>) {
    let mut held = Vec::new();
    let mut i = 0;
    while i + 1 < items.len() {
        let (a, b) = (items[i].1, items[i + 1].1);
        if ripple(a) && under(a, b) {
            items.swap(i, i + 1);
            held.push(a);
            i += 2;
        } else {
            i += 1;
        }
    }
    (items, held)
}

/// FUN_10063c80 (0x10063c89..0x10063cc5): a CMoVuDist's draws each frame. N under 20 as is; from 20 up on a weather
/// generator (+0xde bit 0) N x the weather density (FUN_10002d80) x 0.5, truncated; otherwise N.
fn vu_dist_count(n: u32, weather: bool, density: f32) -> u32 {
    if n < 20 || !weather { n } else { (n as f32 * density * 0.5) as u32 }
}

/// FUN_10045950's blend modes as pipelines: 0 opaque, 1 alpha, 2 additive, 3 darken, 4 subtractive, 5 D3m 'I'
/// (DESTCOLOR / SRCALPHA). None = the mode has no case and keeps the previous element's blend.
fn blend_class(mode: u16, d3m: bool) -> Option<usize> {
    Some(match mode & 0xff {
        0x00 => 0,
        0x03 | 0x44 | 0x64 => 1,
        0x48 | 0x68 => 2,
        0x49 if d3m => 5,
        0x49 => 2,
        0x46 | 0x47 => 3,
        0x41 | 0x42 | 0x43 | 0x62 => 4,
        _ => return None,
    })
}

fn blend_state(class: usize) -> wgpu::BlendState {
    use wgpu::{BlendComponent as C, BlendFactor as F, BlendOperation as O};
    let c = |src, dst, operation| C { src_factor: src, dst_factor: dst, operation };
    let comp = match class {
        0 => c(F::One, F::Zero, O::Add),
        1 => c(F::SrcAlpha, F::OneMinusSrcAlpha, O::Add),
        3 => c(F::Zero, F::OneMinusSrcAlpha, O::Add),
        // With BLENDOP caps: SRCALPHA / ONE, REVSUBTRACT (dst - src a).
        4 => c(F::SrcAlpha, F::One, O::ReverseSubtract),
        5 => c(F::Dst, F::SrcAlpha, O::Add),
        _ => c(F::SrcAlpha, F::One, O::Add),
    };
    wgpu::BlendState { color: comp, alpha: comp }
}

/// CMoDist / CMoVuDist repeats in compute (effects.wgsl "repeats in compute"; ours): per element, the region of the
/// screen both passes touch is loaded once, FUN_100426f0's copy and fan run on it once per repeat, and the fan writes
/// it back. Three layouts keep the resources apart: the region pass writes the indirect arguments the others read, and
/// the write-back draws into the depth the loads read.
/// Bytes of one element's DistIter geometry (effects.wgsl DIST_GEO vec4s).
const DIST_GEO: u64 = 16 * 16;

/// Immutable pipelines and bind group layouts for `DistIter`, shared via `EffectsPipes`.
#[derive(Clone)]
struct DistIterPipes {
    region_layout: wgpu::BindGroupLayout,
    iter_layout: wgpu::BindGroupLayout,
    put_layout: wgpu::BindGroupLayout,
    region: wgpu::ComputePipeline,
    load: wgpu::ComputePipeline,
    copy: wgpu::ComputePipeline,
    fan: wgpu::ComputePipeline,
    /// The write-back (vs_dist_put, fs_dist_put) by z write.
    put: HashMap<bool, wgpu::RenderPipeline>,
}

impl DistIterPipes {
    fn new(
        device: &wgpu::Device,
        dmod: &wgpu::ShaderModule,
        draw_layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> Self {
        let cs = wgpu::ShaderStages::COMPUTE;
        let buf_entry = |binding, vis, ty, dynamic| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vis,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: dynamic, min_binding_size: None },
            count: None,
        };
        let rw = wgpu::BufferBindingType::Storage { read_only: false };
        let job = |vis| buf_entry(2, vis, wgpu::BufferBindingType::Uniform, true);
        let tex_entry = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let region_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects dist region"),
            entries: &[job(cs), buf_entry(6, cs, rw, false), buf_entry(7, cs, rw, false), buf_entry(10, cs, rw, false)],
        });
        let iter_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects dist repeats"),
            entries: &[
                job(cs),
                buf_entry(3, cs, rw, false),
                buf_entry(4, cs, rw, false),
                buf_entry(5, cs, rw, false),
                buf_entry(6, cs, rw, false),
                tex_entry(8, wgpu::TextureSampleType::Float { filterable: false }),
                tex_entry(9, wgpu::TextureSampleType::Float { filterable: false }),
                buf_entry(10, cs, rw, false),
            ],
        });
        let put_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects dist write-back"),
            entries: &[buf_entry(3, wgpu::ShaderStages::FRAGMENT, rw, false)],
        });
        let compute = |entry: &str, layout: &wgpu::BindGroupLayout| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("effects dist"),
                layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: None,
                    bind_group_layouts: &[Some(draw_layout), Some(layout)],
                    immediate_size: 0,
                })),
                module: dmod,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let put_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("effects dist write-back"),
            bind_group_layouts: &[Some(draw_layout), Some(&put_layout)],
            immediate_size: 0,
        });
        let put = [false, true]
            .into_iter()
            .map(|zwrite| {
                let p = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("effects dist write-back"),
                    layout: Some(&put_pipe_layout),
                    vertex: wgpu::VertexState {
                        module: dmod,
                        entry_point: Some("vs_dist_put"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: super::DEPTH_FORMAT,
                        depth_write_enabled: Some(zwrite),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: dmod,
                        entry_point: Some("fs_dist_put"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: None,
                            write_mask: wgpu::ColorWrites::COLOR,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                });
                (zwrite, p)
            })
            .collect();
        let region = compute("dist_region", &region_layout);
        let load = compute("dist_load", &iter_layout);
        let copy = compute("dist_copy", &iter_layout);
        let fan = compute("dist_fan", &iter_layout);
        Self { region_layout, iter_layout, put_layout, region, load, copy, fan, put }
    }
}

struct DistIter {
    pipes: DistIterPipes,
    /// The uniform slot stride (min_uniform_buffer_offset_alignment).
    stride: u32,
    /// Job, region, geometry and indirect-argument slots (the region's and the copy's), one per element index, for
    /// `cap` elements.
    cap: u32,
    jobs: wgpu::Buffer,
    regions: wgpu::Buffer,
    geo: wgpu::Buffer,
    args: wgpu::Buffer,
    /// The 256x256 copy, packed (never cleared).
    copy_buf: wgpu::Buffer,
    /// The screen region's colour and depth for `pixels` pixels.
    pixels: u64,
    /// Bytes of a pixel's colour in `scene`: 4 (RGBA8), or 8 (four halves) on Tone Mapping's float scene
    /// (render/tonemap.rs), so the region written back keeps what is above white.
    colour_bytes: u64,
    scene: wgpu::Buffer,
    depth: wgpu::Buffer,
}

impl DistIter {
    fn new(device: &wgpu::Device, pipes: DistIterPipes, format: wgpu::TextureFormat) -> Self {
        let buf = |label, size: u64, usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
        };
        use wgpu::BufferUsages as U;
        let stride = device.limits().min_uniform_buffer_offset_alignment.max(16);
        Self {
            pipes,
            stride,
            cap: 0,
            jobs: buf("effects dist jobs", stride as u64, U::UNIFORM | U::COPY_DST),
            regions: buf("effects dist regions", 16, U::STORAGE),
            geo: buf("effects dist geometry", DIST_GEO, U::STORAGE),
            args: buf("effects dist args", 32, U::STORAGE | U::INDIRECT),
            copy_buf: buf("effects dist copy", 256 * 256 * 4, U::STORAGE),
            pixels: 0,
            colour_bytes: if format == super::tonemap::HDR_FORMAT { 8 } else { 4 },
            scene: buf("effects dist scene", 8, U::STORAGE),
            depth: buf("effects dist depth", 4, U::STORAGE),
        }
    }

    /// Whether a `size` screen's colour and depth fit one storage binding (the device's limit; Tone Mapping's halves
    /// need twice the colour's). Past it the elements take the render-pass copies instead of the compute iteration.
    fn fits(&self, device: &wgpu::Device, size: [u32; 2]) -> bool {
        let l = device.limits();
        let bytes = size[0] as u64 * size[1] as u64 * self.colour_bytes;
        bytes <= l.max_storage_buffer_binding_size as u64 && bytes <= l.max_buffer_size
    }

    /// Room for `count` elements and a `size` screen; then this frame's bind groups (region, repeats, write-back) over
    /// the scene `color` (read as stored) and `depth`.
    fn groups(
        &mut self,
        device: &wgpu::Device,
        count: u32,
        size: [u32; 2],
        color: &wgpu::Texture,
        depth: &wgpu::TextureView,
    ) -> [wgpu::BindGroup; 3] {
        use wgpu::BufferUsages as U;
        let buf = |label, size: u64, usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
        };
        if count > self.cap {
            let cap = count.next_power_of_two().max(256);
            self.jobs = buf("effects dist jobs", cap as u64 * self.stride as u64, U::UNIFORM | U::COPY_DST);
            self.regions = buf("effects dist regions", cap as u64 * 16, U::STORAGE);
            self.geo = buf("effects dist geometry", cap as u64 * DIST_GEO, U::STORAGE);
            self.args = buf("effects dist args", cap as u64 * 32, U::STORAGE | U::INDIRECT);
            self.cap = cap;
        }
        let pixels = size[0] as u64 * size[1] as u64;
        if pixels > self.pixels {
            self.scene = buf("effects dist scene", pixels * self.colour_bytes, U::STORAGE);
            self.depth = buf("effects dist depth", pixels * 4, U::STORAGE);
            self.pixels = pixels;
        }
        let job = wgpu::BindGroupEntry {
            binding: 2,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.jobs,
                offset: 0,
                size: std::num::NonZeroU64::new(16),
            }),
        };
        fn whole(binding: u32, b: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() }
        }
        let src = color.create_view(&wgpu::TextureViewDescriptor {
            format: Some(color.format().remove_srgb_suffix()),
            ..Default::default()
        });
        let region = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("effects dist region"),
            layout: &self.pipes.region_layout,
            entries: &[job.clone(), whole(6, &self.regions), whole(7, &self.args), whole(10, &self.geo)],
        });
        let iter = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("effects dist repeats"),
            layout: &self.pipes.iter_layout,
            entries: &[
                job,
                whole(3, &self.scene),
                whole(4, &self.depth),
                whole(5, &self.copy_buf),
                whole(6, &self.regions),
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&src) },
                wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(depth) },
                whole(10, &self.geo),
            ],
        });
        let put = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("effects dist write-back"),
            layout: &self.pipes.put_layout,
            entries: &[whole(3, &self.scene)],
        });
        [region, iter, put]
    }
}

/// A pass into the 256x256 distortion copy that keeps what is there (retail never clears DAT_1047bb88).
fn dist_copy_pass<'e>(encoder: &'e mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("effects dist copy"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// A specular binding: (library, texture), cube, CLAMP, MIPFILTER LINEAR.
type SpecKey = ((usize, usize), bool, bool, bool);

/// EffectsGpu::stage_walk's result.
#[derive(Default)]
struct StageWalk {
    /// Stage 0's MIPFILTER LINEAR per element.
    s0_mip: HashMap<u32, bool>,
    /// Each drawn specular element's own binding.
    spec: HashMap<u32, SpecKey>,
    /// For the draws that read stage 2: the binding left there.
    leak: HashMap<u32, Option<SpecKey>>,
    /// Per element: the element that left stage 2 + 1 (0: nothing; group 3 binding 4).
    drawst: Vec<u32>,
}

/// DAT_1047bb88: the distortion draws' 256x256 copy, its view and bind groups.
struct DistCopy {
    _tex: wgpu::Texture,
    view: wgpu::TextureView,
    mirror: wgpu::BindGroup,
    wrap: wgpu::BindGroup,
}

struct GpuMesh {
    vb: wgpu::Buffer,
    /// Texture, vertices, and whether the D3m named a texture for the run (the specular variants).
    groups: Vec<(Option<(usize, usize)>, std::ops::Range<u32>, bool)>,
    mmb: bool,
    dist: Vec<std::ops::Range<u32>>,
    /// Flat (render/reflect.rs is_flat): it may be water, which reflections check per vertex (`water`). Then, in its
    /// own space, the farthest any vertex lies from its origin across x/z (what a sheet of water covers) and the
    /// vertices' mean height (the sheet's plane).
    flat: Option<(f32, f32)>,
    /// The farthest any vertex lies from the mesh's origin, in its own space (the reflection's view test, `may_show`).
    radius: f32,
}

/// The view frustum's side planes and the plane through the eye (clip x, y within -w..w, w >= 0) from the
/// view-projection matrix; no far plane (the effects' projection reaches past the scene's).
fn view_sides(view_proj: Mat4) -> [glam::Vec4; 5] {
    let (x, y, w) = (view_proj.row(0), view_proj.row(1), view_proj.row(3));
    [w + x, w - x, w + y, w - y, w]
}

/// Whether a sphere may reach into the view `view_sides` gives.
fn sphere_in(sides: &[glam::Vec4; 5], centre: glam::Vec3, r: f32) -> bool {
    sides.iter().all(|p| p.truncate().dot(centre) + p.w >= -r * p.truncate().length())
}

/// Whether a mesh element drawn in plain world space (none of the billboard, screen, view-space or base-matrix flags)
/// may cover a pixel: a sphere about its read-back origin of its farthest vertex times its largest scale, doubled (a
/// parent's scale is not read back) and a unit wider (the readback is a frame or two late). An element in any other
/// space, or not read back yet, may. A sheet wholly outside the view draws no pixel, nor does its reflection, whose own
/// pass is the cost (render/reflect.rs FxWater: a river is a hundred sheets).
fn may_show(c: &crate::fx::ElemCpu, radius: f32, sides: &[glam::Vec4; 5]) -> bool {
    let plain = c.flags & (1 | 4 | 8 | 0x6000 | 0x2_0000) == 0;
    let Some(b) = c.back.filter(|_| plain) else { return true };
    sphere_in(sides, b.world, 2.0 * radius * b.scale.abs().max_element() + 1.0)
}

/// Whether an effect mesh (triangle list) lies flat in its own space: nearly all of its area faces straight up or
/// down, as a sheet of sea does. Water reflections (render/reflect.rs) only look at these.
pub fn is_flat(verts: &[crate::fx::lib::MeshVertex]) -> bool {
    let (mut all, mut flat) = (0.0f32, 0.0f32);
    for t in verts.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|v| glam::Vec3::from(v.pos));
        let n = (b - a).cross(c - a);
        let area = n.length();
        all += area;
        if area > 0.0 && n.y.abs() >= 0.95 * area {
            flat += area;
        }
    }
    all > 0.0 && flat >= 0.9 * all
}

/// A staging buffer for the readback and whether it is free (0), copied (1) or mapping (2).
struct Staging {
    buf: wgpu::Buffer,
    state: u8,
    ready: Arc<AtomicBool>,
    words: usize,
}

/// The effects update pass's storage buffers in one stage (Mali's GLES drivers allow 8).
pub const STORAGE_NEEDED: u32 = 8;

/// The keyframe tables as effects.wgsl `keytab` reads them, one storage buffer for both: the number of curves, each
/// curve's (start, count) with the start moved past the table, then the keys (time, value).
fn key_words(desc: &[[u32; 2]], keys: &[[f32; 2]]) -> Vec<u32> {
    let base = 1 + desc.len() as u32;
    let mut w = Vec::with_capacity(2 * (base as usize + keys.len()));
    w.extend([desc.len() as u32, 0]);
    w.extend(desc.iter().flat_map(|&[start, count]| [start + base, count]));
    w.extend(keys.iter().flat_map(|&[t, v]| [t.to_bits(), v.to_bits()]));
    w
}

/// `slot`'s effects pipelines, made on first use; None (logged once) on a GPU short of what they need. The game never
/// gets here with such a GPU (Gpu::with_adapter stops first); headless tools without a window can.
pub fn kept<'a>(
    slot: &'a mut Option<EffectsGpu>,
    gpu: &Gpu,
    format: wgpu::TextureFormat,
) -> Option<&'a mut EffectsGpu> {
    static LOGGED: AtomicBool = AtomicBool::new(false);
    if slot.is_none() {
        match EffectsGpu::new(gpu, format) {
            Ok(eg) => *slot = Some(eg),
            Err(e) => {
                if !LOGGED.swap(true, Ordering::Relaxed) {
                    log::error!("no effects: {e:#}");
                }
                return None;
            }
        }
    }
    slot.as_mut()
}

/// Immutable shader modules, layouts, samplers and compiled pipelines for `EffectsGpu`, cached per
/// `wgpu::TextureFormat` in `render::PipeCache` so `Gpu::warm` compiles them once off the UI thread.
pub struct EffectsPipes {
    update: wgpu::ComputePipeline,
    update_layout: wgpu::BindGroupLayout,
    lamp_pipe: wgpu::ComputePipeline,
    lamp_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    tex_layout: wgpu::BindGroupLayout,
    mesh_pipes: HashMap<(usize, bool), wgpu::RenderPipeline>,
    sprite_pipes: HashMap<usize, wgpu::RenderPipeline>,
    morph_pipes: HashMap<(usize, bool), wgpu::RenderPipeline>,
    ring_pipes: HashMap<(usize, bool), wgpu::RenderPipeline>,
    distmodel_pipes: HashMap<(usize, bool), wgpu::RenderPipeline>,
    distmorph_pipes: HashMap<(usize, bool), wgpu::RenderPipeline>,
    distring_pipes: HashMap<(usize, bool), wgpu::RenderPipeline>,
    spec_pipes: HashMap<(usize, bool), wgpu::RenderPipeline>,
    spec_layout: wgpu::BindGroupLayout,
    spec_samplers: [[wgpu::Sampler; 2]; 2],
    nomip_sampler: wgpu::Sampler,
    copy_pipe: wgpu::RenderPipeline,
    leak_layout: wgpu::BindGroupLayout,
    clamp_sampler: wgpu::Sampler,
    wrap_sampler: wgpu::Sampler,
    dist_pipes: HashMap<bool, wgpu::RenderPipeline>,
    dist_iter: DistIterPipes,
    damv_pipes: HashMap<usize, wgpu::RenderPipeline>,
    copy_sampler: wgpu::Sampler,
    draw_module: wgpu::ShaderModule,
    draw_pipe_layout: wgpu::PipelineLayout,
    squeeze_pipes: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    dist_copy_pipes: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    flare_pipe: wgpu::RenderPipeline,
    glare_pipe: wgpu::RenderPipeline,
    flare_vis: wgpu::ComputePipeline,
    flare_layout: wgpu::BindGroupLayout,
    gp_rt_pipes: HashMap<(usize, bool), wgpu::RenderPipeline>,
    gp_decal_pipes: HashMap<(usize, bool), wgpu::RenderPipeline>,
    trail_layout: wgpu::BindGroupLayout,
    trail_pipe: wgpu::RenderPipeline,
    floor_pipe: Option<wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
}

impl EffectsPipes {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> anyhow::Result<Self> {
        let n = device.limits().max_storage_buffers_per_shader_stage;
        anyhow::ensure!(
            n >= STORAGE_NEEDED,
            "the effects need {STORAGE_NEEDED} storage buffers per shader stage; this GPU has {n}"
        );
        // DIST_HDR: the distortion region's colour as halves (DistIter colour_bytes).
        let consts = format!(
            "{}const DIST_HDR: bool = {};\n",
            crate::fx::elem::wgsl_consts(),
            format == super::tonemap::HDR_FORMAT
        );
        let src = include_str!("effects.wgsl");
        let (compute_src, draw_src) = src.split_once("// ---- Drawing ----").unwrap();
        let cmod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("effects update"),
            source: wgpu::ShaderSource::Wgsl(format!("{consts}{compute_src}").into()),
        });
        let dmod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("effects draw"),
            source: wgpu::ShaderSource::Wgsl(format!("{consts}{draw_src}").into()),
        });
        let storage = |binding, read_only, vis| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vis,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let uniform = |binding, vis| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vis,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let cs = wgpu::ShaderStages::COMPUTE;
        let update_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects update"),
            entries: &[
                uniform(0, cs),
                storage(1, false, cs),
                storage(2, true, cs),
                storage(3, true, cs),
                storage(5, true, cs),
                storage(6, false, cs),
                storage(7, false, cs),
                storage(8, true, cs),
                storage(9, false, cs),
                wgpu::BindGroupLayoutEntry {
                    binding: 10,
                    visibility: cs,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let update = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("effects update"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&update_layout)],
                immediate_size: 0,
            })),
            module: &cmod,
            entry_point: Some("update"),
            compilation_options: Default::default(),
            cache: None,
        });
        let lamp_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects lamps"),
            entries: &[storage(0, false, cs), storage(1, true, cs)],
        });
        let lmod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("effects lamps"),
            source: wgpu::ShaderSource::Wgsl(LAMP_WGSL.into()),
        });
        let lamp_pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("effects lamps"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&lamp_layout)],
                immediate_size: 0,
            })),
            module: &lmod,
            entry_point: Some("copy_lamps"),
            compilation_options: Default::default(),
            cache: None,
        });
        let vs = wgpu::ShaderStages::VERTEX;
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects draw"),
            entries: &[
                uniform(0, wgpu::ShaderStages::VERTEX_FRAGMENT | cs),
                storage(1, true, vs | cs),
                storage(2, true, vs | cs),
                storage(3, true, vs),
                storage(4, true, vs),
                storage(5, true, vs),
                storage(6, true, vs),
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT | cs,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects texture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("effects"),
            bind_group_layouts: &[Some(&draw_layout), Some(&tex_layout)],
            immediate_size: 0,
        });
        let vbuf = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<crate::fx::lib::MeshVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32x2],
        })];
        let pipe_z = |vs_entry: &str,
                      buffers: &[Option<wgpu::VertexBufferLayout>],
                      class: usize,
                      zwrite: bool,
                      compare: wgpu::CompareFunction| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("effects"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &dmod,
                    entry_point: Some(vs_entry),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(zwrite),
                    depth_compare: Some(compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &dmod,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(blend_state(class)),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipe = |vs_entry: &str, buffers: &[Option<wgpu::VertexBufferLayout>], class: usize, zwrite: bool| {
            pipe_z(vs_entry, buffers, class, zwrite, wgpu::CompareFunction::LessEqual)
        };
        let dist_iter = DistIterPipes::new(device, &dmod, &draw_layout, format);
        let tex2d = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let leak_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects stage 2"),
            entries: &[
                tex2d(1),
                tex2d(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                storage(4, true, vs),
            ],
        });
        let flare_layout_draw = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("effects flare draw"),
            bind_group_layouts: &[Some(&draw_layout), Some(&tex_layout), None, Some(&leak_layout)],
            immediate_size: 0,
        });
        let flare_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("effects flare"),
            layout: Some(&flare_layout_draw),
            vertex: wgpu::VertexState {
                module: &dmod,
                entry_point: Some("vs_flare"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &dmod,
                entry_point: Some("fs_flare"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend_state(2)),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let copy_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("effects tint copy"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &dmod,
                entry_point: Some("vs_spec_copy"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &dmod,
                entry_point: Some("fs_spec_copy"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let glare_pipe = pipe_z("vs_glare", &[], 2, false, wgpu::CompareFunction::Always);
        let fmod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("effects flare"),
            source: wgpu::ShaderSource::Wgsl(format!("{consts}{}", include_str!("flare.wgsl")).into()),
        });
        let flare_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects flare"),
            entries: &[
                uniform(0, cs),
                storage(1, true, cs),
                storage(2, true, cs),
                storage(3, false, cs),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: cs,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let flare_vis = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("effects flare"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&flare_layout)],
                immediate_size: 0,
            })),
            module: &fmod,
            entry_point: Some("flare_vis"),
            compilation_options: Default::default(),
            cache: None,
        });
        let mut mesh_pipes = HashMap::new();
        let mut sprite_pipes = HashMap::new();
        let mut morph_pipes = HashMap::new();
        let mut damv_pipes = HashMap::new();
        let mut ring_pipes = HashMap::new();
        let mut distmodel_pipes = HashMap::new();
        let mut distmorph_pipes = HashMap::new();
        let trail_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects trails"),
            entries: &[storage(0, true, vs)],
        });
        let trail_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("effects trails"),
            bind_group_layouts: &[Some(&draw_layout), None, None, Some(&trail_layout)],
            immediate_size: 0,
        });
        let trail_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("effects trail"),
            layout: Some(&trail_pl),
            vertex: wgpu::VertexState {
                module: &dmod,
                entry_point: Some("vs_trail"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &dmod,
                entry_point: Some("fs_trail"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend_state(2)),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let mut distring_pipes = HashMap::new();
        let spec_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects specular"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::Cube,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                tex2d(3),
            ],
        });
        let spec_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("effects specular"),
            bind_group_layouts: &[Some(&draw_layout), Some(&tex_layout), Some(&spec_layout), Some(&leak_layout)],
            immediate_size: 0,
        });
        let spec_pipe = |class: usize, zwrite: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("effects specular"),
                layout: Some(&spec_pipe_layout),
                vertex: wgpu::VertexState {
                    module: &dmod,
                    entry_point: Some("vs_mesh_spec"),
                    compilation_options: Default::default(),
                    buffers: &vbuf,
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(zwrite),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &dmod,
                    entry_point: Some("fs_spec"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(blend_state(class)),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let mut spec_pipes = HashMap::new();
        let gp_pipe = |vs_entry: &str,
                       buffers: &[Option<wgpu::VertexBufferLayout>],
                       class: usize,
                       zwrite: bool,
                       target: wgpu::TextureFormat,
                       mask: wgpu::ColorWrites| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("effects ground projection"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &dmod,
                    entry_point: Some(vs_entry),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(zwrite),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &dmod,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target,
                        blend: Some(blend_state(class)),
                        write_mask: mask,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let dbuf = [Some(wgpu::VertexBufferLayout {
            array_stride: 12,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3],
        })];
        let mut gp_rt_pipes = HashMap::new();
        let mut gp_decal_pipes = HashMap::new();
        let dist_pipes: HashMap<bool, wgpu::RenderPipeline> =
            [false, true].into_iter().map(|z| (z, pipe("vs_dist", &[], 1, z))).collect();
        for class in 0..6 {
            for zwrite in [false, true] {
                mesh_pipes.insert((class, zwrite), pipe("vs_mesh", &vbuf, class, zwrite));
                morph_pipes.insert((class, zwrite), pipe("vs_morph", &[], class, zwrite));
                ring_pipes.insert((class, zwrite), pipe("vs_ring", &[], class, zwrite));
                distmodel_pipes.insert((class, zwrite), pipe("vs_distmodel", &vbuf, class, zwrite));
                distmorph_pipes.insert((class, zwrite), pipe("vs_distmorph", &[], class, zwrite));
                distring_pipes.insert((class, zwrite), pipe("vs_distring", &[], class, zwrite));
                spec_pipes.insert((class, zwrite), spec_pipe(class, zwrite));
                gp_rt_pipes.insert(
                    (class, zwrite),
                    gp_pipe(
                        "vs_mesh_rt",
                        &vbuf,
                        class,
                        zwrite,
                        wgpu::TextureFormat::Rgba8Unorm,
                        wgpu::ColorWrites::ALL,
                    ),
                );
                gp_decal_pipes.insert(
                    (class, zwrite),
                    gp_pipe("vs_decal", &dbuf, class, zwrite, format, wgpu::ColorWrites::COLOR),
                );
            }
            // D3a never writes z (FUN_1003db60).
            sprite_pipes.insert(class, pipe("vs_sprite", &[], class, false));
            damv_pipes.insert(class, pipe("vs_damv", &[], class, false));
        }
        let sampler = super::mip_sampler(device);
        let copy_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("effects scene copy"),
            address_mode_u: wgpu::AddressMode::MirrorRepeat,
            address_mode_v: wgpu::AddressMode::MirrorRepeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let wrap_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("effects scene copy, wrapped"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let clamp_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("effects specular, clamped"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let spec_sampler = |clamp: bool, mip: bool| {
            let a = if clamp { wgpu::AddressMode::ClampToEdge } else { wgpu::AddressMode::Repeat };
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("effects specular"),
                address_mode_u: a,
                address_mode_v: a,
                address_mode_w: a,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                lod_max_clamp: if mip { 32.0 } else { 0.0 },
                ..Default::default()
            })
        };
        let spec_samplers = [
            [spec_sampler(false, false), spec_sampler(false, true)],
            [spec_sampler(true, false), spec_sampler(true, true)],
        ];
        let nomip_sampler = spec_sampler(false, false);
        let floor_pipe = (format == super::tonemap::HDR_FORMAT).then(|| floor_pipeline(device, format));
        let mut squeeze_pipes = HashMap::new();
        let mut dist_copy_pipes = HashMap::new();
        for vf in [format.remove_srgb_suffix(), format] {
            squeeze_pipes.entry(vf).or_insert_with(|| EffectsGpu::squeeze_pipe(device, &tex_layout, vf));
            dist_copy_pipes.entry(vf).or_insert_with(|| Self::build_dist_copy_pipe(device, &dmod, &layout, vf));
        }
        Ok(Self {
            update,
            update_layout,
            lamp_pipe,
            lamp_layout,
            draw_layout,
            tex_layout,
            mesh_pipes,
            sprite_pipes,
            morph_pipes,
            ring_pipes,
            distmodel_pipes,
            distmorph_pipes,
            distring_pipes,
            spec_pipes,
            spec_layout,
            spec_samplers,
            nomip_sampler,
            copy_pipe,
            leak_layout,
            clamp_sampler,
            wrap_sampler,
            dist_pipes,
            dist_iter,
            damv_pipes,
            copy_sampler,
            draw_module: dmod,
            draw_pipe_layout: layout,
            squeeze_pipes,
            dist_copy_pipes,
            flare_pipe,
            glare_pipe,
            flare_vis,
            flare_layout,
            gp_rt_pipes,
            gp_decal_pipes,
            trail_layout,
            trail_pipe,
            floor_pipe,
            sampler,
        })
    }

    fn build_dist_copy_pipe(
        device: &wgpu::Device,
        draw_module: &wgpu::ShaderModule,
        draw_pipe_layout: &wgpu::PipelineLayout,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("effects dist copy"),
            layout: Some(draw_pipe_layout),
            vertex: wgpu::VertexState {
                module: draw_module,
                entry_point: Some("vs_dist_copy"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: draw_module,
                entry_point: Some("fs_dist_copy"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

pub struct EffectsGpu {
    pipes: Arc<EffectsPipes>,
    /// The scene depth and projection the update pass tests op 0x53 against (set_depth), and the 1 x 1 stand-in bound
    /// without one.
    depth: Option<(wgpu::TextureView, Mat4)>,
    no_depth: wgpu::TextureView,
    lamp_buf: wgpu::Buffer,
    lamp_group: Option<wgpu::BindGroup>,
    lamp_count: u32,
    /// Specular images by (library, texture, cube, clamp, MIPFILTER LINEAR), and the black stand-ins of the other
    /// dimension.
    spec_groups: HashMap<SpecKey, wgpu::BindGroup>,
    /// The specular images' views (2D or cube) and sizes by (library, texture, cube).
    spec_views: HashMap<((usize, usize), bool), (Option<wgpu::TextureView>, Option<wgpu::TextureView>, (u32, u32))>,
    spec_black: (wgpu::TextureView, wgpu::TextureView),
    /// The effect textures under `nomip_sampler`.
    textures_nomip: HashMap<(usize, usize), wgpu::BindGroup>,
    /// The specular 2D images as the tint copy's source (`nomip_sampler`).
    spec_src: HashMap<(usize, usize), wgpu::BindGroup>,
    /// FUN_100759c0's shared tint-copy target (DAT_1047d158), one per image size (8-bit).
    copy_targets: HashMap<(u32, u32), (wgpu::Texture, wgpu::TextureView)>,
    /// Stage 2 as the last grouped specular draw left it (group 3): the per-element state (the leaving element + 1),
    /// the groups by the leaving element's image, and the one for none.
    drawst: (wgpu::Buffer, usize),
    leak_groups: HashMap<SpecKey, wgpu::BindGroup>,
    leak_none: Option<wgpu::BindGroup>,
    /// Config 0017 with VS / PS 1.1 (zone+0x3949c == 1): the scenery pass then sets stage 2's MIPFILTER as the Mip
    /// Mapping setting (0x1017bb43), which the grouped specular stage inherits.
    pub bump_mode: bool,
    /// CMoDist / CMoVuDist with their repeats in compute (DistIter), when the scene and its depth can be read.
    dist_iter: DistIter,
    /// "font    font" of "menu    dmgnum" (file 39542) and its glyph table, once the game UI is in.
    dmgnum: Option<(wgpu::BindGroup, [[f32; 4]; 22])>,
    /// The scene so far (device +0x194's picture), the source of the 256x256 distortion copies (MIRROR, linear),
    /// remade on a size or format change.
    scene_copy: Option<(wgpu::Texture, wgpu::BindGroup)>,
    /// The distortion draws' shared 256x256 target (DAT_1047bb88) and its bind groups (linear; MIRROR, WRAP): FUN_10042d00
    /// squeezes the whole scene copy into it for DistRing / DistModel / DistMorph (render/squeeze.wgsl); FUN_100426f0
    /// draws CMoDist's diamond into it at the diamond's screen box (vs_dist_copy). Never cleared, as retail.
    dist_copy: Option<DistCopy>,
    squeeze: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    /// FUN_100426f0's copy pass (vs_dist_copy / fs_dist_copy) for the view format it was made for.
    dist_copy_pipe: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    flare_u: wgpu::Buffer,
    params: wgpu::Buffer,
    draw_u: wgpu::Buffer,
    /// The same with gamma output off, for the ground projections' images; their bind group.
    draw_u_rt: wgpu::Buffer,
    draw_group_rt: Option<wgpu::BindGroup>,
    /// Ours (Enhanced Graphics' Lighting): the scene depth copied before the elements draw, which glows (flag 27) fade
    /// against; a 1 x 1 stand-in until there is one.
    depth_copy: Option<(wgpu::Texture, wgpu::TextureView)>,
    depth_dummy: wgpu::TextureView,
    /// Soften glows against the scenery (ours).
    pub soft: bool,
    /// The image array (a layer per projection this frame), its layer views and groups (CLAMP), the shared depth.
    gp_rt: Option<(wgpu::Texture, Vec<wgpu::TextureView>, Vec<wgpu::BindGroup>)>,
    gp_depth: wgpu::TextureView,
    /// The decal faces of every projection in one buffer: its version, and (first vertex, count) per element.
    gp_vb: Option<(wgpu::Buffer, u64, HashMap<u32, (u32, u32)>)>,
    elems: wgpu::Buffer,
    outs: wgpu::Buffer,
    /// Water reflections (ours, render/reflect.rs) for this frame's draw: each flat mesh of a zone effect is drawn
    /// again with them right after itself. The caller sets it before the draw and takes it after.
    pub water: Option<crate::render::reflect::FxWater>,
    /// Enhanced Graphics' PS2 Accuracy (ours): a zone's additive ripple layer drawn after the tint over it (ps2_ripples).
    pub ps2_accuracy: bool,
    /// Ours (the Sky setting's clouds, render/clouds.rs): retail's sky items first (sky_first), so the caller's break
    /// keyed SKY_BREAK puts them under the clouds (the veil) before every other effect is drawn.
    pub sky_first: bool,
    back: wgpu::Buffer,
    parts: wgpu::Buffer,
    staging: Vec<Staging>,
    ops: (wgpu::Buffer, usize),
    /// The keyframe tables (key_words).
    keys: (wgpu::Buffer, usize),
    paths: (wgpu::Buffer, usize),
    /// The zone's point-light table (ZoneRenderer::lights), or a black one of ours until a zone gives it.
    lights: wgpu::Buffer,
    slots: (wgpu::Buffer, usize),
    sverts: (wgpu::Buffer, usize),
    sframes: (wgpu::Buffer, usize),
    mdata: (wgpu::Buffer, usize),
    /// Op 0x2c's after-images (fx/trail.rs gpu_words), their bind group (group 3).
    trails: (wgpu::Buffer, usize),
    trail_group: Option<wgpu::BindGroup>,
    update_group: Option<wgpu::BindGroup>,
    /// The depth `update_group` binds.
    update_depth: Option<wgpu::TextureView>,
    flare_group: super::BindCache<([wgpu::Buffer; 3], wgpu::TextureView)>,
    draw_group: Option<wgpu::BindGroup>,
    meshes: Vec<Option<GpuMesh>>,
    textures: HashMap<(usize, usize), wgpu::BindGroup>,
    white: wgpu::BindGroup,
    count: u32,
    linearize: bool,
    /// The zone's background light for lit D3b / D3m elements: travel direction, colour, ambient (set_light).
    light: Option<(glam::Vec3, glam::Vec3, glam::Vec3)>,
    /// Bump mapping off (zone +0x3949c == 0): FUN_100467e0 (0x10046cd0..0x10046da4) enables two lights from
    /// FUN_1018a140 in place of the eased one: the sun (E+0xa4, E+0xe4 x the light scale) and the moon (E+0xc4,
    /// E+0xf4 x the scale), weather::Lighting::two. Direction, colour, direction, colour.
    pub light_two: Option<[glam::Vec3; 4]>,
}

const STAGES: usize = 3;

/// The lamps' copy (EffectsGpu::lamp_pipe): a lamp's slot takes its template's range, colour and intensity at its
/// position; a lamp with no template (0xffff) its glow's colour (after the n lamps) at range 8 and intensity 20,
/// the gate tunnel lights' (op 0x49 of glr1 .. gll2) *(inf: a stand-in)*.
const LAMP_WGSL: &str = r#"
@group(0) @binding(0) var<storage, read_write> lights: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> lamps: array<vec4<f32>>;

@compute @workgroup_size(64)
fn copy_lamps(@builtin(global_invocation_id) gid: vec3<u32>) {
    let n = bitcast<u32>(lamps[0].x);
    if (gid.x >= n) { return; }
    let l = lamps[1u + gid.x];
    let w = bitcast<u32>(l.w);
    let s = w & 0xffffu;
    let t = w >> 16u;
    if (t == 0xffffu) {
        lights[2u * s] = vec4<f32>(l.xyz, 8.0);
        lights[2u * s + 1u] = vec4<f32>(lamps[1u + n + gid.x].rgb, 20.0);
        return;
    }
    lights[2u * s] = vec4<f32>(l.xyz, lights[2u * t].w);
    lights[2u * s + 1u] = lights[2u * t + 1u];
}
"#;

impl EffectsGpu {
    /// The zone's background light (weather::Lighting dir / diffuse / ambient) for FUN_100467e0; None: unlit.
    pub fn set_light(&mut self, l: Option<(glam::Vec3, glam::Vec3, glam::Vec3)>) {
        self.light = l;
    }

    /// The effects pipelines; an error on a GPU with fewer than STORAGE_NEEDED storage buffers per shader stage.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> anyhow::Result<Self> {
        let pipes = gpu.pipes.effects(format)?;
        Ok(Self::from_pipes(gpu, pipes, format))
    }

    pub fn from_pipes(gpu: &Gpu, pipes: Arc<EffectsPipes>, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let lamp_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("effects lamps"),
            size: (16 * (2 * crate::render::LIGHTS + 1)) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let dist_iter = DistIter::new(device, pipes.dist_iter.clone(), format);
        let buf = |label: &str, size: u64, usage: wgpu::BufferUsages| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size.max(16),
                usage,
                mapped_at_creation: false,
            })
        };
        use wgpu::BufferUsages as U;
        let n = MAX_ELEMS as u64;
        let params = buf("effects params", std::mem::size_of::<Params>() as u64, U::UNIFORM | U::COPY_DST);
        let draw_u = buf("effects draw", std::mem::size_of::<DrawU>() as u64, U::UNIFORM | U::COPY_DST);
        let draw_u_rt =
            buf("effects draw, ground images", std::mem::size_of::<DrawU>() as u64, U::UNIFORM | U::COPY_DST);
        let gp_depth = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("effects ground image depth"),
                size: wgpu::Extent3d { width: GP_SIZE, height: GP_SIZE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let flare_u = buf("effects flare", std::mem::size_of::<FlareU>() as u64, U::UNIFORM | U::COPY_DST);
        let elems = buf("effects elements", n * w::WORDS as u64 * 4, U::STORAGE | U::COPY_DST | U::COPY_SRC);
        let outs = buf("effects outs", n * OUT_WORDS as u64 * 4, U::STORAGE | U::COPY_SRC);
        let back = buf("effects back", n * BACK_WORDS as u64 * 4, U::STORAGE | U::COPY_SRC);
        let parts = buf("effects particles", MAX_PARTS as u64 * PART_WORDS as u64 * 4, U::STORAGE | U::COPY_DST);
        let staging = (0..STAGES)
            .map(|_| Staging {
                buf: buf("effects readback", n * BACK_WORDS as u64 * 4, U::MAP_READ | U::COPY_DST),
                state: 0,
                ready: Arc::new(AtomicBool::new(false)),
                words: 0,
            })
            .collect();
        let spec_black_2d = super::upload_texture(
            gpu,
            &crate::dat::zone::Texture::new(String::new(), 0, 1, 1, vec![0, 0, 0, 0]),
            false,
        );
        let spec_black_cube = Self::cube_view(gpu, 1, 1, None);
        let white_view =
            super::upload_texture(gpu, &crate::dat::zone::Texture::new(String::new(), 0, 1, 1, vec![255; 4]), false);
        let white = Self::tex_group(device, &pipes.tex_layout, &pipes.sampler, &white_view);
        let table = |label: &str| (buf(label, 1024, U::STORAGE | U::COPY_DST), 1024usize);
        let no_depth = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("effects no depth"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: super::DEPTH_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        Self {
            pipes,
            depth: None,
            no_depth,
            lamp_buf,
            lamp_group: None,
            lamp_count: 0,
            spec_groups: HashMap::new(),
            spec_views: HashMap::new(),
            spec_black: (spec_black_2d, spec_black_cube),
            textures_nomip: HashMap::new(),
            spec_src: HashMap::new(),
            copy_targets: HashMap::new(),
            drawst: (buf("effects stage 2", 1024, U::STORAGE | U::COPY_DST), 1024),
            leak_groups: HashMap::new(),
            leak_none: None,
            bump_mode: false,
            dist_iter,
            dmgnum: None,
            scene_copy: None,
            dist_copy: None,
            squeeze: None,
            dist_copy_pipe: None,
            flare_u,
            params,
            draw_u,
            draw_u_rt,
            draw_group_rt: None,
            depth_copy: None,
            depth_dummy: device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("effects depth stand-in"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: super::DEPTH_FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default()),
            soft: true,
            gp_rt: None,
            gp_depth,
            gp_vb: None,
            elems,
            outs,
            back,
            parts,
            staging,
            ops: table("effects ops"),
            keys: table("effects keys"),
            paths: table("effects paths"),
            lights: buf("effects lights", (crate::render::LIGHTS * 32) as u64, U::STORAGE | U::COPY_DST),
            slots: table("effects slots"),
            sverts: table("effects sprite vertices"),
            sframes: table("effects sprite frames"),
            mdata: table("effects morph data"),
            trails: table("effects trails"),
            trail_group: None,
            update_group: None,
            update_depth: None,
            flare_group: Default::default(),
            draw_group: None,
            meshes: Vec::new(),
            textures: HashMap::new(),
            white,
            count: 0,
            linearize: format.is_srgb(),
            light: None,
            light_two: None,
            water: None,
            ps2_accuracy: false,
            sky_first: false,
        }
    }

    /// The texture group's layout (group 1 of the mesh draws), for water reflections.
    pub fn tex_layout(&self) -> &wgpu::BindGroupLayout {
        &self.pipes.tex_layout
    }

    /// The per-element output of the update pass (OUT_WORDS each), as the draws read it.
    pub fn outs(&self) -> &wgpu::Buffer {
        &self.outs
    }

    pub fn has_dmgnum(&self) -> bool {
        self.dmgnum.is_some()
    }

    /// The damage number glyphs: the "menu    dmgnum" sheet's texture and its sprites 0..10.
    pub fn set_dmgnum(&mut self, gpu: &Gpu, lib: &crate::dat::ui::SpriteLib, image: &crate::dat::ui::UiImage) {
        let view = super::upload_texture(
            gpu,
            &crate::dat::zone::Texture::new(String::new(), 0, image.width, image.height, image.rgba.clone()),
            false,
        );
        let g = Self::tex_group(&gpu.device, &self.pipes.tex_layout, &self.pipes.sampler, &view);
        self.dmgnum = Some((g, dmgnum_glyphs(lib, image.width as f32, image.height as f32)));
    }

    /// The ground images' array: at least `n` layers (grown by powers of two), a view and a CLAMP group per layer.
    fn gp_layers(&mut self, gpu: &Gpu, n: u32) {
        if self.gp_rt.as_ref().is_some_and(|(t, _, _)| t.size().depth_or_array_layers >= n) {
            return;
        }
        let layers = n.next_power_of_two().max(4);
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("effects ground images"),
            size: wgpu::Extent3d { width: GP_SIZE, height: GP_SIZE, depth_or_array_layers: layers },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let views: Vec<wgpu::TextureView> = (0..layers)
            .map(|k| {
                tex.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: k,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let groups = views
            .iter()
            .map(|v| Self::tex_group(&gpu.device, &self.pipes.tex_layout, &self.pipes.clamp_sampler, v))
            .collect();
        self.gp_rt = Some((tex, views, groups));
    }

    /// FUN_10039e50 for a `cubemap ` image: every face black (rgb 0), face -Z (layer 5) the image.
    /// A `cubemap ` image (FUN_10039e50): every face black, the image in face 5 (-Z), with box-filtered mips.
    fn cube_view(gpu: &Gpu, w: u32, h: u32, rgba: Option<&[u8]>) -> wgpu::TextureView {
        let levels = if rgba.is_some() { 32 - w.max(h).max(1).leading_zeros() } else { 1 };
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("effects cube"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 6 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut face = rgba.map(|r| r.to_vec());
        let (mut lw, mut lh) = (w, h);
        for level in 0..levels {
            let black = vec![0u8; (lw * lh * 4) as usize];
            for layer in 0..6 {
                let data = if layer == 5 { face.as_deref().unwrap_or(&black) } else { &black };
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &tex,
                        mip_level: level,
                        origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
                        aspect: wgpu::TextureAspect::All,
                    },
                    data,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(lw * 4), rows_per_image: Some(lh) },
                    wgpu::Extent3d { width: lw, height: lh, depth_or_array_layers: 1 },
                );
            }
            face = face.map(|f| box_half(&f, lw, lh));
            (lw, lh) = ((lw / 2).max(1), (lh / 2).max(1));
        }
        tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::Cube),
            ..Default::default()
        })
    }

    /// A specular element's group 2: its image as 2D or cube (the other black), WRAP or CLAMP.
    /// A specular image's views (2D, or the cube) and its size.
    fn spec_view(&mut self, gpu: &Gpu, fx: &Effects, tex: (usize, usize), cube: bool) -> (u32, u32) {
        if let Some(v) = self.spec_views.get(&(tex, cube)) {
            return v.2;
        }
        let t = &fx.reg.libs[tex.0].textures[tex.1];
        let (d2, c) = if cube {
            (None, Some(Self::cube_view(gpu, t.width, t.height, Some(t.rgba()))))
        } else {
            (Some(super::upload_texture(gpu, t, false)), None)
        };
        if let Some(v) = &d2 {
            self.spec_src
                .insert(tex, Self::tex_group(&gpu.device, &self.pipes.tex_layout, &self.pipes.nomip_sampler, v));
        }
        self.spec_views.insert((tex, cube), (d2, c, (t.width, t.height)));
        (t.width, t.height)
    }

    /// FUN_100755a0: the shared tint-copy target for an image of this size (made on first use, never cleared).
    fn copy_target(&mut self, gpu: &Gpu, size: (u32, u32)) -> &wgpu::TextureView {
        &self
            .copy_targets
            .entry(size)
            .or_insert_with(|| {
                let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("effects tint copy"),
                    size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let v = t.create_view(&Default::default());
                (t, v)
            })
            .1
    }

    fn spec_group(&mut self, gpu: &Gpu, fx: &Effects, key: SpecKey) {
        if self.spec_groups.contains_key(&key) {
            return;
        }
        let (tex, cube, clamp, mip) = key;
        let size = self.spec_view(gpu, fx, tex, cube);
        self.copy_target(gpu, size);
        let (d2, c, _) = &self.spec_views[&(tex, cube)];
        let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("effects specular"),
            layout: &self.pipes.spec_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(d2.as_ref().unwrap_or(&self.spec_black.0)),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(c.as_ref().unwrap_or(&self.spec_black.1)),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.pipes.spec_samplers[clamp as usize][mip as usize]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.copy_targets[&size].1),
                },
            ],
        });
        self.spec_groups.insert(key, g);
    }

    /// Group 3 with stage 2 as the grouped specular draw of `key` left it (`None`: nothing there).
    fn leak_group(&mut self, gpu: &Gpu, fx: &Effects, key: Option<SpecKey>) {
        if key.is_none() && self.leak_none.is_some() || key.is_some_and(|k| self.leak_groups.contains_key(&k)) {
            return;
        }
        let (d2, copy, sampler) = match key {
            Some((tex, cube, clamp, mip)) => {
                let size = self.spec_view(gpu, fx, tex, cube);
                self.copy_target(gpu, size);
                let d2 = self.spec_views[&(tex, cube)].0.as_ref().unwrap_or(&self.spec_black.0);
                (d2, &self.copy_targets[&size].1, &self.pipes.spec_samplers[clamp as usize][mip as usize])
            }
            None => (&self.spec_black.0, &self.spec_black.0, &self.pipes.nomip_sampler),
        };
        let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("effects stage 2"),
            layout: &self.pipes.leak_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(d2) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(copy) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: self.drawst.0.as_entire_binding() },
            ],
        });
        match key {
            Some(k) => {
                self.leak_groups.insert(k, g);
            }
            None => self.leak_none = Some(g),
        }
    }

    /// The frame's draw order with each item's sort key (Effects::draw_items_keyed). Water reflections (ours): the
    /// reflected water sheets first (render/reflect.rs water_first), so what stands over them is not covered by the
    /// reflection where retail's order draws a sheet after it (Port San d'Oria's sea is keyed to draw last; a canal
    /// sheet's origin can lie nearer than a home point's crystal over its far part). Off: retail's order. The sheets
    /// are the meshes the plain mesh draw reflects (flat, zone-owned, not specular), `eye` the camera's position.
    fn draw_items(&self, fx: &Effects, eye: glam::Vec3) -> Vec<(f32, u32)> {
        let items = fx.draw_items_keyed();
        let Some(w) = self.water.as_ref() else { return items };
        let elem = |e: u32| {
            (e & crate::fx::TRAIL_ITEM == 0).then(|| fx.elems.get(e as usize).and_then(|c| c.as_ref())).flatten()
        };
        // A flat mesh of the zone's effects (as the plain mesh draw reflects: not specular): its plane and reach.
        let flat = |e: u32| {
            let c = elem(e).filter(|c| fx.zone_owned(c.inst))?;
            let Draw::Mesh(id) = c.draw else { return None };
            let m = self.meshes.get(id as usize)?.as_ref()?;
            // stage_walk's specular draws (SpecGrouped / SpecFlat) take the specular path, not reflected.
            if c.spec.is_some() && !m.mmb {
                return None;
            }
            let (reach, ly) = m.flat?;
            let b = c.back?;
            Some((b.world + glam::Vec3::Y * ly * b.scale.y, reach * b.scale.x.abs().max(b.scale.z.abs())))
        };
        crate::render::reflect::water_first(
            items,
            |e| flat(e).filter(|(plane, _)| w.surface(plane.y, eye.y)),
            |e| match flat(e) {
                Some((plane, _)) => Some((plane, crate::render::reflect::UNDER_SHEET)),
                None => elem(e).and_then(|c| c.back).map(|b| (b.world, crate::render::reflect::LEVEL_TOL)),
            },
        )
    }

    /// PS2 Accuracy's water layers (portfix's finding, as xi-on-anything carries it): a zone's sea can be layers drawn
    /// in order, such as Port Bastok's `down` (black), `1sea` (scrolling ripples, added with depth written) and `col1`
    /// (the time-of-day tint, 0.03 under the ripples, LESSEQUAL). On the PC the tint fails its depth test under the
    /// ripples, so the sea goes black near the camera; on the PS2 the tint shows. A zone mesh drawn additive with depth
    /// written, followed in the order by a zone mesh in the same place just under it, draws after that one and without
    /// its depth write. Returns the order and the elements whose depth write is dropped. Of the zones with water checked
    /// (zone-shot, 30 of them), only Port Bastok has such a pair.
    fn ps2_layers(&self, fx: &Effects, items: Vec<(f32, u32)>) -> (Vec<(f32, u32)>, Vec<u32>) {
        let mesh = |e: u32| {
            if e & crate::fx::TRAIL_ITEM != 0 {
                return None;
            }
            let c = fx.elems.get(e as usize)?.as_ref().filter(|c| fx.zone_owned(c.inst))?;
            let Draw::Mesh(id) = c.draw else { return None };
            let m = self.meshes.get(id as usize)?.as_ref()?;
            Some((c, m))
        };
        let ripple = |e: u32| {
            mesh(e).is_some_and(|(c, m)| {
                c.spec.is_none()
                    && c.flags & 0x1000 != 0
                    && blend_class(c.blend, !m.mmb) == Some(2)
                    && m.groups.iter().any(|g| g.0.is_some())
            })
        };
        // The layer under it: the same placement and scale, its origin at most LAYER_GAP below (y grows down).
        let under = |a: u32, b: u32| {
            let (Some((ca, _)), Some((cb, mb))) = (mesh(a), mesh(b)) else { return false };
            // A known blend: an unknown one keeps the blend drawn before it, which the swap would change.
            if blend_class(cb.blend, !mb.mmb).is_none() {
                return false;
            }
            let (Some(pa), Some(pb)) = (ca.back, cb.back) else { return false };
            cb.spec.is_none()
                && glam::Vec2::new(pa.world.x - pb.world.x, pa.world.z - pb.world.z).length() < 1e-3
                && (pa.scale - pb.scale).length() < 1e-3
                && (0.0..=LAYER_GAP).contains(&(pb.world.y - pa.world.y))
        };
        ps2_layer_order(items, ripple, under)
    }

    /// The frame's draw-order state (retail leaves these set from one draw to the next): stage 0's MIPFILTER per element
    /// (the Mip Mapping setting from the actor draw, NONE after a CMoDist / VuDist copy, TSS 0x10353028), each specular
    /// element's binding (MIPFILTER of stage 2 for the grouped path: the scenery pass's, 0x1017bb43; of stage 1 without
    /// groups: the actor draw's), and stage 2 as the last grouped specular draw left it (TSS 0x103529c8 sets it,
    /// FUN_100412b0 never disables it) for the draws that read it without setting it: the no-groups specular path (TSS
    /// 0x103528f0) and the lens flare (FUN_1003ebf0, TSS 0x103520a8). D3a, D3b (DistMorph too), DamValue and grouped
    /// plain D3m draws (DistModel and a ground projection's image too) disable it; the others leave it.
    fn stage_walk(&self, fx: &Effects, order: &[(f32, u32)]) -> StageWalk {
        let mesh = |id: u32| {
            self.meshes.get(id as usize).and_then(|m| m.as_ref()).map(|m| (m.mmb, m.groups.iter().any(|g| g.2)))
        };
        let items: Vec<(u32, StageDraw)> = order
            .iter()
            .map(|&(_, e)| e)
            .filter(|&e| e & crate::fx::TRAIL_ITEM == 0 && e < self.count)
            .filter_map(|e| {
                let c = fx.elems[e as usize].as_ref()?;
                let d = match c.draw {
                    Draw::Dist => StageDraw::Dist,
                    // FUN_10063c80 runs CMoDist's draw per particle: none, nothing changes.
                    Draw::VuDist(n, weather) if vu_dist_count(n, weather, fx.weather_density).min(64) > 0 => {
                        StageDraw::Dist
                    }
                    // FUN_10043590 draws through the D3b stages (TSS 0x10352258).
                    Draw::DistMorph(_) => StageDraw::Disables,
                    // FUN_10043320 -> FUN_10040670 with a texture count: TSS 0x10352740.
                    Draw::DistModel(id) if mesh(id).is_some_and(|m| m.1) => StageDraw::Disables,
                    Draw::Sprite(id) if fx.reg.sprite_is_flare(id) => StageDraw::Flare,
                    Draw::Sprite(_) | Draw::Morph(_) | Draw::DamValue => StageDraw::Disables,
                    Draw::Mesh(id) => match (mesh(id), c.spec) {
                        (Some((false, true)), Some(sp)) => StageDraw::SpecGrouped(sp),
                        (Some((false, false)), Some(sp)) => StageDraw::SpecFlat(sp),
                        (Some((false, true)), None) => StageDraw::Disables,
                        _ => StageDraw::Keeps,
                    },
                    Draw::GroundProj(id) if mesh(id) == Some((false, true)) => StageDraw::Disables,
                    _ => StageDraw::Keeps,
                };
                Some((e, d))
            })
            .collect();
        stage_walk(&items, self.count, super::MIPMAPS.load(std::sync::atomic::Ordering::Relaxed), self.bump_mode)
    }

    /// FUN_10042d00's copy pass into DistRing's 256x256 target (render/squeeze.wgsl), drawn in `format`.
    fn squeeze_pipe(
        device: &wgpu::Device,
        tex_layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("effects squeeze"),
            source: wgpu::ShaderSource::Wgsl(include_str!("squeeze.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("effects squeeze"),
            bind_group_layouts: &[Some(tex_layout)],
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("effects squeeze"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// FUN_100426f0's copy pass: the diamond's four tips as a quad into the 256x256 target at the diamond's screen box
    /// (RS 0x103530d0: no blend, no z, no fog; TSS 0x10353028: colour TEXTURE, alpha TFACTOR 0x80; linear, MIRROR).
    fn dist_copy_pipe_for(&self, device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        EffectsPipes::build_dist_copy_pipe(device, &self.pipes.draw_module, &self.pipes.draw_pipe_layout, format)
    }

    fn tex_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        })
    }

    /// Grows a table buffer to hold `bytes`; true when it was replaced (the bind groups must be rebuilt).
    fn fit(gpu: &Gpu, t: &mut (wgpu::Buffer, usize), bytes: usize, label: &str) -> bool {
        if bytes <= t.1 {
            return false;
        }
        let size = bytes.next_power_of_two();
        t.0 = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: size as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        t.1 = size;
        true
    }

    /// New meshes and sprite textures only (while a zone goes up, so the first shown frame does not upload them).
    pub fn upload_pending(&mut self, gpu: &Gpu, fx: &mut Effects) {
        for id in std::mem::take(&mut fx.reg.new_meshes) {
            self.upload_mesh(gpu, fx, id);
        }
        for id in std::mem::take(&mut fx.reg.new_sprites) {
            let r = fx.reg.sprites[id as usize];
            if let Some(t) = fx.reg.libs[r.0].sprites.get(&r.1).and_then(|s| s.texture) {
                self.texture(gpu, fx, t);
            }
        }
    }

    /// The zone's point-light table for kind 0x47 elements to write (a change rebinds).
    pub fn set_lights(&mut self, lights: &wgpu::Buffer) {
        if self.lights != *lights {
            self.lights = lights.clone();
            self.update_group = None;
            self.lamp_group = None;
        }
    }

    /// The lamps (client/lamps.rs): position, slot, template slot (0xffff: its light) and the glow's colour
    /// (BGRA, 0x80 = 1.0).
    pub fn set_lamps(&mut self, gpu: &Gpu, lamps: &[(glam::Vec3, u32, u32, u32)]) {
        let n = lamps.len().min(crate::render::LIGHTS);
        let mut words: Vec<[f32; 4]> = vec![[f32::from_bits(n as u32), 0.0, 0.0, 0.0]];
        words.extend(lamps[..n].iter().map(|(p, slot, t, _)| [p.x, p.y, p.z, f32::from_bits(slot | t << 16)]));
        words.extend(lamps[..n].iter().map(|(.., c)| {
            [((c >> 16) & 0xff) as f32 / 128.0, ((c >> 8) & 0xff) as f32 / 128.0, (c & 0xff) as f32 / 128.0, 0.0]
        }));
        gpu.queue.put(&self.lamp_buf, 0, bytemuck::cast_slice(&words));
        self.lamp_count = n as u32;
    }

    /// The scene's depth (drawn this frame, before the update pass) and projection, for update op 0x53's occlusion
    /// test; without one the op leaves the element as it is.
    pub fn set_depth(&mut self, depth: Option<(&wgpu::TextureView, Mat4)>) {
        self.depth = depth.map(|(v, p)| (v.clone(), p));
    }

    /// Uploads this frame's element writes, tables and new meshes, then records the update pass and the copy
    /// of its readback.
    pub fn update(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, fx: &mut Effects, f: &Frame) {
        let q = &gpu.queue;
        let reg = &mut fx.reg;
        let mut rebind = self.update_group.is_none();
        let mut redraw = self.draw_group.is_none();
        if reg.ops_dirty {
            rebind |= Self::fit(gpu, &mut self.ops, reg.ops.len() * 4, "effects ops");
            q.put(&self.ops.0, 0, bytemuck::cast_slice(&reg.ops));
            reg.ops_dirty = false;
        }
        if reg.keys_dirty {
            let words = key_words(&reg.key_desc, &reg.key_data);
            rebind |= Self::fit(gpu, &mut self.keys, words.len() * 4, "effects keys");
            q.put(&self.keys.0, 0, bytemuck::cast_slice(&words));
            reg.keys_dirty = false;
        }
        if reg.paths_dirty {
            rebind |= Self::fit(gpu, &mut self.paths, reg.path_data.len() * 16, "effects paths");
            q.put(&self.paths.0, 0, bytemuck::cast_slice(&reg.path_data));
            reg.paths_dirty = false;
        }
        if reg.sprites_dirty {
            redraw |= Self::fit(gpu, &mut self.sverts, reg.sprite_verts.len() * 36, "effects sprite vertices");
            redraw |= Self::fit(gpu, &mut self.sframes, reg.sprite_frame_table.len() * 8, "effects sprite frames");
            q.put(&self.sverts.0, 0, bytemuck::cast_slice(&reg.sprite_verts));
            q.put(&self.sframes.0, 0, bytemuck::cast_slice(&reg.sprite_frame_table));
            reg.sprites_dirty = false;
        }
        if reg.morphs_dirty {
            redraw |= Self::fit(gpu, &mut self.mdata, reg.morph_data.len() * 4, "effects morph data");
            q.put(&self.mdata.0, 0, bytemuck::cast_slice(&reg.morph_data));
            reg.morphs_dirty = false;
        }
        if fx.trails_dirty {
            let words: Vec<u32> = fx
                .trails
                .iter()
                .flat_map(|t| t.as_ref().map_or_else(|| vec![0u32; crate::fx::trail::WORDS], |t| t.gpu_words()))
                .collect();
            if !words.is_empty() {
                if Self::fit(gpu, &mut self.trails, words.len() * 4, "effects trails") {
                    self.trail_group = None;
                }
                q.put(&self.trails.0, 0, bytemuck::cast_slice(&words));
            }
            fx.trails_dirty = false;
        }
        if self.trail_group.is_none() {
            self.trail_group = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("effects trails"),
                layout: &self.pipes.trail_layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.trails.0.as_entire_binding() }],
            }));
        }
        rebind |= Self::fit(gpu, &mut self.slots, fx.slots.len() * SLOT_WORDS * 4, "effects slots");
        if !fx.slots.is_empty() {
            q.put(&self.slots.0, 0, bytemuck::cast_slice(&fx.slots));
        }
        for id in std::mem::take(&mut fx.reg.new_meshes) {
            self.upload_mesh(gpu, fx, id);
        }
        for id in std::mem::take(&mut fx.reg.new_sprites) {
            let r = fx.reg.sprites[id as usize];
            if let Some(t) = fx.reg.libs[r.0].sprites.get(&r.1).and_then(|s| s.texture) {
                self.texture(gpu, fx, t);
            }
        }
        for id in std::mem::take(&mut fx.reg.new_morphs) {
            if let Some(t) = fx.reg.morph_data_of(id).and_then(|m| m.texture) {
                self.texture(gpu, fx, t);
            }
        }
        for wr in std::mem::take(&mut fx.writes) {
            match wr {
                Write::Full(e, el) => {
                    q.put(&self.elems, (e as usize * w::WORDS * 4) as u64, bytemuck::cast_slice(&el.0))
                }
                Write::Word(e, off, v) => {
                    q.put(&self.elems, ((e as usize * w::WORDS + off) * 4) as u64, bytemuck::bytes_of(&v))
                }
                Write::Parts(first, recs) => {
                    q.put(&self.parts, (first as usize * PART_WORDS * 4) as u64, bytemuck::cast_slice(&recs))
                }
                Write::LightOff(s) if (s as usize) < crate::render::LIGHTS => {
                    q.put(&self.lights, s as u64 * 32 + 16, &[0u8; 16])
                }
                Write::LightOff(_) => {}
            }
        }
        // The scene depth changes with the window: bound afresh when it is another view.
        let depth = self.depth.as_ref().map_or(&self.no_depth, |d| &d.0);
        if rebind || self.update_depth.as_ref() != Some(depth) {
            self.update_depth = Some(depth.clone());
            self.update_group = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("effects update"),
                layout: &self.pipes.update_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.params.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: self.elems.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: self.ops.0.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 3, resource: self.keys.0.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 5, resource: self.slots.0.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 6, resource: self.outs.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 7, resource: self.back.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 8, resource: self.paths.0.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 9, resource: self.lights.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(depth) },
                ],
            }));
        }
        if redraw {
            self.draw_groups(gpu);
        }
        self.count = fx.elems.len() as u32;
        let [b90, d10, d50, c10] = view_set(f.view);
        let m = |x: Mat4| x.to_cols_array_2d();
        let p = Params {
            time: [f.dt, f.seconds, f.dayfrac, self.count as f32],
            view: m(f.view),
            view_rot: m(b90),
            d10: m(d10),
            d50: m(d50),
            c10: m(c10),
            inv_view_rot: m(b90.inverse()),
            eye: [f.eye.x, f.eye.y, f.eye.z, 1.0],
            extra: [f.moon_phase as f32, f.weekday as f32, fx.weather_density, 0.0],
            area: [f.area_light.x, f.area_light.y, f.area_light.z, 0.0],
            light: self.light.map_or([0.0; 4], |(d, _, _)| {
                let d = self.light_two.map_or(d, |t| t[0]);
                [d.x, d.y, d.z, 1.0]
            }),
            light2: self.light.and(self.light_two).map_or([0.0; 4], |t| [t[2].x, t[2].y, t[2].z, 1.0]),
            proj: m(self.depth.as_ref().map_or(Mat4::IDENTITY, |d| d.1)),
            screen: [f.focal, if self.depth.is_some() { 1.0 } else { 0.0 }, 0.0, 0.0],
        };
        q.put(&self.params, 0, bytemuck::bytes_of(&p));
        if self.count == 0 {
            return;
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("effects update"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipes.update);
            pass.set_bind_group(0, self.update_group.as_ref().unwrap(), &[]);
            pass.dispatch_workgroups(self.count.div_ceil(64), 1, 1);
        }
        if self.lamp_count > 0 {
            let group = self.lamp_group.get_or_insert_with(|| {
                gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("effects lamps"),
                    layout: &self.pipes.lamp_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: self.lights.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: self.lamp_buf.as_entire_binding() },
                    ],
                })
            });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("effects lamps"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipes.lamp_pipe);
            pass.set_bind_group(0, &*group, &[]);
            pass.dispatch_workgroups(self.lamp_count.div_ceil(64), 1, 1);
        }
        if let Some(s) = self.staging.iter_mut().find(|s| s.state == 0) {
            let bytes = (self.count as usize * BACK_WORDS * 4) as u64;
            encoder.copy_buffer_to_buffer(&self.back, 0, &s.buf, 0, bytes);
            s.state = 1;
            s.words = self.count as usize * BACK_WORDS;
        }
    }

    /// The draw bind groups (group 0): the elements' tables and the scene depth copy (or its stand-in).
    fn draw_groups(&mut self, gpu: &Gpu) {
        let depth = self.depth_copy.as_ref().map_or(&self.depth_dummy, |c| &c.1);
        let group = |label, u: &wgpu::Buffer| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &self.pipes.draw_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: self.outs.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: self.elems.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 3, resource: self.parts.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 4, resource: self.sverts.0.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 5, resource: self.sframes.0.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 6, resource: self.mdata.0.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(depth) },
                ],
            })
        };
        let (rt, main) = (group("effects draw, ground images", &self.draw_u_rt), group("effects draw", &self.draw_u));
        (self.draw_group_rt, self.draw_group) = (Some(rt), Some(main));
    }

    /// Ours: the scene depth copied for the glows' fade, when any glow (flag 27) draws and the target allows it.
    fn copy_depth(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        fx: &Effects,
        order: &[u32],
    ) -> bool {
        let t = depth.texture();
        let glows = order.iter().any(|&e| fx.elems[e as usize].as_ref().is_some_and(|c| c.flags & 0x800_0000 != 0));
        if !self.soft || !glows || !t.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            return false;
        }
        if self.depth_copy.as_ref().is_none_or(|(c, _)| c.size() != t.size()) {
            let c = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("effects scene depth"),
                size: t.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: t.format(),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let v = c.create_view(&Default::default());
            self.depth_copy = Some((c, v));
            self.draw_groups(gpu);
        }
        let c = &self.depth_copy.as_ref().unwrap().0;
        encoder.copy_texture_to_texture(t.as_image_copy(), c.as_image_copy(), t.size());
        true
    }

    /// After the frame's submit: starts mapping the readback copied this frame, and hands finished ones to the
    /// effect manager.
    pub fn after_submit(&mut self, gpu: &Gpu, fx: &mut Effects) {
        for s in &mut self.staging {
            if s.state == 1 {
                let ready = s.ready.clone();
                ready.store(false, Ordering::Release);
                s.buf.slice(..(s.words * 4).max(4) as u64).map_async(wgpu::MapMode::Read, move |r| {
                    if r.is_ok() {
                        ready.store(true, Ordering::Release);
                    }
                });
                s.state = 2;
            }
        }
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        for s in &mut self.staging {
            if s.state == 2 && s.ready.load(Ordering::Acquire) {
                {
                    let data = s.buf.slice(..(s.words * 4).max(4) as u64).get_mapped_range();
                    if let Ok(data) = data {
                        fx.take_back(bytemuck::cast_slice(&data[..s.words * 4]));
                    }
                }
                s.buf.unmap();
                s.state = 0;
            }
        }
    }

    /// A texture's bind group, uploaded on first use; effect textures stay in gamma space (the shader does the
    /// stage maths there).
    fn texture(&mut self, gpu: &Gpu, fx: &Effects, t: (usize, usize)) {
        if !self.textures.contains_key(&t) {
            let src = &fx.reg.libs[t.0].textures[t.1];
            let soft = soften_alpha(src);
            let view = super::upload_texture(gpu, soft.as_ref().unwrap_or(src), false);
            self.textures.insert(t, Self::tex_group(&gpu.device, &self.pipes.tex_layout, &self.pipes.sampler, &view));
            self.textures_nomip
                .insert(t, Self::tex_group(&gpu.device, &self.pipes.tex_layout, &self.pipes.nomip_sampler, &view));
        }
    }

    /// An effect texture on stage 0 (white without one): MIPFILTER as the Mip Mapping setting (the actor draw's,
    /// 0x1002bec3), NONE after a CMoDist copy this frame (`mip` false).
    fn tex_bind(&self, t: Option<(usize, usize)>, mip: bool) -> &wgpu::BindGroup {
        let map = if mip { &self.textures } else { &self.textures_nomip };
        t.and_then(|t| map.get(&t)).unwrap_or(&self.white)
    }

    /// Group 3 for a draw that reads stage 2 (made by the frame's leak_group calls).
    fn leak_bind(&self, stages: &StageWalk, e: u32) -> &wgpu::BindGroup {
        match stages.leak.get(&e).copied().flatten() {
            Some(k) => &self.leak_groups[&k],
            None => self.leak_none.as_ref().unwrap(),
        }
    }

    fn upload_mesh(&mut self, gpu: &Gpu, fx: &Effects, id: u32) {
        use wgpu::util::DeviceExt;
        let (lib, node) = fx.reg.meshes[id as usize];
        let Some(m) = fx.reg.libs[lib].meshes.get(&node) else { return };
        if self.meshes.len() <= id as usize {
            self.meshes.resize_with(id as usize + 1, || None);
        }
        if m.verts.is_empty() {
            return;
        }
        let vb = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("effect mesh"),
            contents: bytemuck::cast_slice(&m.verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let groups: Vec<_> = m.groups.iter().map(|g| (g.texture, g.range.clone(), g.name.is_some())).collect();
        for t in groups.iter().filter_map(|g| g.0) {
            self.texture(gpu, fx, t);
        }
        let flat = is_flat(&m.verts).then(|| {
            let reach = m.verts.iter().map(|v| v.pos[0].hypot(v.pos[2])).fold(0.0, f32::max);
            (reach, m.verts.iter().map(|v| v.pos[1]).sum::<f32>() / m.verts.len() as f32)
        });
        let radius = m.verts.iter().map(|v| glam::Vec3::from(v.pos).length()).fold(0.0, f32::max);
        self.meshes[id as usize] = Some(GpuMesh { vb, groups, mmb: m.mmb, dist: m.dist.clone(), flat, radius });
    }

    /// Draws the live elements over the scene (same targets, depth tested, back to front). `color_tex` is the
    /// texture behind `color` (CMoDist copies it; without one, or without COPY_SRC, distortion is not drawn).
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: (&wgpu::TextureView, &wgpu::TextureView, [u32; 2]),
        color_tex: Option<&wgpu::Texture>,
        fx: &Effects,
        cam: (Mat4, Mat4, glam::Vec3),
        clip: [f32; 2],
        fog_color: [f32; 3],
        fog: [f32; 2],
    ) {
        self.draw_with_breaks(gpu, encoder, target, color_tex, fx, cam, clip, fog_color, fog, &[], &mut |_, _| {});
    }

    /// As draw, with other transparent things in the sorted list: `breaks` are their keys (view depth, as the
    /// elements', back to front); before the first element nearer than break i, the pass ends, `on_break(encoder, i)`
    /// draws it, and a new pass goes on. Returns how many breaks it ran (the caller draws the rest, all nearer).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_with_breaks(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: (&wgpu::TextureView, &wgpu::TextureView, [u32; 2]),
        color_tex: Option<&wgpu::Texture>,
        fx: &Effects,
        cam: (Mat4, Mat4, glam::Vec3),
        clip: [f32; 2],
        fog_color: [f32; 3],
        fog: [f32; 2],
        breaks: &[f32],
        on_break: &mut dyn FnMut(&mut wgpu::CommandEncoder, usize),
    ) -> usize {
        if self.draw_group.is_none() || (self.count == 0 && fx.trails.iter().all(|t| t.is_none())) {
            return 0;
        }
        let order = fx.draw_order();
        let any_dist = order.iter().any(|&e| {
            fx.elems[e as usize].as_ref().is_some_and(|c| {
                matches!(
                    c.draw,
                    Draw::Dist | Draw::VuDist(..) | Draw::DistModel(_) | Draw::DistMorph(_) | Draw::DistRing
                )
            })
        });
        let copy_src = color_tex.filter(|t| any_dist && t.usage().contains(wgpu::TextureUsages::COPY_SRC));
        if let Some(t) = copy_src
            && self.scene_copy.as_ref().is_none_or(|(c, _)| c.size() != t.size() || c.format() != t.format())
        {
            let c = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("effects scene copy"),
                size: t.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: t.format(),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[t.format().remove_srgb_suffix()],
            });
            // Drawing in gamma space (not linearize), the copy is read as stored, without the sRGB decode.
            let vf = if self.linearize { t.format() } else { t.format().remove_srgb_suffix() };
            let view = c.create_view(&wgpu::TextureViewDescriptor { format: Some(vf), ..Default::default() });
            let g = Self::tex_group(&gpu.device, &self.pipes.tex_layout, &self.pipes.copy_sampler, &view);
            self.scene_copy = Some((c, g));
            let rc = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("effects dist copy"),
                size: wgpu::Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: t.format(),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[t.format().remove_srgb_suffix()],
            });
            let rv = rc.create_view(&wgpu::TextureViewDescriptor { format: Some(vf), ..Default::default() });
            let mirror = Self::tex_group(&gpu.device, &self.pipes.tex_layout, &self.pipes.copy_sampler, &rv);
            let wrap = Self::tex_group(&gpu.device, &self.pipes.tex_layout, &self.pipes.wrap_sampler, &rv);
            self.dist_copy = Some(DistCopy { _tex: rc, view: rv, mirror, wrap });
            if self.squeeze.as_ref().is_none_or(|(f, _)| *f != vf) {
                let pipe = self
                    .pipes
                    .squeeze_pipes
                    .get(&vf)
                    .cloned()
                    .unwrap_or_else(|| Self::squeeze_pipe(&gpu.device, &self.pipes.tex_layout, vf));
                self.squeeze = Some((vf, pipe));
            }
            if self.dist_copy_pipe.as_ref().is_none_or(|(f, _)| *f != vf) {
                let pipe = self
                    .pipes
                    .dist_copy_pipes
                    .get(&vf)
                    .cloned()
                    .unwrap_or_else(|| self.dist_copy_pipe_for(&gpu.device, vf));
                self.dist_copy_pipe = Some((vf, pipe));
            }
        }
        // The scene read in place when it can be bound (ours: retail copies only the diamond's box; a full-size copy
        // per distortion element dropped frames under fire spells). Else the copy, as before.
        let scene_read = copy_src.filter(|t| t.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)).map(|t| {
            let vf = if self.linearize { t.format() } else { t.format().remove_srgb_suffix() };
            let view = t.create_view(&wgpu::TextureViewDescriptor { format: Some(vf), ..Default::default() });
            Self::tex_group(&gpu.device, &self.pipes.tex_layout, &self.pipes.copy_sampler, &view)
        });
        let items = self.draw_items(fx, cam.2);
        let sides = view_sides(cam.0 * cam.1);
        let (items, held) = if self.ps2_accuracy { self.ps2_layers(fx, items) } else { (items, Vec::new()) };
        let items = if self.sky_first { sky_first(fx, items) } else { items };
        let stages = self.stage_walk(fx, &items);
        for &k in stages.spec.values() {
            self.spec_group(gpu, fx, k);
        }
        if Self::fit(gpu, &mut self.drawst, (stages.drawst.len() * 4).max(4), "effects stage 2") {
            self.leak_groups.clear();
            self.leak_none = None;
        }
        self.leak_group(gpu, fx, None);
        for &k in stages.leak.values().flatten() {
            self.leak_group(gpu, fx, Some(k));
        }
        if !stages.drawst.is_empty() {
            gpu.queue.put(&self.drawst.0, 0, bytemuck::cast_slice(&stages.drawst));
        }
        // Ground projections: a layer each this frame, and the decal faces when any changed.
        let gps: Vec<u32> = order
            .iter()
            .copied()
            .filter(|&e| {
                e < self.count && fx.elems[e as usize].as_ref().is_some_and(|c| matches!(c.draw, Draw::GroundProj(_)))
            })
            .collect();
        if !gps.is_empty() {
            self.gp_layers(gpu, gps.len() as u32);
        }
        if self.gp_vb.as_ref().is_none_or(|v| v.1 != fx.decal_version) {
            use wgpu::util::DeviceExt;
            let mut verts: Vec<[f32; 3]> = Vec::new();
            let mut ranges = HashMap::new();
            for (e, c) in fx.elems.iter().enumerate() {
                let Some(gp) = c.as_ref().and_then(|c| c.gp.as_ref()) else { continue };
                ranges.insert(e as u32, (verts.len() as u32, gp.verts.len() as u32));
                verts.extend(gp.verts.iter().map(|v| v.to_array()));
            }
            if verts.is_empty() {
                verts.push([0.0; 3]);
            }
            let b = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("effects ground decal"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
            self.gp_vb = Some((b, fx.decal_version, ranges));
        }
        let soft = self.copy_depth(gpu, encoder, target.1, fx, &order);
        // CMoDist / CMoVuDist through DistIter when the scene and its depth can be read (else the passes below).
        let has_dist = order.iter().any(|&e| {
            e < self.count
                && fx.elems[e as usize].as_ref().is_some_and(|c| matches!(c.draw, Draw::Dist | Draw::VuDist(..)))
        });
        let dist_groups = color_tex
            .filter(|t| {
                has_dist
                    && self.dist_iter.fits(&gpu.device, target.2)
                    && t.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)
                    && target.1.texture().usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)
            })
            .map(|t| self.dist_iter.groups(&gpu.device, self.count, target.2, t, target.1));
        let Some(group) = self.draw_group.as_ref() else { return 0 };
        let (color, depth, size) = target;
        let (proj, view, eye) = cam;
        let u = DrawU {
            proj: proj.to_cols_array_2d(),
            fog_color: [fog_color[0], fog_color[1], fog_color[2], 1.0],
            fog: [fog[0], fog[1].max(fog[0] + 1.0), self.linearize as u32 as f32, soft as u32 as f32],
            clip: [clip[0], clip[1], size[0] as f32, size[1] as f32],
            glyphs: self.dmgnum.as_ref().map_or([[0.0; 4]; 22], |d| d.1),
            view: view.to_cols_array_2d(),
            light_col: self.light.map_or([0.0; 4], |(_, c, _)| {
                let c = self.light_two.map_or(c, |t| t[1]);
                [c.x, c.y, c.z, 1.0]
            }),
            light_col2: self.light.and(self.light_two).map_or([0.0; 4], |t| [t[3].x, t[3].y, t[3].z, 1.0]),
            ambient: self.light.map_or([0.0; 4], |(_, _, a)| {
                let g = crate::fx::elem::ambient_ref(a);
                [g.x, g.y, g.z, 0.0]
            }),
            lod: [super::lod_bias(), 0.0, 0.0, 0.0],
        };
        gpu.queue.put(&self.draw_u, 0, bytemuck::bytes_of(&u));
        let mut u_rt = u;
        u_rt.fog[2] = 0.0;
        u_rt.fog[3] = 0.0;
        gpu.queue.put(&self.draw_u_rt, 0, bytemuck::bytes_of(&u_rt));
        // FUN_10040e70 steps 2-4: each projection's image, cleared to 0 (depth 1), the mesh as its mode draws it.
        let mut gp_layer: HashMap<u32, usize> = HashMap::new();
        if let (Some((_, views, _)), Some(g_rt)) = (self.gp_rt.as_ref(), self.draw_group_rt.as_ref()) {
            for (k, &e) in gps.iter().enumerate() {
                let (Some(c), Some(view_k)) = (fx.elems[e as usize].as_ref(), views.get(k)) else { continue };
                let Draw::GroundProj(id) = c.draw else { continue };
                let Some(Some(m)) = self.meshes.get(id as usize) else { continue };
                gp_layer.insert(e, k);
                let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("effects ground image"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: view_k,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.gp_depth,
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
                let class = blend_class(c.blend, !m.mmb).unwrap_or(2);
                rp.set_pipeline(&self.pipes.gp_rt_pipes[&(class, c.flags & 0x1000 != 0)]);
                rp.set_bind_group(0, g_rt, &[]);
                rp.set_vertex_buffer(0, m.vb.slice(..));
                let base = e * PER_ELEM;
                for (tex, range, _) in &m.groups {
                    let variant = if m.mmb { 2 } else { 0 } + tex.is_none() as u32;
                    rp.set_bind_group(1, self.tex_bind(*tex, stages.s0_mip.get(&e).copied().unwrap_or(true)), &[]);
                    rp.draw(range.clone(), base + variant..base + variant + 1);
                }
            }
        }
        // Lens flares count their visible sky samples against this frame's scene depth first.
        let flares: Vec<u32> = fx
            .draw_order()
            .into_iter()
            .filter(|&e| {
                fx.elems[e as usize]
                    .as_ref()
                    .is_some_and(|c| matches!(c.draw, Draw::Sprite(id) if fx.reg.sprite_is_flare(id)))
            })
            .collect();
        if !flares.is_empty() {
            let mut view_rot = view;
            view_rot.w_axis = glam::Vec4::W;
            let fu = FlareU {
                proj: proj.to_cols_array_2d(),
                view_rot: view_rot.to_cols_array_2d(),
                eye: [eye.x, eye.y, eye.z, 1.0],
                info: [self.count as f32, 0.0, 0.0, 0.0],
            };
            gpu.queue.put(&self.flare_u, 0, bytemuck::bytes_of(&fu));
            let key = ([self.elems.clone(), self.slots.0.clone(), self.outs.clone()], depth.clone());
            let fg = self.flare_group.get(key, || {
                gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("effects flare"),
                    layout: &self.pipes.flare_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: self.flare_u.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: self.elems.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 2, resource: self.slots.0.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 3, resource: self.outs.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(depth) },
                    ],
                })
            });
            let mut cp = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("effects flare"),
                timestamp_writes: None,
            });
            cp.set_pipeline(&self.pipes.flare_vis);
            cp.set_bind_group(0, &fg, &[]);
            cp.dispatch_workgroups(self.count.div_ceil(64), 1, 1);
        }
        let new_pass = |encoder: &mut wgpu::CommandEncoder| {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("effects"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: color,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: depth,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            pass.set_bind_group(0, group, &[]);
            pass
        };
        // FUN_10042d00: the scene so far copied, then squeezed and flipped into the 256x256 target.
        let squeeze = |encoder: &mut wgpu::CommandEncoder| -> bool {
            let (Some(src), Some((copy, cg)), Some(dc), Some((_, sq))) =
                (copy_src, self.scene_copy.as_ref(), self.dist_copy.as_ref(), self.squeeze.as_ref())
            else {
                return false;
            };
            if scene_read.is_none() {
                encoder.copy_texture_to_texture(src.as_image_copy(), copy.as_image_copy(), src.size());
            }
            let mut sp = dist_copy_pass(encoder, &dc.view);
            sp.set_pipeline(sq);
            sp.set_bind_group(0, scene_read.as_ref().unwrap_or(cg), &[]);
            sp.draw(0..3, 0..1);
            true
        };
        let mut pass = new_pass(encoder);
        // Unknown modes keep the previous element's blend (additive before the first).
        let mut class = 2usize;
        let mut bound: Option<(bool, usize, bool)> = None;
        let mut next_break = 0;
        // floor_pipe: a subtractive element drawn since the last floor (only on the float scene).
        let floor = self.pipes.floor_pipe.clone();
        let mut below = false;
        for (key, e) in items {
            // A subtractive element (class 4, the blend its draw picks) continues a run; anything else after one, or a
            // break, is drawn over the floored scene.
            if let Some(fp) = &floor {
                // The distortions read the scene (copied, squeezed or loaded): drawn over the floored scene whatever
                // their own blend.
                let sub = e & crate::fx::TRAIL_ITEM == 0
                    && fx.elems.get(e as usize).and_then(|c| c.as_ref()).is_some_and(|c| {
                        !matches!(
                            c.draw,
                            Draw::Dist | Draw::VuDist(..) | Draw::DistRing | Draw::DistModel(_) | Draw::DistMorph(_)
                        ) && {
                            let b = match (&c.draw, c.gp.as_ref()) {
                                (Draw::GroundProj(_), Some(gp)) => gp.blend,
                                _ => c.blend,
                            };
                            blend_class(b, false).unwrap_or(class) == 4
                        }
                    });
                let breaking = break_before(breaks, next_break, key).is_some();
                if below && (!sub || breaking) {
                    pass.set_pipeline(fp);
                    pass.draw(0..3, 0..1);
                    bound = None;
                    below = false;
                }
                below |= sub;
            }
            // Another transparent thing farther than this item: it goes first, outside the pass.
            while let Some(i) = break_before(breaks, next_break, key) {
                drop(pass);
                on_break(encoder, i);
                next_break = i + 1;
                pass = new_pass(encoder);
                bound = None;
            }
            // An after-image among the elements (0x1001c930 from the shared depth list).
            if e & crate::fx::TRAIL_ITEM != 0 {
                let slot = e & !crate::fx::TRAIL_ITEM;
                let (Some(tr), Some(g)) =
                    (fx.trails.get(slot as usize).and_then(|t| t.as_ref()), self.trail_group.as_ref())
                else {
                    continue;
                };
                pass.set_pipeline(&self.pipes.trail_pipe);
                bound = None;
                pass.set_bind_group(3, g, &[]);
                pass.draw(0..6 * (tr.count as u32 - 1) * (1 + tr.split as u32), slot..slot + 1);
                continue;
            }
            let Some(c) = fx.elems[e as usize].as_ref() else { continue };
            if e >= self.count {
                continue;
            }
            let base = e * PER_ELEM;
            match c.draw {
                // FUN_100426f0 (CMoDist pass 1): the diamond copied into the 256x256 target at its screen box, 1:1 up
                // to 255 pixels a side and squeezed to 255 beyond (vs_dist_copy); pass 2 the shifted fan sampling it.
                // VuDist: the same diamond n times, each copy holding the last draw (the shift compounds).
                // DistIter: the element's region loaded once, the n copies and fans in compute, written back once.
                Draw::Dist | Draw::VuDist(..) if dist_groups.is_some() => {
                    let (Some([rg, ig, pg]), it) = (dist_groups.as_ref(), &self.dist_iter) else { continue };
                    let n = match c.draw {
                        Draw::VuDist(n, weather) => vu_dist_count(n, weather, fx.weather_density).min(512),
                        _ => 1,
                    };
                    drop(pass);
                    let off = e * it.stride;
                    gpu.queue.put(&it.jobs, off as u64, bytemuck::cast_slice(&[e, 0u32, 0, 0]));
                    {
                        let mut cp = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                            label: Some("effects dist"),
                            timestamp_writes: None,
                        });
                        let args = e as u64 * 32;
                        cp.set_bind_group(0, group, &[]);
                        cp.set_bind_group(1, rg, &[off]);
                        cp.set_pipeline(&it.pipes.region);
                        cp.dispatch_workgroups(1, 1, 1);
                        cp.set_bind_group(1, ig, &[off]);
                        cp.set_pipeline(&it.pipes.load);
                        cp.dispatch_workgroups_indirect(&it.args, args);
                        for _ in 0..n {
                            cp.set_pipeline(&it.pipes.copy);
                            cp.dispatch_workgroups_indirect(&it.args, args + 16);
                            cp.set_pipeline(&it.pipes.fan);
                            cp.dispatch_workgroups_indirect(&it.args, args);
                        }
                    }
                    pass = new_pass(encoder);
                    pass.set_pipeline(&it.pipes.put[&(c.flags & 0x1000 != 0)]);
                    pass.set_bind_group(1, pg, &[]);
                    pass.draw(0..12, base..base + 1);
                    bound = None;
                }
                Draw::Dist | Draw::VuDist(..) => {
                    let (Some(src), Some((copy, cg)), Some(dc), Some((_, cp))) =
                        (copy_src, self.scene_copy.as_ref(), self.dist_copy.as_ref(), self.dist_copy_pipe.as_ref())
                    else {
                        continue;
                    };
                    let n = match c.draw {
                        Draw::VuDist(n, weather) => vu_dist_count(n, weather, fx.weather_density).min(64),
                        _ => 1,
                    };
                    for _ in 0..n {
                        drop(pass);
                        if scene_read.is_none() {
                            encoder.copy_texture_to_texture(src.as_image_copy(), copy.as_image_copy(), src.size());
                        }
                        {
                            let mut cpass = dist_copy_pass(encoder, &dc.view);
                            cpass.set_pipeline(cp);
                            cpass.set_bind_group(0, group, &[]);
                            cpass.set_bind_group(1, scene_read.as_ref().unwrap_or(cg), &[]);
                            cpass.draw(0..6, base..base + 1);
                        }
                        pass = new_pass(encoder);
                        pass.set_pipeline(&self.pipes.dist_pipes[&(c.flags & 0x1000 != 0)]);
                        pass.set_bind_group(1, &dc.mirror, &[]);
                        pass.draw(0..12, base..base + 1);
                    }
                    bound = None;
                }
                // FUN_10182700: the faces around the element with its image (CLAMP), in op 0x43's blend.
                Draw::GroundProj(_) => {
                    let (Some(&k), Some((vb, _, ranges)), Some((_, _, groups)), Some(gp)) = (
                        gp_layer.get(&e),
                        self.gp_vb.as_ref(),
                        self.gp_rt.as_ref(),
                        c.gp.as_ref().filter(|g| !g.verts.is_empty()),
                    ) else {
                        continue;
                    };
                    let Some(&(first, n)) = ranges.get(&e).filter(|r| r.1 > 0) else { continue };
                    let cl = blend_class(gp.blend, false).unwrap_or(class);
                    pass.set_pipeline(&self.pipes.gp_decal_pipes[&(cl, c.flags & 0x1000 != 0)]);
                    bound = None;
                    pass.set_bind_group(1, &groups[k], &[]);
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.draw(first..first + n, base..base + 1);
                }
                // FUN_10043720: the scene squeezed into the 256x256 copy (FUN_10042d00), which the ring samples at
                // its screen points; retail's soft, shifted band.
                Draw::DistRing => {
                    let Some(dc) = self.dist_copy.as_ref() else { continue };
                    drop(pass);
                    if !squeeze(encoder) {
                        pass = new_pass(encoder);
                        bound = None;
                        continue;
                    }
                    pass = new_pass(encoder);
                    class = blend_class(c.blend, false).unwrap_or(class);
                    pass.set_pipeline(&self.pipes.distring_pipes[&(class, c.flags & 0x1000 != 0)]);
                    bound = None;
                    pass.set_bind_group(1, &dc.mirror, &[]);
                    pass.draw(0..3 * 2 * 255 * 3, base..base + 1);
                }
                // FUN_10043320: the scene squeezed into the 256x256 copy (FUN_10042d00), then the mesh's DistModel ranges
                // over it (WRAP).
                Draw::DistModel(id) => {
                    let Some(Some(m)) = self.meshes.get(id as usize) else { continue };
                    let Some(dc) = self.dist_copy.as_ref() else { continue };
                    let g = &dc.wrap;
                    if m.dist.is_empty() {
                        continue;
                    }
                    drop(pass);
                    if !squeeze(encoder) {
                        pass = new_pass(encoder);
                        bound = None;
                        continue;
                    }
                    pass = new_pass(encoder);
                    class = blend_class(c.blend, false).unwrap_or(class);
                    pass.set_pipeline(&self.pipes.distmodel_pipes[&(class, c.flags & 0x1000 != 0)]);
                    bound = None;
                    pass.set_bind_group(1, g, &[]);
                    pass.set_vertex_buffer(0, m.vb.slice(..));
                    for r in &m.dist {
                        pass.draw(r.clone(), base..base + 1);
                    }
                }
                // FUN_10043590: the scene squeezed into the 256x256 copy (FUN_10042d00), then the morph's triangles over
                // it (WRAP; no texture).
                Draw::DistMorph(id) => {
                    let Some(m) = fx.reg.morph_data_of(id) else { continue };
                    let Some(dc) = self.dist_copy.as_ref() else { continue };
                    let g = &dc.wrap;
                    drop(pass);
                    if !squeeze(encoder) {
                        pass = new_pass(encoder);
                        bound = None;
                        continue;
                    }
                    pass = new_pass(encoder);
                    class = blend_class(c.blend, false).unwrap_or(class);
                    pass.set_pipeline(&self.pipes.distmorph_pipes[&(class, c.flags & 0x1000 != 0)]);
                    bound = None;
                    pass.set_bind_group(1, g, &[]);
                    pass.draw(0..m.t * 3, base..base + 1);
                }
                // CMoD3mSpecularElem: one pass with the specular stage; no 'I' blend, per-run variants (FUN_100412b0).
                Draw::Mesh(id) if stages.spec.contains_key(&e) => {
                    let k = stages.spec[&e];
                    let (Some(Some(m)), Some(sg)) = (self.meshes.get(id as usize), self.spec_groups.get(&k)) else {
                        continue;
                    };
                    // FUN_10041160 -> FUN_100759c0: the tint copy into the shared target of the image's size first
                    // (vs_spec_copy skips C = 0x80808080).
                    let size = self.spec_views[&(k.0, k.1)].2;
                    if let Some((_, target)) = self.copy_targets.get(&size) {
                        drop(pass);
                        {
                            let mut cp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("effects tint copy"),
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: target,
                                    depth_slice: None,
                                    resolve_target: None,
                                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                                })],
                                depth_stencil_attachment: None,
                                timestamp_writes: None,
                                occlusion_query_set: None,
                                multiview_mask: None,
                            });
                            cp.set_pipeline(&self.pipes.copy_pipe);
                            cp.set_bind_group(0, group, &[]);
                            cp.set_bind_group(1, self.spec_src.get(&k.0).filter(|_| !k.1).unwrap_or(&self.white), &[]);
                            cp.draw(0..3, e..e + 1);
                        }
                        pass = new_pass(encoder);
                        bound = None;
                    }
                    class = blend_class(c.blend, false).unwrap_or(class);
                    let key = (false, class + 32, c.flags & 0x1000 != 0);
                    if bound != Some(key) {
                        pass.set_pipeline(&self.pipes.spec_pipes[&(class, key.2)]);
                        bound = Some(key);
                    }
                    pass.set_bind_group(2, sg, &[]);
                    pass.set_bind_group(3, self.leak_bind(&stages, e), &[]);
                    pass.set_vertex_buffer(0, m.vb.slice(..));
                    let grouped = m.groups.iter().any(|g| g.2);
                    let mip = stages.s0_mip.get(&e).copied().unwrap_or(true);
                    for (tex, range, named) in &m.groups {
                        let variant = if !grouped {
                            11
                        } else if *named {
                            10
                        } else {
                            12
                        };
                        pass.set_bind_group(1, self.tex_bind(*tex, mip), &[]);
                        pass.draw(range.clone(), base + variant..base + variant + 1);
                    }
                }
                Draw::Mesh(id) => {
                    let Some(Some(m)) = self.meshes.get(id as usize) else { continue };
                    class = blend_class(c.blend, !m.mmb).unwrap_or(class);
                    let key = (false, class, c.flags & 0x1000 != 0 && !held.contains(&e));
                    if bound != Some(key) {
                        pass.set_pipeline(&self.pipes.mesh_pipes[&(class, key.2)]);
                        bound = Some(key);
                    }
                    pass.set_vertex_buffer(0, m.vb.slice(..));
                    let mip = stages.s0_mip.get(&e).copied().unwrap_or(true);
                    for (tex, range, _) in &m.groups {
                        let variant = if m.mmb { 2 } else { 0 } + tex.is_none() as u32;
                        pass.set_bind_group(1, self.tex_bind(*tex, mip), &[]);
                        pass.draw(range.clone(), base + variant..base + variant + 1);
                    }
                    // Water reflections (ours): a flat mesh of the zone's own effects, over itself, before anything
                    // nearer draws.
                    let near_level =
                        |w: &crate::render::reflect::FxWater| c.back.is_none_or(|b| w.near_level(b.world.y));
                    if let Some(wr) = self.water.as_ref().filter(|w| {
                        m.flat.is_some() && near_level(w) && fx.zone_owned(c.inst) && may_show(c, m.radius, &sides)
                    }) {
                        drop(pass);
                        let mut wp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("effects water reflection"),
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
                        wp.set_pipeline(&wr.pipes[key.2 as usize]);
                        wp.set_bind_group(0, &wr.group, &[]);
                        wp.set_vertex_buffer(0, m.vb.slice(..));
                        for (tex, range, _) in &m.groups {
                            wp.set_bind_group(1, self.tex_bind(*tex, mip), &[]);
                            wp.draw(range.clone(), e..e + 1);
                        }
                        drop(wp);
                        pass = new_pass(encoder);
                        bound = None;
                    }
                }
                Draw::Sprite(id) if fx.reg.sprite_is_flare(id) => {
                    pass.set_pipeline(&self.pipes.flare_pipe);
                    bound = None;
                    let r = fx.reg.sprites[id as usize];
                    let tex = fx.reg.libs[r.0].sprites.get(&r.1).and_then(|s| s.texture);
                    pass.set_bind_group(1, self.tex_bind(tex, stages.s0_mip.get(&e).copied().unwrap_or(true)), &[]);
                    pass.set_bind_group(3, self.leak_bind(&stages, e), &[]);
                    pass.draw(0..6 * fx.reg.sprite_at[id as usize].1, base..base + 1);
                }
                Draw::Sprite(id) => {
                    class = blend_class(c.blend, false).unwrap_or(class);
                    let key = (true, class, false);
                    if bound != Some(key) {
                        pass.set_pipeline(&self.pipes.sprite_pipes[&class]);
                        bound = Some(key);
                    }
                    let r = fx.reg.sprites[id as usize];
                    let tex = fx.reg.libs[r.0].sprites.get(&r.1).and_then(|s| s.texture);
                    pass.set_bind_group(1, self.tex_bind(tex, stages.s0_mip.get(&e).copied().unwrap_or(true)), &[]);
                    let quads = fx.reg.sprite_at[id as usize].1;
                    match c.parts {
                        Some((_, n)) => pass.draw(0..6, base..base + n.min(PER_ELEM)),
                        None => pass.draw(0..6 * quads, base..base + 1),
                    }
                }
                Draw::Morph(id) => {
                    let Some(m) = fx.reg.morph_data_of(id) else { continue };
                    class = blend_class(c.blend, false).unwrap_or(class);
                    let key = (true, class + 8, c.flags & 0x1000 != 0);
                    if bound != Some(key) {
                        pass.set_pipeline(&self.pipes.morph_pipes[&(class, key.2)]);
                        bound = Some(key);
                    }
                    pass.set_bind_group(
                        1,
                        self.tex_bind(m.texture, stages.s0_mip.get(&e).copied().unwrap_or(true)),
                        &[],
                    );
                    pass.draw(0..m.t * 3, base..base + 1);
                }
                // Up to 3 ring pairs of 2S triangles (S <= 255); vs_ring hides the rest.
                Draw::Ring => {
                    class = blend_class(c.blend, true).unwrap_or(class);
                    let key = (true, class + 24, c.flags & 0x1000 != 0);
                    if bound != Some(key) {
                        pass.set_pipeline(&self.pipes.ring_pipes[&(class, key.2)]);
                        bound = Some(key);
                    }
                    pass.set_bind_group(1, &self.white, &[]);
                    pass.draw(0..3 * 2 * 255 * 3, base..base + 1);
                }
                Draw::DamValue => {
                    let Some((g, _)) = self.dmgnum.as_ref() else { continue };
                    class = blend_class(c.blend, false).unwrap_or(class);
                    let key = (true, class + 16, false);
                    if bound != Some(key) {
                        pass.set_pipeline(&self.pipes.damv_pipes[&class]);
                        bound = Some(key);
                    }
                    pass.set_bind_group(1, g, &[]);
                    pass.draw(0..6 * 16, base..base + 1);
                }
                Draw::None => {}
            }
        }
        if below && let Some(fp) = &floor {
            pass.set_pipeline(fp);
            pass.draw(0..3, 0..1);
        }
        // FUN_100125c0: the flares' glare over the whole view, once the effects are drawn.
        if !flares.is_empty() {
            pass.set_pipeline(&self.pipes.glare_pipe);
            pass.set_bind_group(1, &self.white, &[]);
            for e in flares {
                pass.draw(0..3, e * PER_ELEM..e * PER_ELEM + 1);
            }
        }
        next_break
    }
}

/// EffectsGpu::floor_pipe: a full-view triangle of zero under BlendOperation::Max (alpha too, as the 8-bit target
/// clamped it), with no bindings, so
/// the element passes' groups stay bound.
fn floor_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("effects floor"),
        source: wgpu::ShaderSource::Wgsl(
            "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
                let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
                return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
            }
            @fragment fn fs() -> @location(0) vec4<f32> { return vec4<f32>(0.0); }"
                .into(),
        ),
    });
    let max = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Max,
    };
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("effects floor"),
        bind_group_layouts: &[],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("effects floor"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState { color: max, alpha: max }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// The sort key a sky element carries in retail's data, or more: the stars 50000, the weather's cloud layers 30000 and
/// 40000, the sun's disc and glow and the moon 20000 (their lens flares are -10000, drawn last over everything). Every
/// other element's key is its view depth, which the draw table clamps to 512.
pub const SKY_KEY: f32 = 10000.0;

/// The break key that draws a pass between the sky elements and the rest (sky_first): after the sky's, before any
/// other item and any other break (all keyed by view depth).
pub const SKY_BREAK: f32 = f32::MAX / 2.0;

/// `items` with the sky's elements first, keyed f32::MAX so a SKY_BREAK break (the Sky setting's veil, render/
/// clouds.rs: what they drew put under the clouds) comes after them and before the rest; each group keeps its order.
/// The sky's: key SKY_KEY or more but the sun's disc and glow (fx sky_veil_kind 3: its wide glow lights the clouds
/// round the sun, so it stays over them, dimmed as a whole), and the weather's `star` folder (its pole star is keyed
/// by its view depth). Retail's table already puts them in its first bucket (clamped to 512), mixed only with effects
/// farther than that, which then come after the break.
fn sky_first(fx: &Effects, items: Vec<(f32, u32)>) -> Vec<(f32, u32)> {
    sky_first_by(items, |e| e & crate::fx::TRAIL_ITEM == 0 && is_sky(fx, e as usize))
}

/// Whether element `e` is one of the sky's (sky_first): a weather's, keyed SKY_KEY or more but the sun's glow, or in
/// its `star` folder.
fn is_sky(fx: &Effects, e: usize) -> bool {
    fx.elems.get(e).and_then(|c| c.as_ref()).is_some_and(|c| {
        fx.insts.get(c.inst).and_then(|x| x.as_ref()).is_some_and(|x| {
            matches!(x.owner, crate::fx::Owner::Weather(_)) && (x.star || c.key >= SKY_KEY && x.veil != 3)
        })
    })
}

/// Whether any of the sky's elements (sky_first) is drawn this frame: only then is the scene kept for the Sky
/// setting's veil (render/clouds.rs).
pub fn has_sky(fx: &Effects) -> bool {
    fx.elems
        .iter()
        .enumerate()
        .any(|(e, c)| c.as_ref().is_some_and(|c| c.draw != Draw::None && !c.hidden) && is_sky(fx, e))
}

fn sky_first_by(items: Vec<(f32, u32)>, sky: impl Fn(u32) -> bool) -> Vec<(f32, u32)> {
    let (mut first, rest): (Vec<_>, Vec<_>) = items.into_iter().partition(|&(_, e)| sky(e));
    for f in &mut first {
        f.0 = f32::MAX;
    }
    // The rest under the break whatever their key (water_first keys its sheets infinite).
    first.extend(rest.into_iter().map(|(k, e)| (k.min(f32::MAX / 4.0), e)));
    first
}

/// The next break (from `next`) farther than an item at `key`, if any: breaks are back to front, so it is `next`
/// when its key is larger.
fn break_before(breaks: &[f32], next: usize, key: f32) -> Option<usize> {
    breaks.get(next).filter(|&&b| b > key).map(|_| next)
}

#[cfg(test)]
mod tests {
    /// With the Sky setting's clouds, retail's sky elements come first (each group in its order), the clouds' break
    /// right after them, and every other item and break after it.
    #[test]
    fn clouds_break_after_the_sky() {
        use super::{SKY_BREAK, break_before, sky_first_by};
        // Retail's order: the sky (2, 4) clamped to 512 among a far effect (3), then nearer ones and a flare (7).
        // A water sheet (1) water_first keyed infinite.
        let items = vec![(f32::INFINITY, 1), (512.0, 2), (512.0, 3), (512.0, 4), (80.0, 5), (10.0, 6), (0.0, 7)];
        let out = sky_first_by(items, |e| e == 2 || e == 4);
        assert_eq!(out.iter().map(|i| i.1).collect::<Vec<_>>(), [2, 4, 1, 3, 5, 6, 7]);
        // The clouds (break 0) then a faded actor at 50 (break 1).
        let breaks = [SKY_BREAK, 50.0];
        let mut next = 0;
        let mut drawn = Vec::new();
        for (key, e) in out {
            while let Some(i) = break_before(&breaks, next, key) {
                drawn.push(format!("b{i}"));
                next = i + 1;
            }
            drawn.push(e.to_string());
        }
        assert_eq!(drawn, ["2", "4", "b0", "1", "3", "5", "b1", "6", "7"]);
    }

    /// The reflection's view test: a sheet ahead, or one off to the side that still reaches the view's edge, may show;
    /// one wholly behind the eye or past a side may not.
    #[test]
    fn sphere_view_test() {
        use glam::Vec3;
        let cam = crate::render::Camera {
            eye: Vec3::ZERO,
            target: Vec3::new(0.0, 0.0, 10.0),
            up: Vec3::new(0.0, -1.0, 0.0),
            fov_y: 0.8,
            ..Default::default()
        };
        let sides = super::view_sides(cam.view_proj(16.0 / 9.0));
        assert!(super::sphere_in(&sides, Vec3::new(0.0, 0.0, 50.0), 1.0));
        assert!(!super::sphere_in(&sides, Vec3::new(0.0, 0.0, -20.0), 5.0));
        assert!(super::sphere_in(&sides, Vec3::new(0.0, 0.0, -2.0), 5.0));
        assert!(!super::sphere_in(&sides, Vec3::new(200.0, 0.0, 10.0), 10.0));
        assert!(super::sphere_in(&sides, Vec3::new(200.0, 0.0, 10.0), 200.0));
    }

    /// PS2 Accuracy's water layers: Port Bastok's `down`, `1sea`, `col1` draw `down`, `col1`, `1sea` with the ripples'
    /// depth write dropped; a ripple at the end, or before something else, stays.
    #[test]
    fn ps2_layer_swap() {
        let items = vec![(512.0, 1), (512.0, 2), (512.0, 3), (300.0, 9), (200.0, 2)];
        let (order, held) = super::ps2_layer_order(items, |e| e == 2, |a, b| a == 2 && b == 3);
        assert_eq!(order.iter().map(|i| i.1).collect::<Vec<_>>(), vec![1, 3, 2, 9, 2]);
        assert_eq!(held, vec![2]);
    }

    /// The keyframe tables in one buffer: the curve count, each curve's start moved past the table, then the keys as
    /// f32 bits, so effects.wgsl key_ov finds curve id's keys at keytab[keytab[1 + id].x ..].
    #[test]
    fn key_words_point_past_the_table() {
        let desc = [[0u32, 2], [2, 1], [3, 0]];
        let keys = [[0.0f32, 1.5], [1.0, -2.0], [0.25, 7.0]];
        let w = super::key_words(&desc, &keys);
        let pair = |i: u32| [w[2 * i as usize], w[2 * i as usize + 1]];
        assert_eq!(pair(0)[0], 3);
        for (id, &[start, count]) in desc.iter().enumerate() {
            let [at, n] = pair(1 + id as u32);
            assert_eq!(n, count);
            for k in 0..count {
                let [t, v] = pair(at + k);
                assert_eq!([f32::from_bits(t), f32::from_bits(v)], keys[(start + k) as usize]);
            }
        }
        assert_eq!(w.len(), 2 * (1 + desc.len() + keys.len()));
    }

    /// A sheet lying flat is flat (either facing); a box, or a sheet with a large wall, is not.
    #[test]
    fn flat_meshes_for_water() {
        let v = |x: f32, y: f32, z: f32| crate::fx::lib::MeshVertex { pos: [x, y, z], ..Default::default() };
        let sheet = [v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(0.0, 0.0, 10.0)];
        let flipped = [sheet[0], sheet[2], sheet[1]];
        let wall = [v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(0.0, 10.0, 0.0)];
        assert!(super::is_flat(&sheet) && super::is_flat(&flipped));
        assert!(!super::is_flat(&[sheet, wall].concat()));
        assert!(!super::is_flat(&[]));
    }

    /// A faded actor at view depth 10 between effects at 30, 12 (behind it) and 8, 2 (in front): it goes after the
    /// farther two and before the nearer two; a second one at 1 goes after all of them (the caller draws it).
    #[test]
    fn breaks_interleave_by_depth() {
        let items = [30.0f32, 12.0, 8.0, 2.0];
        let breaks = [10.0f32, 1.0];
        let (mut next, mut out) = (0usize, Vec::new());
        for (k, &key) in items.iter().enumerate() {
            while let Some(i) = super::break_before(&breaks, next, key) {
                out.push(format!("actor{i}"));
                next = i + 1;
            }
            out.push(format!("fx{k}"));
        }
        assert_eq!(out, ["fx0", "fx1", "actor0", "fx2", "fx3"]);
        assert_eq!(next, 1);
    }

    #[test]
    fn vu_dist_weather_density() {
        use super::vu_dist_count;
        assert_eq!(vu_dist_count(19, true, 0.0), 19);
        assert_eq!(vu_dist_count(40, false, 0.0), 40);
        assert_eq!(vu_dist_count(40, true, 1.0), 20);
        assert_eq!(vu_dist_count(41, true, 1.0), 20);
        assert_eq!(vu_dist_count(40, true, 0.0), 0);
    }

    use super::*;
    use crate::fx::elem::{Elem, update_ref};

    /// FUN_10042d00's copy pass (render/squeeze.wgsl) against a CPU reference: a 320x200 source whose texel (x, y)
    /// holds (x, y, 0), squeezed into 256x256; texel (i, j) is the linear, MIRROR sample at u = (i W / 256 - 0.5) / W,
    /// v = (H - 0.5) / H - j / 256 (so row 0 holds the bottom of the screen), alpha 0x80.
    #[test]
    fn squeeze_matches_retail_mapping() {
        let Ok(gpu) = Gpu::headless() else { return };
        let (w, h) = (320u32, 200u32);
        let fmt = wgpu::TextureFormat::Rgba8Unorm;
        let src = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: fmt,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let texel = |x: u32, y: u32| [(x * 255 / (w - 1)) as u8, (y * 255 / (h - 1)) as u8, 0u8, 255u8];
        let px: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| texel(x, y))).collect();
        gpu.queue.write_texture(
            src.as_image_copy(),
            &px,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            src.size(),
        );
        let eg = EffectsGpu::new(&gpu, fmt).unwrap();
        let view = src.create_view(&Default::default());
        let g = EffectsGpu::tex_group(&gpu.device, &eg.pipes.tex_layout, &eg.pipes.copy_sampler, &view);
        let dst = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: fmt,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let dv = dst.create_view(&Default::default());
        let pipe = EffectsGpu::squeeze_pipe(&gpu.device, &eg.pipes.tex_layout, fmt);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &dv,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(&pipe);
            p.set_bind_group(0, &g, &[]);
            p.draw(0..3, 0..1);
        }
        let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256 * 4 * 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            dst.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(1024), rows_per_image: Some(256) },
            },
            dst.size(),
        );
        gpu.queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        let out = buf.slice(..).get_mapped_range().unwrap().to_vec();
        // Bilinear with MIRROR addressing, per channel.
        let mirror = |k: i32, n: i32| {
            let m = k.rem_euclid(2 * n);
            if m < n { m } else { 2 * n - 1 - m }
        };
        let sample = |u: f32, v: f32, c: usize| {
            let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
            let (x0, y0) = (x.floor(), y.floor());
            let (fx, fy) = (x - x0, y - y0);
            let at = |dx: i32, dy: i32| {
                let t = texel(mirror(x0 as i32 + dx, w as i32) as u32, mirror(y0 as i32 + dy, h as i32) as u32);
                t[c] as f32
            };
            (at(0, 0) * (1.0 - fx) + at(1, 0) * fx) * (1.0 - fy) + (at(0, 1) * (1.0 - fx) + at(1, 1) * fx) * fy
        };
        for (i, j) in [(0u32, 0u32), (1, 1), (128, 128), (255, 255), (37, 200), (200, 17)] {
            let u = (i as f32 * w as f32 / 256.0 - 0.5) / w as f32;
            let v = (h as f32 - 0.5) / h as f32 - j as f32 / 256.0;
            let o = (j * 1024 + i * 4) as usize;
            for c in 0..2 {
                let want = sample(u, v, c);
                assert!(
                    (out[o + c] as f32 - want).abs() <= 2.0,
                    "texel ({i}, {j}) channel {c}: {} vs {want}",
                    out[o + c]
                );
            }
            assert_eq!(out[o + 3], 128, "alpha at ({i}, {j})");
        }
    }

    /// The draw-order stage state (FUN_100412b0 and the element draws): a grouped specular draw leaves stage 2 set for
    /// the next no-groups specular mesh or lens flare until a D3a / D3b / VuDist / grouped D3m draw disables it; stage
    /// 0 loses MIPFILTER after a CMoDist copy; the grouped stage's MIPFILTER needs bump mapping too.
    #[test]
    fn stage_walk_leak_and_mips() {
        let sp = |i: usize, clamp: bool| crate::fx::SpecTex { tex: (0, i), cube: false, clamp };
        let items = [
            (0, StageDraw::SpecFlat(sp(9, false))),
            (1, StageDraw::SpecGrouped(sp(1, true))),
            (2, StageDraw::Keeps),
            (3, StageDraw::SpecFlat(sp(2, false))),
            (4, StageDraw::Flare),
            (5, StageDraw::Dist),
            (6, StageDraw::Disables),
            (7, StageDraw::Flare),
            (8, StageDraw::SpecGrouped(sp(3, false))),
            (9, StageDraw::Disables),
            (10, StageDraw::SpecFlat(sp(4, false))),
        ];
        let w = stage_walk(&items, 11, true, false);
        assert_eq!(w.drawst, vec![0, 0, 0, 2, 2, 0, 0, 0, 0, 0, 0]);
        assert_eq!(w.leak[&3], Some(((0, 1), false, true, false)));
        assert_eq!(w.leak[&7], None);
        assert_eq!(w.spec[&1], ((0, 1), false, true, false), "stage 2: no MIPFILTER without bump mapping");
        assert_eq!(w.spec[&3], ((0, 2), false, false, true), "stage 1 follows the Mip Mapping setting");
        assert!(w.s0_mip[&5] && !w.s0_mip[&6] && !w.s0_mip[&10]);
        let w = stage_walk(&items, 11, true, true);
        assert!(w.spec[&1].3);
        let w = stage_walk(&items, 11, false, true);
        assert!(!w.spec[&1].3 && !w.spec[&3].3 && !w.s0_mip[&0]);
    }

    /// One box mip step: 2 x 2 averages, rounded.
    #[test]
    fn cube_box_mip() {
        let src: Vec<u8> = [0u8, 10, 20, 30].iter().flat_map(|&v| [v, v, v, 255]).collect();
        assert_eq!(box_half(&src, 2, 2), vec![15, 15, 15, 255]);
    }

    /// FUN_100759c0's tint copy (vs_spec_copy / fs_spec_copy) against a CPU reference: target texel i reads u = i / W
    /// (linear, WRAP), so it is the 2 x 2 average of texels i - 1 and i, then sat(2 x C x t) in 8 bits. C =
    /// 0x80808080 (outs 41 = -1) leaves the target as it was; a cube source copies black.
    #[test]
    fn tint_copy_half_texel() {
        let Ok(gpu) = Gpu::headless() else { return };
        let (w, h) = (8u32, 4u32);
        let texel = |x: u32, y: u32| [(x * 30) as u8, (y * 60) as u8, ((x + y) * 17) as u8, 255u8];
        let px: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| texel(x, y))).collect();
        let src =
            super::super::upload_texture(&gpu, &crate::dat::zone::Texture::new(String::new(), 0, w, h, px), false);
        let mut eg = EffectsGpu::new(&gpu, wgpu::TextureFormat::Rgba8Unorm).unwrap();
        // The outs written from here (the update pass fills them in the client).
        eg.outs = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (OUT_WORDS * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        eg.draw_groups(&gpu);
        let sg = EffectsGpu::tex_group(&gpu.device, &eg.pipes.tex_layout, &eg.pipes.nomip_sampler, &src);
        let c = [0.25f32, 0.5, 1.0];
        let run = |eg: &mut EffectsGpu, g41: f32, bits: u32| -> Vec<u8> {
            let mut o = vec![0f32; OUT_WORDS];
            o[23] = 1.0;
            o[41] = g41;
            o[42] = c[1];
            o[43] = c[2];
            gpu.queue.put(&eg.outs, 0, bytemuck::cast_slice(&o));
            let mut el = vec![0u32; w::WORDS];
            el[w::SPEC_BITS] = bits;
            gpu.queue.put(&eg.elems, 0, bytemuck::cast_slice(&el));
            let target = eg.copy_target(&gpu, (w, h)).clone();
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            {
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                p.set_pipeline(&eg.pipes.copy_pipe);
                p.set_bind_group(0, eg.draw_group.as_ref().unwrap(), &[]);
                p.set_bind_group(1, &sg, &[]);
                p.draw(0..3, 0..1);
            }
            let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 256 * h as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            enc.copy_texture_to_buffer(
                eg.copy_targets[&(w, h)].0.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buf,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(256),
                        rows_per_image: Some(h),
                    },
                },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            gpu.queue.submit([enc.finish()]);
            buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            let v = buf.slice(..).get_mapped_range().unwrap().to_vec();
            v
        };
        let out = run(&mut eg, c[0], 0);
        for y in 0..h {
            for x in 0..w {
                for k in 0..3 {
                    let at = |xx: i32, yy: i32| {
                        texel(xx.rem_euclid(w as i32) as u32, yy.rem_euclid(h as i32) as u32)[k] as f32 / 255.0
                    };
                    let (xi, yi) = (x as i32, y as i32);
                    let avg = (at(xi - 1, yi - 1) + at(xi, yi - 1) + at(xi - 1, yi) + at(xi, yi)) / 4.0;
                    let want = ((2.0 * c[k] * avg).min(1.0) * 255.0).round();
                    let got = out[(y * 256 + x * 4) as usize + k] as f32;
                    assert!((got - want).abs() <= 1.0, "({x}, {y}) channel {k}: {got} vs {want}");
                }
            }
        }
        // C = 0x80808080: no copy, the target keeps the last one.
        assert_eq!(run(&mut eg, -1.0, 0), out);
        // A cube on stage 0 read with 2D coordinates: black.
        let cube = run(&mut eg, c[0], 16);
        assert!((0..h).all(|y| (0..w).all(|x| cube[(y * 256 + x * 4) as usize..][..3] == [0, 0, 0])));
    }

    impl EffectsGpu {
        fn read_elems(&self, gpu: &Gpu, n: usize) -> Vec<u32> {
            let size = (n * w::WORDS * 4) as u64;
            let rb = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            enc.copy_buffer_to_buffer(&self.elems, 0, &rb, 0, size);
            gpu.queue.submit([enc.finish()]);
            rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            bytemuck::cast_slice(&rb.slice(..).get_mapped_range().unwrap()).to_vec()
        }
    }

    impl EffectsGpu {
        fn read_back(&self, gpu: &Gpu, n: usize) -> Vec<u32> {
            let size = (n * BACK_WORDS * 4) as u64;
            let rb = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            enc.copy_buffer_to_buffer(&self.back, 0, &rb, 0, size);
            gpu.queue.submit([enc.finish()]);
            rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            bytemuck::cast_slice(&rb.slice(..).get_mapped_range().unwrap()).to_vec()
        }
    }

    impl EffectsGpu {
        fn read_outs(&self, gpu: &Gpu, n: usize) -> Vec<f32> {
            let size = (n * OUT_WORDS * 4) as u64;
            let rb = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            enc.copy_buffer_to_buffer(&self.outs, 0, &rb, 0, size);
            gpu.queue.submit([enc.finish()]);
            rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            bytemuck::cast_slice(&rb.slice(..).get_mapped_range().unwrap()).to_vec()
        }
    }

    /// A timed element spawned this frame (ctl::BORN) is updated but not drawn: its t = 0 sample is the key's
    /// placeholder (Heavens Tower's waterfall sheets flashed at full strength each respawn). It shows from the next
    /// frame; an element without a life (t stays 0) shows at once, and so does a one-tick element (its only frame).
    #[test]
    fn gpu_born_hidden_one_frame() {
        let Ok(gpu) = Gpu::headless() else { return };
        let eye = glam::Vec3::new(0.0, 0.0, -10.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, glam::Vec3::ZERO, glam::Vec3::NEG_Y);
        let mut view_rot = view;
        view_rot.w_axis = glam::Vec4::W;
        let f = Frame {
            dt: 1.0,
            seconds: 1.0 / 60.0,
            dayfrac: 0.5,
            view,
            view_rot,
            eye,
            draw_distance: 2000.0,
            area_light: glam::Vec3::ONE,
            focal: 350.0,
            moon_phase: 0,
            weekday: 0,
        };
        let mut fx = Effects::new();
        fx.reg.ops = vec![0];
        fx.reg.ops_dirty = true;
        for (k, life) in [60.0f32, 0.0, 1.0].into_iter().enumerate() {
            let mut el = Elem::default();
            el.0[w::STATE] = crate::fx::elem::st::ALIVE;
            el.0[w::COLOR] = 0x8080_8080;
            el.0[w::STREAM] = 0;
            el.0[w::SERIAL] = 1 + k as u32;
            el.0[w::PARENT] = crate::fx::elem::NONE;
            el.set(w::LIFE, life);
            el.set(w::MAX_LIFE, life);
            el.0[w::CTRL] = crate::fx::elem::ctl::LIFE_SET | crate::fx::elem::ctl::BORN;
            fx.writes.push(Write::Full(k as u32, Box::new(el)));
            fx.elems.push(None);
        }
        let mut eg = EffectsGpu::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb).unwrap();
        let mut shown = Vec::new();
        for _ in 0..2 {
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            eg.update(&gpu, &mut enc, &mut fx, &f);
            gpu.queue.submit([enc.finish()]);
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            let o = eg.read_outs(&gpu, 3);
            shown.push((o[23], o[OUT_WORDS + 23], o[2 * OUT_WORDS + 23]));
        }
        // The one-tick element expires on the GPU's second update (life 0).
        assert_eq!(shown, vec![(0.0, 1.0, 1.0), (1.0, 1.0, 0.0)]);
    }

    /// An element made behind the walk (ctl::LATE, row 191) runs nothing in the frame it is made: no life step, no
    /// update stream (op 0x01's move), not drawn. Its first update, the next frame, is a whole one and drawn.
    #[test]
    fn gpu_late_runs_nothing_first() {
        let Ok(gpu) = Gpu::headless() else { return };
        let eye = glam::Vec3::new(0.0, 0.0, -10.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, glam::Vec3::ZERO, glam::Vec3::NEG_Y);
        let mut view_rot = view;
        view_rot.w_axis = glam::Vec4::W;
        let f = Frame {
            dt: 1.0,
            seconds: 1.0 / 60.0,
            dayfrac: 0.5,
            view,
            view_rot,
            eye,
            draw_distance: 2000.0,
            area_light: glam::Vec3::ONE,
            focal: 350.0,
            moon_phase: 0,
            weekday: 0,
        };
        let mut fx = Effects::new();
        // Op 0x01: pos += (1, 0, 0) x dt.
        fx.reg.ops = vec![0x01 | 4 << 8, 1f32.to_bits(), 0, 0, 0];
        fx.reg.ops_dirty = true;
        let mut el = Elem::default();
        el.0[w::STATE] = crate::fx::elem::st::ALIVE;
        el.0[w::COLOR] = 0x8080_8080;
        el.0[w::STREAM] = 0;
        el.0[w::SERIAL] = 1;
        el.0[w::PARENT] = crate::fx::elem::NONE;
        el.set(w::LIFE, 60.0);
        el.set(w::MAX_LIFE, 60.0);
        el.0[w::CTRL] = crate::fx::elem::ctl::LATE;
        fx.writes.push(Write::Full(0, Box::new(el)));
        fx.elems.push(None);
        let mut eg = EffectsGpu::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb).unwrap();
        let mut seen = Vec::new();
        for _ in 0..2 {
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            eg.update(&gpu, &mut enc, &mut fx, &f);
            gpu.queue.submit([enc.finish()]);
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            let g = eg.read_elems(&gpu, 1);
            let o = eg.read_outs(&gpu, 1);
            seen.push((f32::from_bits(g[w::POS]), f32::from_bits(g[w::LIFE]), o[23]));
        }
        assert_eq!(seen, vec![(0.0, 60.0, 0.0), (1.0, 59.0, 1.0)]);
    }

    /// A lit ground projection (op-1 flag 16, gaps item 126): the update pass keeps the local 3x3 in outs 32..40 for
    /// the image and writes FUN_100467e0's light direction (the travel direction through the view rotation) to
    /// 41..43; an unlit one leaves 41..43 alone.
    #[test]
    fn gpu_ground_proj_light() {
        let Ok(gpu) = Gpu::headless() else { return };
        let eye = glam::Vec3::new(3.0, -4.0, -10.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, glam::Vec3::ZERO, glam::Vec3::NEG_Y);
        let mut view_rot = view;
        view_rot.w_axis = glam::Vec4::W;
        let f = Frame {
            dt: 1.0,
            seconds: 1.0 / 60.0,
            dayfrac: 0.5,
            view,
            view_rot,
            eye,
            draw_distance: 2000.0,
            area_light: glam::Vec3::ONE,
            focal: 350.0,
            moon_phase: 0,
            weekday: 0,
        };
        let mut fx = Effects::new();
        fx.reg.ops = vec![0];
        fx.reg.ops_dirty = true;
        for (k, flags) in [0x21_0000u32, 0x20_0000].into_iter().enumerate() {
            let mut el = Elem::default();
            el.0[w::STATE] = crate::fx::elem::st::ALIVE;
            el.0[w::KIND] = crate::fx::elem::dk::GROUND_PROJ;
            el.0[w::FLAGS] = flags;
            el.0[w::COLOR] = 0x8080_8080;
            el.0[w::SERIAL] = 1 + k as u32;
            el.0[w::PARENT] = crate::fx::elem::NONE;
            el.set_v3(w::SCALE, glam::Vec3::new(2.0, 3.0, 4.0));
            fx.writes.push(Write::Full(k as u32, Box::new(el)));
            fx.elems.push(None);
        }
        let dir = glam::Vec3::new(0.3, 0.8, -0.5).normalize();
        let mut eg = EffectsGpu::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb).unwrap();
        eg.set_light(Some((dir, glam::Vec3::ONE, glam::Vec3::splat(0.5))));
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        eg.update(&gpu, &mut enc, &mut fx, &f);
        gpu.queue.submit([enc.finish()]);
        gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        let o = eg.read_outs(&gpu, 2);
        let want = view_rot.transform_vector3(dir).normalize();
        let got = glam::Vec3::new(o[41], o[42], o[43]);
        assert!((got - want).length() < 1e-5, "{got} vs {want}");
        for e in 0..2 {
            let l3: Vec<f32> = o[e * OUT_WORDS + 32..e * OUT_WORDS + 41].to_vec();
            assert_eq!(l3, [2.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 4.0], "element {e}");
        }
        assert_eq!(&o[OUT_WORDS + 41..OUT_WORDS + 44], &[0.0, 0.0, 0.0]);
        // One light: no second direction.
        assert_eq!(&o[44..47], &[0.0, 0.0, 0.0]);
        // The two-light mode (bump mapping off): the sun's direction in place of the eased light's, the moon's
        // through the same matrix to 44..46; the unlit element keeps neither.
        let (sun, moon) = (glam::Vec3::new(-0.2, 0.9, 0.4).normalize(), glam::Vec3::new(0.2, -0.9, -0.4).normalize());
        eg.light_two = Some([sun, glam::Vec3::ONE, moon, glam::Vec3::splat(0.1)]);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        eg.update(&gpu, &mut enc, &mut fx, &f);
        gpu.queue.submit([enc.finish()]);
        gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        let o = eg.read_outs(&gpu, 2);
        for (at, d) in [(41, sun), (44, moon)] {
            let (got, want) = (glam::Vec3::new(o[at], o[at + 1], o[at + 2]), view_rot.transform_vector3(d).normalize());
            assert!((got - want).length() < 1e-5, "word {at}: {got} vs {want}");
        }
        assert_eq!(&o[OUT_WORDS + 44..OUT_WORDS + 47], &[0.0, 0.0, 0.0]);
    }

    #[test]
    fn effects_pipes_shared_across_instances_and_formats() {
        let Ok(gpu) = Gpu::headless() else { return };
        let srgb = wgpu::TextureFormat::Rgba8UnormSrgb;
        let hdr = crate::render::tonemap::HDR_FORMAT;
        assert!(!gpu.pipes.effects_ready(srgb));
        assert!(!gpu.pipes.effects_ready(hdr));

        let Ok(eg1) = EffectsGpu::new(&gpu, srgb) else {
            assert!(gpu.pipes.effects_ready(srgb));
            return;
        };
        assert!(gpu.pipes.effects_ready(srgb));
        assert!(!gpu.pipes.effects_ready(hdr));

        let eg2 = EffectsGpu::new(&gpu, srgb).unwrap();
        assert!(Arc::ptr_eq(&eg1.pipes, &eg2.pipes));

        let eg_hdr = EffectsGpu::new(&gpu, hdr).unwrap();
        assert!(gpu.pipes.effects_ready(hdr));
        assert!(!Arc::ptr_eq(&eg1.pipes, &eg_hdr.pipes));
    }

    /// The light mode follows config 0017 and is off in the zones FUN_1017a560 forces (0xb6, 0x2d3, 0x2e6).
    #[test]
    fn lit_mode_by_config_and_zone() {
        use crate::render::bump_lighting;
        assert!(bump_lighting(1, 116) && bump_lighting(1, 0) && bump_lighting(1, 183));
        assert!(!bump_lighting(0, 116));
        for z in [0xb6, 0x2d3, 0x2e6] {
            assert!(!bump_lighting(1, z), "zone {z}");
        }
    }

    /// Update ops 0x53 and 0x60 as Tavnazian Safehold's thunder flash (t_ta/weat/thdr/wez4/frsh) carries them: an element 10 in
    /// front of the eye on the screen centre adds its colour to the flash when the scene depth leaves it visible, and
    /// nothing when the scene hides it (op 0x53 zeroes FADE, so op 0x60 skips).
    #[test]
    fn gpu_thunder_flash() {
        // One device and one EffectsGpu for every case: EffectsGpu::new compiles every effects pipeline, the bulk of
        // the test's time (once per case, this test took minutes on some drivers).
        let Ok(gpu) = Gpu::headless() else { return };
        let mut eg = EffectsGpu::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb).unwrap();
        let eye = glam::Vec3::new(0.0, 0.0, -10.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, glam::Vec3::ZERO, glam::Vec3::NEG_Y);
        let mut view_rot = view;
        view_rot.w_axis = glam::Vec4::W;
        let f = Frame {
            dt: 1.0,
            seconds: 1.0 / 60.0,
            dayfrac: 0.5,
            view,
            view_rot,
            eye,
            draw_distance: 2000.0,
            area_light: glam::Vec3::ONE,
            focal: 350.0,
            moon_phase: 0,
            weekday: 0,
        };
        let mut flash =
            |clear: f32, far_key: f32| flash_at(&gpu, &mut eg, f, (glam::Vec3::ZERO, 0), clear, (50.0, far_key));
        // Visible: B, G, R bytes of the colour at full strength.
        assert_eq!(flash(1.0, 150.0), 0x00c0_8040);
        // Behind scenery: nothing.
        assert_eq!(flash(0.0, 150.0), 0);
        // Beyond the far distance (10 > 5): nothing.
        assert_eq!(flash(1.0, 5.0), 0);
        // Camera-relative (flags bit 2, the Riverne bolts): the offset turned by the view rotation, wherever the eye is;
        // the eye distance still takes the offset as a world point (about 100.5 here, inside near 200).
        let eye = glam::Vec3::new(100.0, 0.0, 0.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, eye + glam::Vec3::Z, glam::Vec3::NEG_Y);
        let mut view_rot = view;
        view_rot.w_axis = glam::Vec4::W;
        let g = Frame { view, view_rot, eye, ..f };
        let mut flash = |pos: glam::Vec3| flash_at(&gpu, &mut eg, g, (pos, 4), 1.0, (200.0, 300.0));
        assert_eq!(flash(glam::Vec3::new(0.0, 0.0, 10.0)), 0x00c0_8040);
        assert_eq!(flash(glam::Vec3::new(0.0, 0.0, -10.0)), 0, "behind the eye");
    }

    /// One element with Tavnazian Safehold's frsh ops (op 0x53, then op 0x60 with near / far) at `pos` with `flags`,
    /// over a scene depth cleared to `clear`: its readback flash word after one update of `eg`. The element is written
    /// whole (slot 0) each call, so nothing carries over from an earlier call.
    fn flash_at(
        gpu: &Gpu,
        eg: &mut EffectsGpu,
        f: Frame,
        (pos, flags): (glam::Vec3, u32),
        clear: f32,
        (near, far): (f32, f32),
    ) -> u32 {
        let f32w = |v: f32| v.to_bits();
        let proj = glam::camera::rh::proj::directx::perspective(1.0, 1.0, 0.1, 1000.0);
        {
            let mut fx = Effects::new();
            fx.reg.ops = vec![
                0x353,
                f32w(8.0),
                f32w(1.0),
                0x760,
                f32w(near),
                f32w(far),
                f32w(4096.0),
                f32w(65536.0),
                f32w(0.0),
                1,
                0,
            ];
            fx.reg.ops_dirty = true;
            let mut el = Elem::default();
            el.0[w::STATE] = crate::fx::elem::st::ALIVE;
            el.0[w::COLOR] = 0xffc0_8040;
            el.0[w::STREAM] = 0;
            el.0[w::SERIAL] = 1;
            el.0[w::FLAGS] = flags;
            el.set_v3(w::POS, pos);
            fx.writes.push(Write::Full(0, Box::new(el)));
            fx.elems.push(None);
            let depth = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::render::DEPTH_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let dv = depth.create_view(&Default::default());
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &dv,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            eg.set_depth(Some((&dv, proj)));
            eg.update(gpu, &mut enc, &mut fx, &f);
            gpu.queue.submit([enc.finish()]);
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            eg.read_back(gpu, 1)[crate::fx::elem::back::FLASH]
        }
    }

    /// Port San d'Oria's auto-start generators (sea, water tint, lamps) run for a while on the GPU and through
    /// the CPU reference of the update stream; every live element must agree.
    #[test]
    /// Op 0x6e on the GPU (MODLOG "Lit D3b / D3m effect elements"): DAT 129 `d_ba/effe/warp/aw01/gr01` at 5 /
    /// 12.5 / 18 from the eye: (w0, w1) = (0, 1), (0.5, 0.5), (1, 0).
    fn gpu_morph_crossfade() {
        let cfg = crate::config::Config::load();
        let Ok(index) = crate::dat::DatIndex::open(&cfg.ffxi_dir()) else { return };
        let Ok(dll) = std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir())) else { return };
        let Ok(gpu) = Gpu::headless() else { return };
        let at = glam::Vec3::new(734.682, -4.18383, -703.631);
        for (d, want) in [(5.0, 0.0), (12.5, 0.5), (18.0, 1.0)] {
            let mut fx = Effects::new();
            fx.set_keys(Arc::new(crate::dat::zone::Keys::from_ffximain(&dll).unwrap()));
            fx.set_global(crate::fx::lib::Library::load(0, index.read(0).unwrap()).unwrap());
            fx.load_zone(crate::fx::lib::Library::load(129, index.read(129).unwrap()).unwrap());
            let mut eg = EffectsGpu::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb).unwrap();
            let eye = at + glam::Vec3::new(0.0, 0.0, d);
            let view = glam::camera::rh::view::look_at_mat4(eye, at, glam::Vec3::NEG_Y);
            let mut view_rot = view;
            view_rot.w_axis = glam::Vec4::W;
            let f = Frame {
                dt: 1.0,
                seconds: 1.0 / 60.0,
                dayfrac: 0.5,
                view,
                view_rot,
                eye,
                draw_distance: 2000.0,
                area_light: glam::Vec3::ONE,
                focal: 350.0,
                moon_phase: 0,
                weekday: 0,
            };
            for _ in 0..4 {
                fx.tick(&f, &crate::fx::NoActors);
                let mut enc = gpu.device.create_command_encoder(&Default::default());
                eg.update(&gpu, &mut enc, &mut fx, &f);
                gpu.queue.submit([enc.finish()]);
                gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
                eg.after_submit(&gpu, &mut fx);
            }
            let g = eg.read_elems(&gpu, fx.elems.len());
            let gr01: Vec<usize> = fx
                .elems
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    c.as_ref().is_some_and(|c| {
                        fx.insts.get(c.inst).and_then(|x| x.as_ref()).is_some_and(|x| x.name == *b"gr01")
                    })
                })
                .map(|(e, _)| e)
                .collect();
            let near = gr01
                .iter()
                .map(|&e| {
                    let gw = &g[e * w::WORDS..(e + 1) * w::WORDS];
                    let p = glam::Vec3::new(
                        f32::from_bits(gw[w::POS]),
                        f32::from_bits(gw[w::POS + 1]),
                        f32::from_bits(gw[w::POS + 2]),
                    );
                    ((p - at).length(), f32::from_bits(gw[w::MORPH_W]), f32::from_bits(gw[w::MORPH_W + 1]))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, w0, w1)) = near else { panic!("no gr01 element") };
            assert!((w0 - want).abs() < 0.05 && (w1 - (1.0 - want)).abs() < 0.05, "{d}: ({w0}, {w1})");
        }
    }

    #[test]
    fn gpu_update_matches_cpu() {
        gpu_update_matches(332);
    }

    /// Uleguerand Range's fog (DAT 105 fog0 and others: ops 0x48, 0x5a scale by depth).
    #[test]
    fn gpu_update_matches_cpu_fog() {
        gpu_update_matches(105);
    }

    fn gpu_update_matches(zone: u32) {
        let cfg = crate::config::Config::load();
        let Ok(index) = crate::dat::DatIndex::open(&cfg.ffxi_dir()) else { return };
        let Ok(dll) = std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir())) else { return };
        let Ok(gpu) = Gpu::headless() else { return };
        let mut fx = Effects::new();
        fx.set_keys(Arc::new(crate::dat::zone::Keys::from_ffximain(&dll).unwrap()));
        fx.set_global(crate::fx::lib::Library::load(0, index.read(0).unwrap()).unwrap());
        fx.load_zone(crate::fx::lib::Library::load(zone, index.read(zone).unwrap()).unwrap());
        let mut eg = EffectsGpu::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb).unwrap();
        let mut cpu: HashMap<u32, Elem> = HashMap::new();
        for tick in 0..40 {
            let eye = glam::Vec3::new(20.0 + tick as f32 * 3.0, -12.0, -40.0 + tick as f32 * 9.0);
            let view = glam::camera::rh::view::look_at_mat4(eye, glam::Vec3::new(20.0, 0.0, 60.0), glam::Vec3::NEG_Y);
            let mut view_rot = view;
            view_rot.w_axis = glam::Vec4::W;
            let f = Frame {
                dt: 1.37,
                seconds: 1.37 / 60.0,
                dayfrac: 0.2 + tick as f32 * 0.01,
                view,
                view_rot,
                eye,
                draw_distance: 2000.0,
                area_light: glam::Vec3::ONE,
                focal: 350.0,
                moon_phase: 0,
                weekday: 0,
            };
            fx.tick(&f, &crate::fx::NoActors);
            // The sort key is the GPU's (last frame's draw): the CPU takes it before the update.
            let pre = eg.read_elems(&gpu, fx.elems.len());
            for (e, c) in cpu.iter_mut() {
                if let Some(&v) = pre.get(*e as usize * w::WORDS + w::KEY_PREV) {
                    c.0[w::KEY_PREV] = v;
                }
            }
            for wr in &fx.writes {
                match wr {
                    Write::Full(e, el) => {
                        cpu.insert(*e, (**el).clone());
                    }
                    Write::Word(e, off, v) => {
                        if let Some(c) = cpu.get_mut(e) {
                            c.0[*off] = *v;
                        }
                    }
                    Write::Parts(..) | Write::LightOff(_) => {}
                }
            }
            let slots: Vec<u32> = fx.slots.iter().flatten().copied().collect();
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            eg.update(&gpu, &mut enc, &mut fx, &f);
            gpu.queue.submit([enc.finish()]);
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            eg.after_submit(&gpu, &mut fx);
            let reg = &fx.reg;
            let key = |id: u32, x: f32, eased: bool, v0: Option<f32>| -> f32 {
                let Some(d) = reg.key_desc.get(id as usize) else { return 0.0 };
                let k = crate::dat::generator::KeyFrame {
                    keys: reg.key_data[d[0] as usize..(d[0] + d[1]) as usize].iter().map(|p| (p[0], p[1])).collect(),
                };
                match v0 {
                    Some(v) => k.sample_v0(x, eased, v),
                    None => k.sample(x, eased),
                }
            };
            for c in cpu.values_mut() {
                update_ref(c, &reg.ops, &key, &slots, &f);
            }
        }
        let n = fx.elems.len();
        let g = eg.read_elems(&gpu, n);
        let mut checked = 0;
        for (e, c) in &cpu {
            if c.0[w::STATE] & crate::fx::elem::st::ALIVE == 0 {
                continue;
            }
            let gw = &g[*e as usize * w::WORDS..(*e as usize + 1) * w::WORDS];
            let gf = |k: usize| f32::from_bits(gw[k]);
            for k in [
                w::POS,
                w::POS + 1,
                w::POS + 2,
                w::ROT,
                w::ROT + 1,
                w::ROT + 2,
                w::SCALE,
                w::SCALE + 1,
                w::SCALE + 2,
                w::FADE,
                w::UV,
                w::UV + 1,
                w::LIFE,
                w::T,
            ] {
                assert!(
                    (gf(k) - c.f(k)).abs() <= 1e-3 * c.f(k).abs().max(1.0),
                    "element {e} word {k}: gpu {} cpu {}",
                    gf(k),
                    c.f(k)
                );
            }
            assert_eq!(gw[w::COLOR], c.0[w::COLOR], "element {e} colour");
            checked += 1;
        }
        println!("{checked} elements agree");
        assert!(checked > 20, "only {checked} elements");
    }

    /// Buburimu's fish (DAT 218 gyl1 / gyb1: no velocity, only the op 0x29 / 0x2b sway) swim on the GPU as the CPU
    /// reference has them.
    #[test]
    fn gpu_fish_sway() {
        let cfg = crate::config::Config::load();
        let Ok(index) = crate::dat::DatIndex::open(&cfg.ffxi_dir()) else { return };
        let Ok(dll) = std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir())) else { return };
        let Ok(gpu) = Gpu::headless() else { return };
        let mut fx = Effects::new();
        fx.set_keys(Arc::new(crate::dat::zone::Keys::from_ffximain(&dll).unwrap()));
        fx.set_global(crate::fx::lib::Library::load(0, index.read(0).unwrap()).unwrap());
        fx.load_zone(crate::fx::lib::Library::load(218, index.read(218).unwrap()).unwrap());
        let mut eg = EffectsGpu::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb).unwrap();
        let mut cpu: HashMap<u32, Elem> = HashMap::new();
        let mut start: HashMap<u32, glam::Vec3> = HashMap::new();
        let eye = glam::Vec3::new(460.0, 15.0, -140.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, glam::Vec3::new(470.0, 22.0, -118.0), glam::Vec3::NEG_Y);
        let mut view_rot = view;
        view_rot.w_axis = glam::Vec4::W;
        let f = Frame {
            dt: 2.0,
            seconds: 2.0 / 60.0,
            dayfrac: 0.4,
            view,
            view_rot,
            eye,
            draw_distance: 2000.0,
            area_light: glam::Vec3::ONE,
            focal: 350.0,
            moon_phase: 0,
            weekday: 0,
        };
        for _ in 0..90 {
            fx.tick(&f, &crate::fx::NoActors);
            for wr in &fx.writes {
                match wr {
                    Write::Full(e, el) => {
                        cpu.insert(*e, (**el).clone());
                        start.insert(*e, el.v3(w::POS));
                    }
                    Write::Word(e, off, v) => {
                        if let Some(c) = cpu.get_mut(e) {
                            c.0[*off] = *v;
                        }
                    }
                    Write::Parts(..) | Write::LightOff(_) => {}
                }
            }
            let slots: Vec<u32> = fx.slots.iter().flatten().copied().collect();
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            eg.update(&gpu, &mut enc, &mut fx, &f);
            gpu.queue.submit([enc.finish()]);
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            eg.after_submit(&gpu, &mut fx);
            let reg = &fx.reg;
            let key = |id: u32, x: f32, eased: bool, v0: Option<f32>| -> f32 {
                let Some(d) = reg.key_desc.get(id as usize) else { return 0.0 };
                let k = crate::dat::generator::KeyFrame {
                    keys: reg.key_data[d[0] as usize..(d[0] + d[1]) as usize].iter().map(|p| (p[0], p[1])).collect(),
                };
                match v0 {
                    Some(v) => k.sample_v0(x, eased, v),
                    None => k.sample(x, eased),
                }
            };
            for c in cpu.values_mut() {
                update_ref(c, &reg.ops, &key, &slots, &f);
            }
        }
        let g = eg.read_elems(&gpu, fx.elems.len());
        let named = |e: u32, n: &[u8; 4]| {
            fx.elems
                .get(e as usize)
                .and_then(|c| c.as_ref())
                .and_then(|c| fx.insts.get(c.inst))
                .and_then(|x| x.as_ref())
                .is_some_and(|x| x.name == *n)
        };
        for n in [b"gyl1", b"gyb1"] {
            let fish: Vec<u32> = cpu.keys().copied().filter(|&e| named(e, n)).collect();
            assert!(!fish.is_empty(), "no {} element", String::from_utf8_lossy(n));
            for e in fish {
                let gw = &g[e as usize * w::WORDS..(e as usize + 1) * w::WORDS];
                let gp = glam::Vec3::new(
                    f32::from_bits(gw[w::POS]),
                    f32::from_bits(gw[w::POS + 1]),
                    f32::from_bits(gw[w::POS + 2]),
                );
                let cp = cpu[&e].v3(w::POS);
                assert!((gp - cp).length() < 1e-2, "{}: gpu {gp} cpu {cp}", String::from_utf8_lossy(n));
                assert!(
                    (gp - start[&e]).length() > 0.3,
                    "{} did not move: {} -> {gp}",
                    String::from_utf8_lossy(n),
                    start[&e]
                );
            }
        }
    }

    /// Update op 0x64 on the GPU (case 0x1004b249): La Theine's pigeons (DAT 202 `f_la/mode/hato/hat2`, emission op
    /// 0x87 and update op 0x64 on slot 0, factor -10 on x) keep their last position and step in the slot, and their
    /// roll is -10 x the turn from the last step to this one.
    #[test]
    fn gpu_bird_bank() {
        let cfg = crate::config::Config::load();
        let Ok(index) = crate::dat::DatIndex::open(&cfg.ffxi_dir()) else { return };
        let Ok(dll) = std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir())) else { return };
        let Ok(gpu) = Gpu::headless() else { return };
        let mut fx = Effects::new();
        fx.set_keys(Arc::new(crate::dat::zone::Keys::from_ffximain(&dll).unwrap()));
        fx.set_global(crate::fx::lib::Library::load(0, index.read(0).unwrap()).unwrap());
        let l = fx.load_zone(crate::fx::lib::Library::load(202, index.read(202).unwrap()).unwrap());
        let hat2 = fx.reg.libs[l].gens.iter().find(|g| g.name == *b"hat2").map(|g| g.node).unwrap();
        fx.start((l, hat2), crate::fx::Owner::Zone).unwrap();
        let mut eg = EffectsGpu::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb).unwrap();
        let eye = glam::Vec3::new(0.0, -20.0, 0.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, glam::Vec3::new(10.0, -20.0, 10.0), glam::Vec3::NEG_Y);
        let mut view_rot = view;
        view_rot.w_axis = glam::Vec4::W;
        let f = Frame {
            dt: 2.0,
            seconds: 2.0 / 60.0,
            dayfrac: 0.3,
            view,
            view_rot,
            eye,
            draw_distance: 2000.0,
            area_light: glam::Vec3::ONE,
            focal: 350.0,
            moon_phase: 0,
            weekday: 0,
        };
        let wrap = |a: f32| {
            if a > std::f32::consts::PI {
                a - std::f32::consts::TAU
            } else if a < -std::f32::consts::PI {
                a + std::f32::consts::TAU
            } else {
                a
            }
        };
        // Per element: the last position and step read back.
        let mut last: HashMap<u32, (glam::Vec3, glam::Vec3)> = HashMap::new();
        let (mut checked, mut banked) = (0, 0);
        for tick in 0..120 {
            fx.tick(&f, &crate::fx::NoActors);
            let fresh: Vec<(u32, glam::Vec3)> = fx
                .writes
                .iter()
                .filter_map(|wr| match wr {
                    Write::Full(e, el) => Some((*e, el.v3(w::POS))),
                    _ => None,
                })
                .collect();
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            eg.update(&gpu, &mut enc, &mut fx, &f);
            gpu.queue.submit([enc.finish()]);
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            eg.after_submit(&gpu, &mut fx);
            let g = eg.read_elems(&gpu, fx.elems.len());
            let birds: Vec<u32> = (0..fx.elems.len() as u32)
                .filter(|&e| {
                    fx.elems[e as usize]
                        .as_ref()
                        .and_then(|c| fx.insts.get(c.inst)?.as_ref())
                        .is_some_and(|x| x.name == *b"hat2")
                })
                .collect();
            for e in birds {
                let gw = &g[e as usize * w::WORDS..(e as usize + 1) * w::WORDS];
                let v3 = |k: usize| {
                    glam::Vec3::new(f32::from_bits(gw[k]), f32::from_bits(gw[k + 1]), f32::from_bits(gw[k + 2]))
                };
                if gw[w::STATE] & crate::fx::elem::st::ALIVE == 0 {
                    last.remove(&e);
                    continue;
                }
                let (pos, roll) = (v3(w::POS), f32::from_bits(gw[w::ROT]));
                // Emission op 0x87 left the start position and a zero step.
                if let Some((_, p0)) = fresh.iter().find(|x| x.0 == e) {
                    last.insert(e, (*p0, glam::Vec3::ZERO));
                }
                let Some(&(prev, step)) = last.get(&e) else { continue };
                let d = pos - prev;
                assert!((v3(w::SLOTS) - pos).length() < 1e-4, "tick {tick}: slot {} pos {pos}", v3(w::SLOTS));
                assert!(
                    (v3(w::SLOTS + 3) - d).length() < 1e-3,
                    "tick {tick}: slot step {} moved {d}",
                    v3(w::SLOTS + 3)
                );
                let a = -step.z.atan2(step.x);
                let turn = (d.x * a.sin() + d.z * a.cos()).atan2(d.x * a.cos() - d.z * a.sin());
                let want = wrap(turn * -10.0);
                // The turn is a difference of nearly equal steps: compare loosely, as rotations.
                let off = (roll - want).rem_euclid(std::f32::consts::TAU);
                assert!(
                    off.min(std::f32::consts::TAU - off) < 0.05,
                    "tick {tick} element {e}: roll {roll}, want {want}"
                );
                checked += 1;
                banked += (step != glam::Vec3::ZERO && roll.abs() > 0.004 && roll.abs() < 1.5) as usize;
                last.insert(e, (pos, d));
            }
        }
        println!("{checked} bird frames checked, {banked} banked");
        // Its path curves gently: about 0.02 rad of roll at 30 fps.
        assert!(checked > 100 && banked > 40, "{checked} checked, {banked} banked");
    }
}

#[cfg(test)]
mod soften_tests {
    use super::soften_alpha;
    use crate::dat::zone::Texture;

    /// A dithered 4-level ring (as the lamps' 'light' DXT3 texture) comes out with smooth alpha and no black edge.
    #[test]
    fn dithered_ring_softens() {
        let (w, h) = (16u32, 16u32);
        let mut rgba = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let d = ((x as f32 - 7.5).powi(2) + (y as f32 - 7.5).powi(2)).sqrt();
                let a = if d < 3.0 {
                    102
                } else if d < 5.0 && (x + y) % 2 == 0 {
                    34
                } else {
                    0
                };
                rgba.extend_from_slice(&if a > 0 { [240, 200, 120, a] } else { [0, 0, 0, 0] });
            }
        }
        let t = Texture::new("light".into(), 0, w, h, rgba);
        let s = soften_alpha(&t).expect("few levels");
        let levels: std::collections::BTreeSet<u8> = s.rgba().chunks(4).map(|p| p[3]).collect();
        assert!(levels.len() > 8, "{levels:?}");
        // Texels just outside the old edge took the glow's colour, not black.
        let i = ((7 * w + 13) * 4) as usize;
        assert!(s.rgba()[i] > 200 && s.rgba()[i + 3] > 0, "{:?}", &s.rgba()[i..i + 4]);
        // Many alpha levels already: left alone.
        let smooth: Vec<u8> = (0..w * h).flat_map(|k| [9, 9, 9, (k % 200) as u8]).collect();
        assert!(soften_alpha(&Texture::new("s".into(), 0, w, h, smooth)).is_none());
    }

    /// East Sarutabaruta's river wash keeps its clear specks; East Ronfaure's lamp glow still softens.
    #[test]
    fn speckled_wash_kept() {
        let Ok(index) = crate::dat::DatIndex::open_stock(&crate::config::Config::load().ffxi_dir()) else { return };
        let tex = |zone: u32, name: &str| {
            let id = crate::dat::zone::file_id(zone);
            let mut lib = crate::fx::lib::Library::load(id, index.read(id).unwrap()).unwrap();
            let k = lib.img_named(name).and_then(|i| lib.texture_at(i)).unwrap_or_else(|| panic!("{name}"));
            lib.textures.swap_remove(k)
        };
        assert!(soften_alpha(&tex(116, "effect  kaw1")).is_none());
        assert!(soften_alpha(&tex(101, "light   light")).is_some());
    }
}

/// What an element's retail draw does to the stages stage_walk follows.
#[derive(Clone, Copy, Debug)]
enum StageDraw {
    /// CMoDist, or a CMoVuDist with particles: its copy pass sets stage 0's MIPFILTER NONE (TSS 0x10353028).
    Dist,
    /// The lens flare (TSS 0x103520a8): reads stage 2.
    Flare,
    /// D3a, D3b, DamValue, a grouped plain D3m or a ground projection's grouped image: disables stage 2.
    Disables,
    /// A grouped specular D3m (TSS 0x103529c8): its stage 2 stays set.
    SpecGrouped(crate::fx::SpecTex),
    /// A specular D3m without texture groups (TSS 0x103528f0): reads stage 2.
    SpecFlat(crate::fx::SpecTex),
    /// Leaves stage 0's MIPFILTER and stage 2 as they are.
    Keeps,
}

/// EffectsGpu::stage_walk over the frame's draws in order; `mips` the Mip Mapping setting, `bump` bump mapping.
fn stage_walk(items: &[(u32, StageDraw)], count: u32, mips: bool, bump: bool) -> StageWalk {
    let s2_mip = mips && bump;
    let mut w = StageWalk { drawst: vec![0; count as usize], ..Default::default() };
    let mut s0 = mips;
    let mut leak: Option<(u32, SpecKey)> = None;
    for &(e, d) in items {
        w.s0_mip.insert(e, s0);
        let read = |w: &mut StageWalk| {
            w.leak.insert(e, leak.map(|l| l.1));
            w.drawst[e as usize] = leak.map_or(0, |l| l.0 + 1);
        };
        match d {
            StageDraw::Dist => s0 = false,
            StageDraw::Flare => read(&mut w),
            StageDraw::Disables => leak = None,
            StageDraw::SpecGrouped(sp) => {
                let k = (sp.tex, sp.cube, sp.clamp, s2_mip);
                w.spec.insert(e, k);
                leak = Some((e, k));
            }
            StageDraw::SpecFlat(sp) => {
                w.spec.insert(e, (sp.tex, sp.cube, sp.clamp, mips));
                read(&mut w);
            }
            StageDraw::Keeps => {}
        }
    }
    w
}

/// One box-filtered mip step of an RGBA image (2 x 2 texels averaged, odd edges repeated).
fn box_half(src: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        for x in 0..nw {
            for c in 0..4 {
                let at = |xx: u32, yy: u32| src[((yy.min(h - 1) * w + xx.min(w - 1)) * 4 + c) as usize] as u32;
                let sum = at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1);
                out[((y * nw + x) * 4 + c) as usize] = ((sum + 2) / 4) as u8;
            }
        }
    }
    out
}
