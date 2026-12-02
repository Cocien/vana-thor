//! The blur effect (retail; config 0xc8, `/localsettings blureffect`): the soft tinted halo round a model with a kind
//! 0x5e chunk (dat::character::Blur: the avatars, Lion II, Prishe II, Nashmeira II, Lilisette II, Arciela II, Iroha II,
//! Selh'teus). Such an actor draws through the faded actors' offscreen target whatever its alpha (FUN_1002b6e0 with
//! FUN_1001d240 / FUN_1001d390's flag), and between that pass and the composite (FUN_1001d3b0):
//!
//! - FUN_10038a80 draws the offscreen target into a 256 x 256 texture (DAT_1047cb08, made once by FUN_10038930), one
//!   quad, LINEAR, colour the texel, alpha MODULATE2X(0x80, the texel's), z off, blending off and the alpha test on
//!   (GREATER 0x60), as traced; that would never clear it. Retail footage shows no trail, so ours clears it and copies
//!   without the test *(inf)*.
//!   One texture for every such actor, each drawing all of it.
//! - FUN_10038e10 draws that texture over the viewport n times (n = the chunk's byte 1), quad i shifted by
//!   (sin a, cos a) x r / 16 pixels, a = (360 i / n + phase) degrees: copies 0..n - 2 colour MODULATE2X(TEX, the
//!   copy's colour), alpha MODULATE4X, SRCALPHA / INVSRCALPHA, alpha test GREATER 0, z off; the last one unshifted,
//!   plain, blending off, alpha test GREATER 0x60. Then the phase moves by the frame ticks.
//!
//! The second target pass in both (DAT_1047cb0c into the renderer's +0x198 surface) only runs with renderer +0x18 set,
//! which comes from DAT_10457c6c: zeroed at start-up (0x100178b5..0x1001799c) and never written again.

use super::{Gpu, Put};

/// One blur actor's draw this frame: the chunk's copies and its phase in whole degrees (blur object +8).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlurDraw {
    pub copies: Vec<(f32, [u8; 4])>,
    pub phase: i32,
}

/// The texture FUN_10038930 makes for the copy.
pub const SIZE: u32 = 256;
/// The most copies a 96-byte chunk holds (from byte 0xc, 8 bytes each).
const MAX_COPIES: usize = 10;
/// Uniform bytes per actor (dynamic offset; the per-actor index is the faded actor's slot).
pub const STRIDE: u64 = 512;

/// FUN_10038e10's shift of copy `i` of `n` (pixels, x right and y down) for a radius `r` at `phase` degrees: the angle
/// in whole degrees times 0.017452778, brought once toward -3.1415..3.1415 by 6.283, then (sin, cos) x r x 0.0625.
pub fn shift(i: usize, n: usize, phase: i32, r: f32) -> [f32; 2] {
    let deg = (360 * i as i32) / n.max(1) as i32 + phase;
    let mut a = deg as f64 * f32::from_bits(0x3c8e_f921) as f64;
    if a > f32::from_bits(0x4049_0e56) as f64 {
        a -= f32::from_bits(0x40c9_0e56) as f64;
    }
    if a < f32::from_bits(0xc049_0e56) as f64 {
        a += f32::from_bits(0x40c9_0e56) as f64;
    }
    let k = r as f64 * 0.0625;
    [(a.sin() * k) as f32, (a.cos() * k) as f32]
}

/// The uniform record for one actor: the viewport (w, h), whether the target holds gamma values, the copy count;
/// then each copy's shift and colour / 255; then PS2 Accuracy's source rect (x, y, w, h in the offscreen target; all 0
/// without it).
///
/// `ps2` (PS2 Accuracy, ours; portfix's finding): the shifts are in the PS2's 640-wide pixels, so they grow with the
/// viewport's width / 640, and the copies read the offscreen target itself inside `rect`, not its 256 x 256 copy.
pub fn record(b: &BlurDraw, w: u32, h: u32, gamma: bool, ps2: Option<[u32; 4]>) -> Vec<f32> {
    let n = b.copies.len().min(MAX_COPIES);
    let k = if ps2.is_some() { w as f32 / 640.0 } else { 1.0 };
    let mut out = vec![w as f32, h as f32, gamma as u32 as f32, n as f32];
    let mut offs = [[0.0f32; 4]; MAX_COPIES];
    let mut cols = [[0.0f32; 4]; MAX_COPIES];
    for (i, (r, c)) in b.copies.iter().take(n).enumerate() {
        let [x, y] = shift(i, n, b.phase, *r);
        offs[i] = [x * k, y * k, 0.0, 0.0];
        cols[i] = c.map(|v| v as f32 / 255.0);
    }
    out.extend(offs.iter().flatten());
    out.extend(cols.iter().flatten());
    out.extend(ps2.unwrap_or_default().map(|v| v as f32));
    out
}

/// The texels of the 256 x 256 copy whose bilinear samples of a `w` x `h` target fall inside its rect `[x, y, rw, rh]`
/// (texel t takes the target at t x w / 256, D3D's integer pixel centres): the rest of our offscreen target is not
/// cleared for this actor, and there retail's is 0, which the alpha test leaves out (the rect's margin keeps the model
/// clear of its edges, so a sample straddling one would only mix zeros). None when there are none.
pub fn copy_rect(rect: [u32; 4], w: u32, h: u32) -> Option<[u32; 4]> {
    // At the target's own edge the clamp sampler reads the edge pixel, which is inside the rect.
    let span = |lo: u32, len: u32, full: u32| {
        let k = SIZE as f32 / full as f32;
        let a = if lo == 0 { 0 } else { ((lo as f32 + 0.5) * k).ceil().clamp(0.0, SIZE as f32) as u32 };
        let b =
            if lo + len >= full { SIZE } else { (((lo + len) as f32 - 0.5) * k).ceil().clamp(0.0, SIZE as f32) as u32 };
        (b > a).then_some((a, b - a))
    };
    let (x, rw) = span(rect[0], rect[2], w)?;
    let (y, rh) = span(rect[1], rect[3], h)?;
    Some([x, y, rw, rh])
}

const SHADER: &str = r#"
// info: viewport w, h; 1 when the target holds gamma values (else linear, as the scene's encode); copy count.
struct B { info: vec4<f32>, offs: array<vec4<f32>, 10>, cols: array<vec4<f32>, 10>, rect: vec4<f32> };
@group(0) @binding(0) var<uniform> b: B;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct V {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) i: u32,
};

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> V {
    let p = vec2<f32>(f32((v << 1u) & 2u), f32(v & 2u)) * 2.0 - 1.0;
    var o: V;
    o.clip = vec4<f32>(p, 0.0, 1.0);
    o.i = i;
    return o;
}

fn to_gamma(c: vec3<f32>) -> vec3<f32> {
    return select(pow(c, vec3<f32>(1.0 / 2.2)), c, b.info.z > 0.5);
}

fn from_gamma(c: vec3<f32>) -> vec3<f32> {
    return select(pow(c, vec3<f32>(2.2)), c, b.info.z > 0.5);
}

// PS2 Accuracy: the source is the offscreen target, valid only inside this actor's rect (the rest holds others'). A
// point `q` of it (pixel centres at + 0.5): None outside the rect, else its uv with the bilinear footprint kept inside.
fn ps2_uv(q: vec2<f32>) -> vec3<f32> {
    if (any(q < b.rect.xy) || any(q >= b.rect.xy + b.rect.zw)) {
        return vec3<f32>(0.0);
    }
    let s = clamp(q, b.rect.xy + 0.5, b.rect.xy + b.rect.zw - 0.5);
    return vec3<f32>(s / b.info.xy, 1.0);
}

// FUN_10038a80: texel (x, y) takes the offscreen target at (x, y) / 256; alpha MODULATE2X(0x80, TEX), test GREATER 0x60.
@fragment
fn fs_copy(in: V) -> @location(0) vec4<f32> {
    let t = textureSampleLevel(src, samp, floor(in.clip.xy) / 256.0, 0.0);
    return vec4<f32>(t.rgb, min(t.a * 256.0 / 255.0, 1.0));
}

// FUN_10038e10, copies 0..n - 2: the 256 x 256 texture over the viewport shifted by offs[i]; colour 2 x TEX x the
// copy's, alpha 4 x TEX x the copy's (MODULATE2X / MODULATE4X), test GREATER 0.
@fragment
fn fs_halo(in: V) -> @location(0) vec4<f32> {
    var uv = (floor(in.clip.xy) - b.offs[in.i].xy) / b.info.xy;
    if (b.rect.z > 0.0) {
        let q = ps2_uv(in.clip.xy - b.offs[in.i].xy);
        if (q.z == 0.0) {
            discard;
        }
        uv = q.xy;
    } else if (any(uv < vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0))) {
        discard;
    }
    let t = textureSampleLevel(src, samp, uv, 0.0);
    let d = b.cols[in.i];
    // Retail's offscreen alpha is 0x80 where the model is (TFACTOR, fs_actor_solid's note), ours 1: MODULATE4X on
    // half of ours.
    let a = clamp(2.0 * d.a * t.a, 0.0, 1.0);
    if (a <= 0.0) {
        discard;
    }
    return vec4<f32>(from_gamma(clamp(2.0 * d.rgb * to_gamma(t.rgb), vec3<f32>(0.0), vec3<f32>(1.0))), a);
}

// FUN_10038e10, the last copy: unshifted, SELECTARG2 (the texel), test GREATER 0x60, no blending.
@fragment
fn fs_last(in: V) -> @location(0) vec4<f32> {
    var t: vec4<f32>;
    if (b.rect.z > 0.0) {
        // PS2 Accuracy: the model's own pixel.
        if (ps2_uv(in.clip.xy).z == 0.0) {
            discard;
        }
        t = textureLoad(src, vec2<i32>(in.clip.xy), 0);
    } else {
        t = textureSampleLevel(src, samp, floor(in.clip.xy) / b.info.xy, 0.0);
    }
    if (t.a <= 96.0 / 255.0) {
        discard;
    }
    return t;
}
"#;

pub struct BlurFx {
    view: wgpu::TextureView,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    buf: wgpu::Buffer,
    copy_pipeline: wgpu::RenderPipeline,
    halo_pipeline: wgpu::RenderPipeline,
    last_pipeline: wgpu::RenderPipeline,
    /// The group sampling the 256 x 256 texture (the halo's).
    halo_group: wgpu::BindGroup,
}

impl BlurFx {
    /// `slots`: the most actors one frame draws through the offscreen target.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, slots: usize) -> Self {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("blur effect copy"),
            size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blur effect"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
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
            ],
        });
        // Stage 0 MAGFILTER / MINFILTER 2 (LINEAR) and ADDRESSU / V 3 (CLAMP), as FUN_1002b6e0 leaves them.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("blur effect"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blur effect"),
            size: slots.max(1) as u64 * STRIDE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blur effect"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blur effect"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipe = |label: &str, entry: &str, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let copy_pipeline = pipe("blur effect copy", "fs_copy", None);
        let halo_pipeline = pipe("blur effect halo", "fs_halo", Some(wgpu::BlendState::ALPHA_BLENDING));
        let last_pipeline = pipe("blur effect last copy", "fs_last", None);
        let halo_group = Self::group(device, &layout, &buf, &view, &sampler);
        Self { view, layout, sampler, buf, copy_pipeline, halo_pipeline, last_pipeline, halo_group }
    }

    fn group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        buf: &wgpu::Buffer,
        view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blur effect"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: buf,
                        offset: 0,
                        size: wgpu::BufferSize::new(STRIDE),
                    }),
                },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        })
    }

    /// FUN_10038a80 then FUN_10038e10 for one actor (`k`: its slot) whose offscreen pass is in `offscreen` (a `w` x `h`
    /// target, valid inside `rect`): the copy into the 256 x 256 texture, then its copies over `color`. `ps2` (PS2
    /// Accuracy): no copy; the copies read `offscreen` itself, shifted by the PS2's pixels (record).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        offscreen: &wgpu::TextureView,
        rect: [u32; 4],
        size: [u32; 2],
        blur: &BlurDraw,
        k: usize,
        gamma: bool,
        ps2: bool,
    ) {
        let off = k as u64 * STRIDE;
        if off + STRIDE > self.buf.size() {
            return;
        }
        let rec = record(blur, size[0], size[1], gamma, ps2.then_some(rect));
        gpu.queue.put(&self.buf, off, bytemuck::cast_slice(&rec));
        let full = ps2.then(|| Self::group(&gpu.device, &self.layout, &self.buf, offscreen, &self.sampler));
        // Cleared even with no texel to copy, so nothing of the last actor stays.
        if !ps2 {
            let rect = copy_rect(rect, size[0], size[1]);
            let group = Self::group(&gpu.device, &self.layout, &self.buf, offscreen, &self.sampler);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("blur effect copy"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some([x, y, w, h]) = rect {
                pass.set_scissor_rect(x, y, w, h);
                pass.set_pipeline(&self.copy_pipeline);
                pass.set_bind_group(0, &group, &[off as u32]);
                pass.draw(0..3, 0..1);
            }
        }
        let n = blur.copies.len().min(MAX_COPIES) as u32;
        if n == 0 {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("blur effect halo"),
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
        pass.set_bind_group(0, full.as_ref().unwrap_or(&self.halo_group), &[off as u32]);
        if n > 1 {
            pass.set_pipeline(&self.halo_pipeline);
            pass.draw(0..3, 0..n - 1);
        }
        pass.set_pipeline(&self.last_pipeline);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lion II's chunk (model 3081, file 99988): flags 0x0b, eight copies, radius 50 first.
    #[test]
    fn shifts() {
        // Copy 0 at phase 0: straight down by r / 16.
        let [x, y] = shift(0, 8, 0, 50.0);
        assert!(x.abs() < 1e-6 && (y - 3.125).abs() < 1e-6);
        // Copy 2 of 8: 90 degrees, to the right (the constant is a hair under pi / 180).
        let [x, y] = shift(2, 8, 0, 160.0);
        assert!((x - 10.0).abs() < 1e-3 && y.abs() < 1e-3);
        // 360 i / n is whole-number division: copy 1 of 7 is at 51 degrees, not 51.43.
        let [x, _] = shift(1, 7, 0, 16.0);
        assert!((x - (51.0f64 * f32::from_bits(0x3c8e_f921) as f64).sin() as f32).abs() < 1e-6);
        // The phase adds whole degrees; one wrap by 6.283 past 3.1415.
        let [x, y] = shift(0, 8, 270, 16.0);
        assert!((x + 1.0).abs() < 1e-3 && y.abs() < 1e-3);
    }

    #[test]
    fn records() {
        let b = BlurDraw { copies: vec![(50.0, [249, 236, 2, 30]), (60.0, [255, 255, 128, 30])], phase: 0 };
        let r = record(&b, 1920, 1080, true, None);
        assert_eq!(r.len(), 8 + 8 * MAX_COPIES);
        assert_eq!(&r[r.len() - 4..], &[0.0; 4]);
        assert_eq!(&r[..4], &[1920.0, 1080.0, 1.0, 2.0]);
        // Copy 1 of 2: 180 degrees, up by 60 / 16.
        assert!((r[4 + 4 + 1] + 3.75).abs() < 1e-3);
        assert_eq!(r[4 + 4 * MAX_COPIES + 3], 30.0 / 255.0);
        assert!(r.len() * 4 <= STRIDE as usize);
    }

    /// PS2 Accuracy: the shifts in 640-wide pixels (x 3 at 1920 across), the source rect last.
    #[test]
    fn ps2_records() {
        let b = BlurDraw { copies: vec![(50.0, [249, 236, 2, 30]), (60.0, [255, 255, 128, 30])], phase: 0 };
        let plain = record(&b, 1920, 1080, true, None);
        let ps2 = record(&b, 1920, 1080, true, Some([100, 50, 300, 400]));
        assert!((ps2[4 + 4 + 1] - 3.0 * plain[4 + 4 + 1]).abs() < 1e-4);
        assert_eq!(&ps2[ps2.len() - 4..], &[100.0, 50.0, 300.0, 400.0]);
        assert_eq!(ps2[4 + 4 * MAX_COPIES..ps2.len() - 4], plain[4 + 4 * MAX_COPIES..plain.len() - 4]);
    }

    #[test]
    fn copy_rects() {
        // The whole target maps to the whole texture (the clamp sampler keeps edge samples on it).
        assert_eq!(copy_rect([0, 0, 1024, 1024], 1024, 1024), Some([0, 0, 256, 256]));
        // A 200 x 100 rect at (512, 256) of 1024 x 512: texels 129..177 across and down.
        assert_eq!(copy_rect([512, 256, 200, 100], 1024, 512), Some([129, 129, 49, 49]));
        assert_eq!(copy_rect([10, 10, 2, 2], 1024, 1024), None);
    }
}
