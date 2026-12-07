//! Background resolution: the 3D scene drawn offscreen at its size, then scaled to the window in one pass
//! (Config-tool values 0003 / 0004; the UI and text stay at window size). Downscaling averages the destination
//! pixel's footprint, upscaling is Catmull-Rom. With anti-aliasing on (config `antialias`, not retail) SMAA
//! (render/smaa.rs) runs on the scene first whenever it is not being downscaled (downscaling is already
//! supersampling), and this pass reads its output. With FSR 1 on (config `upscaler`, render/fsr1.rs) the scene is
//! taken to the window's size by EASU first and this pass sharpens it (RCAS) in place of the Catmull-Rom. With Tone
//! Mapping on (config `tone_mapping`, render/tonemap.rs; not retail) the world's target is float and this pass maps
//! its range to the screen's before the grading.

use super::Gpu;
use super::Put;

const SHADER: &str = r#"
struct U { src: vec2<f32>, dst: vec2<f32>, gamma: vec4<f32>, lcd: vec4<f32>, grade: vec4<f32>, fsr: vec4<f32>, tm: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
struct VOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> VOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.clip = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
// Clamped finite (Tone Mapping's float scene: a half that overflowed would make NaN of the filters; the 8-bit scene
// is always inside).
fn tap(uv: vec2<f32>) -> vec3<f32> { return clamp(textureSampleLevel(tex, samp, uv, 0.0).rgb, vec3<f32>(0.0), vec3<f32>(64.0)); }
// Box over the footprint: n x n bilinear taps per axis, n = ceil(src / dst).
fn down(uv: vec2<f32>) -> vec3<f32> {
    let n = clamp(ceil(u.src / u.dst), vec2<f32>(1.0), vec2<f32>(8.0));
    var sum = vec3<f32>(0.0);
    for (var j = 0.0; j < n.y; j += 1.0) {
        for (var i = 0.0; i < n.x; i += 1.0) {
            sum += tap(uv + ((vec2<f32>(i, j) + 0.5) / n - 0.5) / u.dst);
        }
    }
    return sum / (n.x * n.y);
}
// Catmull-Rom in 9 bilinear taps.
fn up(uv: vec2<f32>) -> vec3<f32> {
    let p = uv * u.src;
    let t1 = floor(p - 0.5) + 0.5;
    let f = p - t1;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let t0 = (t1 - 1.0) / u.src;
    let t3 = (t1 + 2.0) / u.src;
    let t12 = (t1 + w2 / w12) / u.src;
    var c = tap(vec2<f32>(t0.x, t0.y)) * w0.x * w0.y + tap(vec2<f32>(t12.x, t0.y)) * w12.x * w0.y + tap(vec2<f32>(t3.x, t0.y)) * w3.x * w0.y;
    c += tap(vec2<f32>(t0.x, t12.y)) * w0.x * w12.y + tap(vec2<f32>(t12.x, t12.y)) * w12.x * w12.y + tap(vec2<f32>(t3.x, t12.y)) * w3.x * w12.y;
    c += tap(vec2<f32>(t0.x, t3.y)) * w0.x * w3.y + tap(vec2<f32>(t12.x, t3.y)) * w12.x * w3.y + tap(vec2<f32>(t3.x, t3.y)) * w3.x * w3.y;
    return max(c, vec3<f32>(0.0));
}
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
// Colour grading (config `grading`, not retail): saturation x, contrast y about mid grey, warmth z (red up, blue
// down, none on black), on the gamma-space scene before the gamma ramp; grade.w = 1 when on.
fn grade(c: vec3<f32>) -> vec3<f32> {
    if (u.grade.w < 0.5) { return c; }
    let l = luma(c);
    var g = mix(vec3<f32>(l), c, u.grade.x);
    g = (g - 0.5) * u.grade.y + 0.5;
    // The warmth fades in over the darkest quarter, so black (a faded frame) stays black.
    g = g + vec3<f32>(u.grade.z, 0.0, -u.grade.z) * min(l * 4.0, 1.0);
    return clamp(g, vec3<f32>(0.0), vec3<f32>(1.0));
}
// fsr.y: an sRGB surface, which encodes what is written; fsr.z: the scene's view decodes what it reads (an sRGB
// scene target; never the float one of Tone Mapping). The grading and the gamma (made for gamma-space values) work on
// re-encoded values and the result is decoded last; the picture then matches a plain surface's. fsr.w: the tone
// mapping curve (render/tonemap.rs; 0 off), on the gamma-space scene before the grading.
fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308));
}
fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}
fn finish(c: vec3<f32>) -> vec4<f32> {
    let o = pow(clamp(grade(tonemap(c, u.fsr.w, u.tm)), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0 / u.gamma.rgb);
    return vec4<f32>(select(o, srgb_decode(o), u.fsr.y > 0.5), 1.0);
}
// Gamma: c^(1 / g) per channel (FUN_10016400's ramp exponent).
// 3D LCD Mode (lcd.x = 1, config 0030): the scene was drawn 0.6 % wider (lcd.z = its extra share, 0.006); eye 0
// (projection shifted -0.006 in NDC x) squeezed into the left half, eye 1 (+0.006) into the right, bilinear
// (FUN_1000b4f0). On the frames lcd.y marks, the bottom 10 rows carry FUN_1000afd0's strip: the 1 x 16 texture's
// black row 0, then (0x48, 0, 0).
@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
    if (u.lcd.x > 0.5) {
        let row = i.clip.y - (u.dst.y - 10.0);
        if (u.lcd.y > 0.5 && row >= 0.0) {
            if (floor(row / 10.0 * 16.0) < 1.0) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
            return vec4<f32>(72.0 / 255.0, 0.0, 0.0, 1.0);
        }
        let left = i.uv.x < 0.5;
        let x = select(i.uv.x - 0.5, i.uv.x, left) * 2.0;
        let ux = select(x, x + u.lcd.z, left) / (1.0 + u.lcd.z);
        let e = tap(vec2<f32>(ux, i.uv.y));
        return finish(select(e, srgb_encode(e), u.fsr.z > 0.5));
    }
    var c: vec3<f32>;
    if (u.src.x > u.dst.x || u.src.y > u.dst.y) {
        c = down(i.uv);
    } else {
        c = up(i.uv);
    }
    // lcd.w: the source is the upscaler's linear output (render/upscale), filtered linear and encoded here.
    // lcd.w 2: Tone Mapping's float scene, which the upscaler's input held as c / (1 + max(c)) (render/upscale
    // prep.wgsl, FSR 3.1 taking values up to 1); undone first.
    if (u.lcd.w > 0.5) {
        if (u.lcd.w > 1.5) {
            c = c / max(1.0 - max(c.r, max(c.g, c.b)), 1.0 / 64.0);
        }
        c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    } else if (u.fsr.z > 0.5) {
        c = srgb_encode(c);
    }
    return finish(c);
}
// FSR 1's second half: `tex` is EASU's output at the window's size, sharpened by RCAS (u.fsr.x, 0 = off), then the
// grading and gamma as above.
@fragment fn fs_rcas(i: VOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.clip.xy);
    var c = textureLoad(tex, p, 0).rgb;
    if (u.fsr.x > 0.0) {
        c = rcas(p, u.fsr.x);
    }
    // EASU's output is gamma space on either surface (it encodes as it loads on an sRGB one).
    return finish(c);
}
"#;

/// A colour grading preset's (saturation, contrast, warmth, on): 0 off, 1 Vivid, 2 Warm, 3 Cool, 4 Film.
pub fn grade(preset: u32) -> [f32; 4] {
    match preset {
        1 => [1.2, 1.08, 0.0, 1.0],
        2 => [1.05, 1.04, 0.035, 1.0],
        3 => [1.0, 1.04, -0.035, 1.0],
        4 => [0.85, 1.12, 0.015, 1.0],
        _ => [1.0, 1.0, 0.0, 0.0],
    }
}

struct Target {
    size: [u32; 2],
    tex: wgpu::Texture,
    view: wgpu::TextureView,
    /// The plain (not sRGB) view of `tex` (`raw_view`).
    raw: wgpu::TextureView,
    depth: wgpu::TextureView,
    group: wgpu::BindGroup,
}

/// `size` scaled down (aspect kept) until neither side is over `max`.
pub fn fit(size: [u32; 2], max: u32) -> [u32; 2] {
    let over = size[0].max(size[1]);
    if over <= max {
        return size;
    }
    let k = max as f64 / over as f64;
    [((size[0] as f64 * k) as u32).clamp(1, max), ((size[1] as f64 * k) as u32).clamp(1, max)]
}

pub struct SceneScale {
    pipeline: wgpu::RenderPipeline,
    /// FSR 1's RCAS and final pass (`fs_rcas`), over EASU's output.
    rcas: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    format: wgpu::TextureFormat,
    target: Option<Target>,
    /// The scene target is Tone Mapping's float one (render/tonemap.rs HDR_FORMAT), as `target` last made it.
    hdr: bool,
    smaa: Option<super::smaa::Smaa>,
    /// The scale pass's group over the SMAA output, by that view.
    smaa_group: super::BindCache<wgpu::TextureView>,
    /// FSR 1's EASU pass, made on first use and dropped when it is off, and this pass's group over its output.
    easu: Option<super::fsr1::Easu>,
    easu_group: super::BindCache<wgpu::TextureView>,
    /// Its group over the upscaler's output, by that view.
    upscaled_group: super::BindCache<wgpu::TextureView>,
}

impl SceneScale {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene scale"),
            source: wgpu::ShaderSource::Wgsl([SHADER, &super::tonemap::wgsl(), super::fsr1::RCAS].concat().into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene scale"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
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
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene scale"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |fs: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("scene scale"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (pipeline, rcas) = (make("fs"), make("fs_rcas"));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene scale"),
            size: 96,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            rcas,
            layout,
            sampler,
            uniform,
            format,
            target: None,
            hdr: false,
            smaa: None,
            smaa_group: Default::default(),
            easu: None,
            easu_group: Default::default(),
            upscaled_group: Default::default(),
        }
    }

    /// The offscreen colour and depth views at `size`, made on first use or a size change, and the colour texture.
    /// `hdr`: Tone Mapping's float target (render/tonemap.rs HDR_FORMAT; the world while the row is on), else the
    /// window's format; a change remakes it and the SMAA and FSR 1 passes made for the old one.
    pub fn target(
        &mut self,
        gpu: &Gpu,
        size: [u32; 2],
        hdr: bool,
    ) -> (wgpu::TextureView, wgpu::TextureView, wgpu::Texture) {
        let size = [size[0].max(1), size[1].max(1)];
        if hdr != self.hdr {
            self.target = None;
            self.smaa = None;
            self.smaa_group.clear();
            self.easu = None;
            self.easu_group.clear();
            self.hdr = hdr;
        }
        let format = self.scene_format();
        if self.target.as_ref().is_none_or(|t| t.size != size) {
            let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("background"),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                // The world draws through a plain view (gamma space, blended as D3D8); the blit reads the sRGB one.
                view_formats: &[format.remove_srgb_suffix()],
            });
            let view = tex.create_view(&Default::default());
            let depth = super::depth_view(&gpu.device, size[0], size[1]);
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("scene scale"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            let raw = tex.create_view(&wgpu::TextureViewDescriptor {
                format: Some(format.remove_srgb_suffix()),
                ..Default::default()
            });
            self.target = Some(Target { size, tex, view, raw, depth, group });
        }
        let t = self.target.as_ref().unwrap();
        (t.view.clone(), t.depth.clone(), t.tex.clone())
    }

    /// The scene target's format: Tone Mapping's float one, else the window's.
    pub fn scene_format(&self) -> wgpu::TextureFormat {
        if self.hdr { super::tonemap::HDR_FORMAT } else { self.format }
    }

    /// Drops FSR 1's window-size target (FSR 1 off, or a frame that skips the scaling pass, as an unscaled lobby).
    pub fn drop_fsr1(&mut self) {
        self.easu = None;
        self.easu_group.clear();
    }

    /// The scene texture through a plain (not sRGB) view: written and blended in gamma space.
    pub fn raw_view(&self) -> Option<wgpu::TextureView> {
        Some(self.target.as_ref()?.raw.clone())
    }

    /// Scales the offscreen scene onto `dst` (window size) with a gamma per channel, replacing what is there. `lcd`:
    /// 3D LCD Mode's side-by-side eyes (the scene `extra` wider) and whether this frame carries the strip. `smaa`: the
    /// anti-aliasing filter (not retail; skipped in 3D LCD Mode and when downscaling). The SMAA passes are made on
    /// first use; turning it off leaves them idle. `grading`: the colour grading preset (`grading`, 0 off).
    /// `fsr1`: FSR 1's RCAS sharpness in percent (`upscale_sharpness`) when it upscales this frame (render/fsr1.rs);
    /// it takes over from the Catmull-Rom only when the scene is smaller than `dst` and not in 3D LCD Mode.
    /// `upscaled`: the temporal upscaler's linear output and its size, read in place of the scene (no SMAA or FSR 1).
    /// `tone`: the tone mapping curve, exposure and white point (config `tone_mapping`, render/tonemap.rs; a bare curve
    /// number takes the defaults, 0 off).
    #[allow(clippy::too_many_arguments)]
    pub fn blit(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        dst: &wgpu::TextureView,
        dst_size: [u32; 2],
        gamma: [f32; 3],
        lcd: Option<(f32, bool)>,
        smaa: bool,
        grading: u32,
        fsr1: Option<u32>,
        upscaled: Option<(&wgpu::TextureView, [u32; 2])>,
        tone: impl Into<super::tonemap::Tone>,
    ) {
        let tone = tone.into();
        let Some(t) = &self.target else { return };
        let dst_size = [dst_size[0].max(1), dst_size[1].max(1)];
        let smaa = smaa && upscaled.is_none() && lcd.is_none() && t.size[0] <= dst_size[0] && t.size[1] <= dst_size[1];
        let fsr1 = fsr1.filter(|_| {
            upscaled.is_none()
                && lcd.is_none()
                && t.size[0] <= dst_size[0]
                && t.size[1] <= dst_size[1]
                && t.size != dst_size
        });
        if upscaled.is_none() {
            self.upscaled_group.clear();
        }
        let src_size = upscaled.map_or(t.size, |u| u.1);
        if fsr1.is_none() {
            self.easu = None;
            self.easu_group.clear();
        }
        if !smaa {
            // Off: its targets and the scene texture it holds go (the kept group binds its output too).
            self.smaa = None;
            self.smaa_group.clear();
        }
        let (on, strip, extra) = lcd.map_or((0.0, 0.0, 0.0), |(e, s)| (1.0, s as u32 as f32, e));
        let mut u = [
            src_size[0] as f32,
            src_size[1] as f32,
            dst_size[0] as f32,
            dst_size[1] as f32,
            gamma[0],
            gamma[1],
            gamma[2],
            1.0,
            on,
            strip,
            extra,
            // 2: the upscaler's input was compressed (Tone Mapping's float scene, upscale prep.wgsl).
            if upscaled.is_none() {
                0.0
            } else if self.hdr {
                2.0
            } else {
                1.0
            },
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        u[12..16].copy_from_slice(&grade(grading));
        let srgb = if self.format.is_srgb() { 1.0 } else { 0.0 };
        let srgb_in = if self.scene_format().is_srgb() { 1.0 } else { 0.0 };
        let fsr = [fsr1.map_or(0.0, super::fsr1::rcas_sharpness), srgb, srgb_in, super::tonemap::op(tone.curve)];
        gpu.queue.put(&self.uniform, 0, bytemuck::cast_slice(&u));
        gpu.queue.put(&self.uniform, 64, bytemuck::cast_slice(&fsr));
        gpu.queue.put(&self.uniform, 80, bytemuck::cast_slice(&tone.params()));
        let scene_format = self.scene_format();
        let smaa_out = smaa.then(|| {
            let (tex, size) = (t.tex.clone(), t.size);
            let s = self.smaa.get_or_insert_with(|| super::smaa::Smaa::new(gpu, scene_format));
            s.run(gpu, encoder, &tex, size).clone()
        });
        let smaa_group = smaa_out.as_ref().filter(|_| fsr1.is_none()).map(|out| {
            self.smaa_group.get(out.clone(), || {
                gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("scene scale smaa"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(out) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    ],
                })
            })
        });
        // FSR 1: EASU from the scene (or SMAA's output) to the window's size; this pass then reads that.
        let easu_group = fsr1.map(|_| {
            let t = self.target.as_ref().unwrap();
            let (scene, size) = (t.view.clone(), t.size);
            let src = smaa_out.unwrap_or(scene);
            let e = self.easu.get_or_insert_with(|| super::fsr1::Easu::new(gpu, scene_format));
            let out = e.run(gpu, encoder, &src, size, dst_size);
            self.easu_group.get(out.clone(), || {
                gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("scene scale easu"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&out) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    ],
                })
            })
        });
        let up_group = upscaled.map(|(view, _)| {
            self.upscaled_group.get(view.clone(), || {
                gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("scene scale upscaled"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    ],
                })
            })
        });
        let Some(t) = &self.target else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene scale"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(g) = &easu_group {
            pass.set_pipeline(&self.rcas);
            pass.set_bind_group(0, g, &[]);
        } else {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, up_group.as_ref().or(smaa_group.as_ref()).unwrap_or(&t.group), &[]);
        }
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    /// A 2x background in a 2560x1440 window on a 4096 device: 4096x2304; sizes within the limit are untouched.
    #[test]
    fn fit_keeps_aspect_under_the_limit() {
        assert_eq!(super::fit([5120, 2880], 4096), [4096, 2304]);
        assert_eq!(super::fit([1280, 720], 4096), [1280, 720]);
        assert_eq!(super::fit([300, 9000], 4096), [136, 4096]);
    }
    use super::*;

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

    /// Scales a `src`-size picture (RGBA rows) to `dst` with FSR 1 at `sharp` percent, or the Catmull-Rom (None).
    fn upscale(gpu: &Gpu, s: &mut SceneScale, pic: &[u8], src: [u32; 2], dst: [u32; 2], fsr: Option<u32>) -> Vec<u8> {
        s.target(gpu, src, false);
        let tex = &s.target.as_ref().unwrap().tex;
        gpu.queue.write_texture(
            tex.as_image_copy(),
            pic,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(src[0] * 4), rows_per_image: Some(src[1]) },
            wgpu::Extent3d { width: src[0], height: src[1], depth_or_array_layers: 1 },
        );
        let out = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: dst[0], height: dst[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        s.blit(gpu, &mut enc, &out.create_view(&Default::default()), dst, [1.0; 3], None, false, 0, fsr, None, 0);
        gpu.queue.submit([enc.finish()]);
        read(gpu, &out, dst[0], dst[1])
    }

    /// On an sRGB surface FSR 1 filters the same gamma-space values as on a plain one: a midtone gradient with an edge
    /// through it comes out within rounding of the plain surface's picture.
    #[test]
    fn fsr1_same_on_srgb_surfaces() {
        let Ok(gpu) = Gpu::headless() else { return };
        // The scene target's plain view needs view formats (not on GL, where the surface is plain anyway).
        if !gpu.adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::VIEW_FORMATS) {
            return;
        }
        let (src, dst) = ([16u32, 16], [32u32, 32]);
        let pic: Vec<u8> = (0..src[1])
            .flat_map(|y| {
                (0..src[0]).flat_map(move |x| {
                    let v = (60 + x * 6 + y * 2) as u8;
                    if x * 2 + y / 4 >= 16 { [v, v / 2, 200, 255] } else { [v / 3, v, 40, 255] }
                })
            })
            .collect();
        let run = |format: wgpu::TextureFormat, fsr1: Option<u32>, grading: u32, dst: [u32; 2]| {
            let mut s = SceneScale::new(&gpu, format);
            s.target(&gpu, src, false);
            let tex = &s.target.as_ref().unwrap().tex;
            // The world writes gamma-space bytes through the plain view; the bytes are the same either way.
            gpu.queue.write_texture(
                tex.as_image_copy(),
                &pic,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(src[0] * 4),
                    rows_per_image: Some(src[1]),
                },
                wgpu::Extent3d { width: src[0], height: src[1], depth_or_array_layers: 1 },
            );
            let out = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: dst[0], height: dst[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            let dst_view = out.create_view(&Default::default());
            s.blit(&gpu, &mut enc, &dst_view, dst, [1.1, 1.0, 0.9], None, false, grading, fsr1, None, 0);
            gpu.queue.submit([enc.finish()]);
            read(&gpu, &out, dst[0], dst[1])
        };
        // FSR 1 with grading and a gamma; the plain pass at the scene's size too (scaled, it filters decoded values
        // on an sRGB surface, as it always has).
        for (fsr1, grading, dst) in [(Some(75), 0, dst), (Some(75), 1, dst), (None, 4, src)] {
            let plain = run(wgpu::TextureFormat::Rgba8Unorm, fsr1, grading, dst);
            let srgb = run(wgpu::TextureFormat::Rgba8UnormSrgb, fsr1, grading, dst);
            let worst = plain.iter().zip(&srgb).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
            // 8-bit sRGB round trips in the darks cost up to 3; filtering decoded values instead differs by over 30.
            assert!(worst <= 3, "{fsr1:?} grading {grading}: sRGB differs from plain by up to {worst}");
        }
    }

    /// The temporal upscaler's linear output comes out as the same bytes on an sRGB surface as on a plain one (not
    /// encoded twice).
    #[test]
    fn upscaled_same_on_srgb_surfaces() {
        let Ok(gpu) = Gpu::headless() else { return };
        // The sRGB scene target needs view formats (not on GL, where the surface is plain anyway).
        if !gpu.adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::VIEW_FORMATS) {
            return;
        }
        let size = [8u32, 8];
        let up = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let texel: Vec<u8> = [0.05f32, 0.2, 0.6, 1.0].iter().flat_map(|v| half_bits(*v).to_le_bytes()).collect();
        let pic: Vec<u8> = (0..size[0] * size[1]).flat_map(|_| texel.clone()).collect();
        gpu.queue.write_texture(
            up.as_image_copy(),
            &pic,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * 8), rows_per_image: Some(size[1]) },
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
        let view = up.create_view(&Default::default());
        let run = |format: wgpu::TextureFormat, grading: u32, gamma: [f32; 3]| {
            let mut s = SceneScale::new(&gpu, format);
            s.target(&gpu, size, false);
            let out = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            let dst = out.create_view(&Default::default());
            s.blit(&gpu, &mut enc, &dst, size, gamma, None, false, grading, None, Some((&view, size)), 0);
            gpu.queue.submit([enc.finish()]);
            read(&gpu, &out, size[0], size[1])
        };
        // Grading and gamma (made for gamma-space values) too.
        for (grading, gamma) in [(0, [1.0; 3]), (1, [1.0; 3]), (4, [1.25, 1.0, 0.85])] {
            let plain = run(wgpu::TextureFormat::Rgba8Unorm, grading, gamma);
            let srgb = run(wgpu::TextureFormat::Rgba8UnormSrgb, grading, gamma);
            if grading == 0 {
                // pow(x, 1 / 2.2) as bytes: 65, 124, 202.
                assert!((plain[0] as i32 - 65).abs() <= 1 && (plain[2] as i32 - 202).abs() <= 1, "{:?}", &plain[..4]);
            }
            let worst = plain.iter().zip(&srgb).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
            assert!(worst <= 1, "grading {grading}: sRGB differs from plain by up to {worst}");
        }
    }

    fn half_bits(v: f32) -> u16 {
        let b = v.to_bits();
        let (s, e, m) = ((b >> 16) & 0x8000, ((b >> 23) & 0xff) as i32 - 127 + 15, (b >> 13) & 0x3ff);
        (s | ((e.max(0) as u32) << 10) | m) as u16
    }

    /// FSR 1 keeps a flat colour flat, sharpened or not, at 1.5x and 2x.
    #[test]
    fn fsr1_keeps_flat_colour() {
        let Ok(gpu) = Gpu::headless() else { return };
        let mut s = SceneScale::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        for (src, dst) in [([16, 16], [24, 24]), ([16, 12], [32, 24])] {
            let pic: Vec<u8> = (0..src[0] * src[1]).flat_map(|_| [153u8, 102, 51, 255]).collect();
            for sharp in [0, 50, 100] {
                for p in upscale(&gpu, &mut s, &pic, src, dst, Some(sharp)).as_chunks::<4>().0 {
                    assert!(
                        (p[0] as i32 - 153).abs() <= 1
                            && (p[1] as i32 - 102).abs() <= 1
                            && (p[2] as i32 - 51).abs() <= 1,
                        "{src:?} -> {dst:?} at {sharp}: {p:?}"
                    );
                }
            }
        }
    }

    /// A black-to-white step at 2x: FSR 1 rings nowhere (each row only rises, within black and white, as EASU's
    /// dering and RCAS's limiter promise) and its edge is no wider than the Catmull-Rom's; RCAS narrows it further.
    #[test]
    fn fsr1_edges_sharper_without_ringing() {
        let Ok(gpu) = Gpu::headless() else { return };
        let mut s = SceneScale::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        let (src, dst) = ([16u32, 16], [32u32, 32]);
        // A slanted edge, so EASU's direction is not just the axis.
        let pic: Vec<u8> = (0..src[1])
            .flat_map(|y| (0..src[0]).flat_map(move |x| if x * 2 + y / 4 >= 16 { [255u8; 4] } else { [0, 0, 0, 255] }))
            .collect();
        let soft = |px: &[u8]| px.as_chunks::<4>().0.iter().filter(|p| p[0] > 20 && p[0] < 235).count();
        let cr = upscale(&gpu, &mut s, &pic, src, dst, None);
        let easu = upscale(&gpu, &mut s, &pic, src, dst, Some(0));
        let sharp = upscale(&gpu, &mut s, &pic, src, dst, Some(100));
        for px in [&easu, &sharp] {
            for row in px.chunks(dst[0] as usize * 4) {
                let r: Vec<u8> = row.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
                assert!(r.windows(2).all(|w| w[1] as i32 + 1 >= w[0] as i32), "rings: {r:?}");
            }
        }
        assert!(soft(&easu) <= soft(&cr), "EASU {} vs Catmull-Rom {}", soft(&easu), soft(&cr));
        assert!(soft(&sharp) <= soft(&easu), "RCAS {} vs EASU {}", soft(&sharp), soft(&easu));
        // Off (None) drops the EASU target.
        assert!(s.easu.is_some());
        upscale(&gpu, &mut s, &pic, src, dst, None);
        assert!(s.easu.is_none());
    }

    /// A flat colour survives both directions; a 2x downscale of a checker averages to grey.
    #[test]
    fn scales_both_ways() {
        let Ok(gpu) = Gpu::headless() else { return };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut s = SceneScale::new(&gpu, format);
        for (src, dst) in [([8, 8], [4, 4]), ([4, 4], [8, 8])] {
            let (view, _, _) = s.target(&gpu, src, false);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            {
                let _clear = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.6, g: 0.4, b: 0.2, a: 1.0 }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            }
            let out = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: dst[0], height: dst[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            s.blit(&gpu, &mut enc, &out.create_view(&Default::default()), dst, [1.0; 3], None, false, 0, None, None, 0);
            gpu.queue.submit([enc.finish()]);
            let px = read(&gpu, &out, dst[0], dst[1]);
            for p in px.as_chunks::<4>().0 {
                assert!(
                    (p[0] as i32 - 153).abs() <= 2 && (p[1] as i32 - 102).abs() <= 2 && (p[2] as i32 - 51).abs() <= 2,
                    "{p:?}"
                );
            }
        }
        // Checker 8x8 -> 4x4: each output pixel covers two of each.
        let (view, _, _) = s.target(&gpu, [8, 8], false);
        let tex_rgba: Vec<u8> = (0..64)
            .flat_map(|i| if (i % 8 + i / 8) % 2 == 0 { [255u8, 255, 255, 255] } else { [0, 0, 0, 255] })
            .collect();
        let _ = view;
        let tex = &s.target.as_ref().unwrap().tex;
        gpu.queue.write_texture(
            tex.as_image_copy(),
            &tex_rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(32), rows_per_image: Some(8) },
            wgpu::Extent3d { width: 8, height: 8, depth_or_array_layers: 1 },
        );
        let out = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        s.blit(&gpu, &mut enc, &out.create_view(&Default::default()), [4, 4], [1.0; 3], None, false, 0, None, None, 0);
        gpu.queue.submit([enc.finish()]);
        for p in read(&gpu, &out, 4, 4).as_chunks::<4>().0 {
            assert!((p[0] as i32 - 128).abs() <= 3, "{p:?}");
        }
    }

    /// SMAA leaves a flat colour alone and smooths a hard staircase edge (pixels on it end up between the two sides),
    /// while leaving pixels away from the edge as they were.
    #[test]
    fn smaa_smooths_edges() {
        let Ok(gpu) = Gpu::headless() else { return };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut s = SceneScale::new(&gpu, format);
        let n = 32u32;
        let _ = s.target(&gpu, [n, n], false);
        let out = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let run = |s: &mut SceneScale, px: &[u8], smaa: bool| {
            let tex = s.target.as_ref().unwrap().tex.clone();
            gpu.queue.write_texture(
                tex.as_image_copy(),
                px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n * 4), rows_per_image: Some(n) },
                wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
            );
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            s.blit(
                &gpu,
                &mut enc,
                &out.create_view(&Default::default()),
                [n, n],
                [1.0; 3],
                None,
                smaa,
                0,
                None,
                None,
                0,
            );
            gpu.queue.submit([enc.finish()]);
            read(&gpu, &out, n, n)
        };
        let flat: Vec<u8> = (0..n * n).flat_map(|_| [153u8, 102, 51, 255]).collect();
        for p in run(&mut s, &flat, true).as_chunks::<4>().0 {
            assert!(
                (p[0] as i32 - 153).abs() <= 2 && (p[1] as i32 - 102).abs() <= 2 && (p[2] as i32 - 51).abs() <= 2,
                "{p:?}"
            );
        }
        // A staircase: white below the line y = x / 4, black above.
        let edge: Vec<u8> = (0..n * n)
            .flat_map(|i| if i / n > (i % n) / 4 { [255u8, 255, 255, 255] } else { [0, 0, 0, 255] })
            .collect();
        let grey = |px: &[u8]| px.as_chunks::<4>().0.iter().filter(|p| p[0] > 20 && p[0] < 235).count();
        let off = run(&mut s, &edge, false);
        let on = run(&mut s, &edge, true);
        assert!(grey(&off) == 0, "no filter: {} in-between pixels", grey(&off));
        assert!(grey(&on) >= 12, "SMAA: {} in-between pixels", grey(&on));
        // Far from the edge nothing changes.
        for (i, (a, b)) in off.as_chunks::<4>().0.iter().zip(on.as_chunks::<4>().0).enumerate() {
            let (x, y) = (i as u32 % n, i as u32 / n);
            if (y as i32 - (x / 4) as i32).abs() > 2 {
                assert_eq!(a, b, "pixel {x},{y} changed");
            }
        }
    }

    /// Off leaves the scene alone; Vivid pushes a colour away from grey; Warm adds red and takes blue.
    #[test]
    fn grading_presets() {
        let Ok(gpu) = Gpu::headless() else { return };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut s = SceneScale::new(&gpu, format);
        let (view, _, _) = s.target(&gpu, [4, 4], false);
        let out = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let run = |s: &mut SceneScale, preset: u32| {
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            {
                let _clear = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.6, g: 0.4, b: 0.2, a: 1.0 }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            }
            s.blit(
                &gpu,
                &mut enc,
                &out.create_view(&Default::default()),
                [4, 4],
                [1.0; 3],
                None,
                false,
                preset,
                None,
                None,
                0,
            );
            gpu.queue.submit([enc.finish()]);
            let px = read(&gpu, &out, 4, 4);
            [px[0] as i32, px[1] as i32, px[2] as i32]
        };
        let off = run(&mut s, 0);
        assert!((off[0] - 153).abs() <= 2 && (off[1] - 102).abs() <= 2 && (off[2] - 51).abs() <= 2, "{off:?}");
        let vivid = run(&mut s, 1);
        assert!(vivid[0] > off[0] && vivid[2] < off[2], "{vivid:?}");
        let warm = run(&mut s, 2);
        // Black (a faded frame) stays black under every preset.
        for preset in 1..=4 {
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            {
                let _clear = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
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
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            }
            s.blit(
                &gpu,
                &mut enc,
                &out.create_view(&Default::default()),
                [4, 4],
                [1.0; 3],
                None,
                false,
                preset,
                None,
                None,
                0,
            );
            gpu.queue.submit([enc.finish()]);
            let px = read(&gpu, &out, 4, 4);
            assert_eq!(&px[..3], &[0, 0, 0], "preset {preset}");
        }
        assert!(warm[0] - off[0] > warm[2] - off[2], "{warm:?}");
    }

    /// An f32 as an IEEE half (normal values and zero; the test's colours).
    fn half(x: f32) -> u16 {
        if x == 0.0 {
            return 0;
        }
        let b = x.to_bits();
        let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
        let man = (b >> 13) & 0x3ff;
        let round = (b >> 12) & 1;
        ((((b >> 31) as u16) << 15) | ((exp as u16) << 10) | man as u16) + round as u16
    }

    /// Tone Mapping's float target (render/tonemap.rs): above white survives to the curve. Neutral keeps a colour
    /// under the knee as it is and fits twice-over orange under white with its hue; off, the float scene is clipped as
    /// the 8-bit one would be. The same through SMAA's passes made for the float target, and on an sRGB surface.
    #[test]
    fn tone_mapping_on_the_float_target() {
        let Ok(gpu) = Gpu::headless() else { return };
        let (bright, dim) = ([2.0f32, 1.2, 0.4], [0.5f32, 0.25, 0.1]);
        for format in [wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureFormat::Rgba8UnormSrgb] {
            let mut s = SceneScale::new(&gpu, format);
            let n = 16u32;
            let (_, _, tex) = s.target(&gpu, [n, n], true);
            assert_eq!(tex.format(), super::super::tonemap::HDR_FORMAT);
            // Left half bright, right half dim (flat areas: SMAA leaves them).
            let texels: Vec<u16> = (0..n * n)
                .flat_map(|i| {
                    let c = if i % n < n / 2 { bright } else { dim };
                    [half(c[0]), half(c[1]), half(c[2]), half(1.0)]
                })
                .collect();
            gpu.queue.write_texture(
                tex.as_image_copy(),
                bytemuck::cast_slice(&texels),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n * 8), rows_per_image: Some(n) },
                wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
            );
            let out = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            // An sRGB surface stores the encoded value: the bytes are gamma space on either.
            use super::super::tonemap::Tone;
            let odd = Tone { curve: 1, exposure: 150, white: 300 };
            for (smaa, tone) in [(false, Tone::from(0)), (false, Tone::from(1)), (true, Tone::from(1)), (false, odd)] {
                let mut enc = gpu.device.create_command_encoder(&Default::default());
                s.blit(
                    &gpu,
                    &mut enc,
                    &out.create_view(&Default::default()),
                    [n, n],
                    [1.0; 3],
                    None,
                    smaa,
                    0,
                    None,
                    None,
                    tone,
                );
                gpu.queue.submit([enc.finish()]);
                let px = read(&gpu, &out, n, n);
                let at = |x: u32| {
                    let i = ((n / 2 * n + x) * 4) as usize;
                    [px[i] as f32, px[i + 1] as f32, px[i + 2] as f32]
                };
                let want = |c: [f32; 3]| {
                    let c = if tone.curve == 1 {
                        super::super::tonemap::neutral_at(c, tone)
                    } else {
                        c.map(|v| v.min(1.0))
                    };
                    c.map(|v| (v * 255.0).round())
                };
                for (x, c) in [(1, bright), (n - 2, dim)] {
                    let (got, w) = (at(x), want(c));
                    assert!(
                        got.iter().zip(w).all(|(g, w)| (g - w).abs() <= 2.0),
                        "{format:?} smaa {smaa} tone {tone:?} x {x}: {got:?}, want {w:?}"
                    );
                }
            }
        }
    }
}
