//! God rays (ours, not retail; Settings > Scene > Light Shafts, config `god_rays`): shafts of light from the sun
//! through gaps in the scenery. Screen-space: at half size, the open sky (depth at the clear value) near the sun's
//! place on screen is cut out by its brightness, blurred radially toward that place (light scattering along the eye
//! ray, decaying with each step), and the result, tinted with the zone's sun colour this frame, added to the scene.
//! The sun is the zone's own light (the environment's sun direction and colour); at night the moon gives faint shafts
//! on Strong only. Nothing is drawn indoors (an environment without a sky dome or with a fixed light), with the sun
//! behind the camera, or with no sky on screen near it. Retail's lens flare is left as it is.

use super::Gpu;
use super::scenefx::{ADD, Frame, pass, pipeline, soft_format, target};
use glam::{Vec3, Vec4Swizzles};

/// Samples along each ray, toward the sun.
const STEPS: u32 = 48;

/// (intensity, how much of the way to the sun the rays reach, decay per step, the moon's share) for Subtle (1) and
/// Strong (2).
pub fn params(strength: u32) -> [f32; 4] {
    match strength {
        2 => [0.45, 0.85, 0.965, 0.35],
        _ => [0.25, 0.7, 0.955, 0.0],
    }
}

const WGSL: &str = r#"
struct U {
    // xy: the sun's place in uv (0..1, top left 0); z: how much of the way to it the rays reach; w: decay per step.
    sun: vec4<f32>,
    // rgb: the tint x intensity x the fade (off screen, behind); a: the sky brightness floor cut out.
    tint: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var depth: texture_2d<f32>;

fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }

// Half size: the sky among the four full-size pixels under this one (those at the clear depth, by their share, so a
// one-pixel gap in foliage counts wherever it falls) near the sun on screen (aspect kept). Each sky pixel's own colour
// is read (a filtered tap at a silhouette would bring in the scenery's colour).
@fragment fn fs_mask(i: VOut) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(depth));
    let full = vec2<f32>(size);
    let px = vec2<i32>(floor(i.pos.xy)) * 2;
    var bright = vec3<f32>(0.0);
    var sky = 0.0;
    for (var j = 0; j < 4; j++) {
        let q = clamp(px + vec2<i32>(j & 1, j >> 1u), vec2<i32>(0), size - 1);
        if (textureLoad(depth, q, 0).x >= 1.0) {
            let c = textureLoad(src, q, 0).rgb;
            bright += c * max(luma(c) - u.tint.a, 0.0) / max(1.0 - u.tint.a, 1e-3);
            sky += 1.0;
        }
    }
    if (sky == 0.0) { return vec4<f32>(0.0); }
    let d = (i.uv - u.sun.xy) * vec2<f32>(full.x / full.y, 1.0);
    let near = 1.0 - smoothstep(0.0, 0.4, length(d));
    let core = 1.0 - smoothstep(0.0, 0.18, length(d));
    // The sky's own brightness, and the sun's glow itself: the dome has no sun disc (the sun is an effect sprite, and
    // may be hidden or not yet drawn), so the open sky around its place shines whatever its colour.
    return vec4<f32>((bright * near + vec3<f32>(core * core * 0.35 * sky)) * 0.25, 1.0);
}

// Half size: the mask marched toward the sun, each step weighted down by the decay.
@fragment fn fs_blur(i: VOut) -> @location(0) vec4<f32> {
    let step = (u.sun.xy - i.uv) * u.sun.z / f32(STEPS);
    var uv = i.uv;
    var w = 1.0;
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var k = 0u; k < STEPS; k++) {
        // Past the screen's edge there is no mask: those steps count as dark, not as the border texel again.
        if (all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0))) {
            sum += textureSampleLevel(src, samp, uv, 0.0).rgb * w;
        }
        total += w;
        w *= u.sun.w;
        uv += step;
    }
    return vec4<f32>(sum / total, 1.0);
}

// Full size: the half-size result added, read where this pixel falls in it (half its full-size place: at an odd size
// the half-size target is rounded up, so stretching it over the screen by uv would drift half a pixel by the far edge).
@fragment fn fs_apply(i: VOut) -> @location(0) vec4<f32> {
    let at = i.pos.xy * 0.5 / vec2<f32>(textureDimensions(src));
    return vec4<f32>(textureSampleLevel(src, samp, at, 0.0).rgb * u.tint.rgb, 0.0);
}
"#;

/// The sky brightness (gamma-space luma) below which nothing shines.
const FLOOR: f32 = 0.55;

/// Where the light comes from this frame: the direction toward it and its colour x share, or None (no shafts).
pub fn light(frame: &Frame, strength: u32) -> Option<(Vec3, Vec3)> {
    let s = frame.sun?;
    let share = if s.moon { params(strength)[3] } else { 1.0 };
    let toward = (-Vec3::from(s.dir)).try_normalize()?;
    // Under the horizon (y points down: the light must travel downward).
    if toward.y >= 0.0 || share <= 0.0 {
        return None;
    }
    Some((toward, Vec3::from(s.color) * share))
}

/// The uniform for `frame` at `strength`: the sun in uv and the tint, or None when there is nothing to draw (no sun,
/// behind the camera, faded out).
pub fn uniform(frame: &Frame, strength: u32) -> Option<[f32; 8]> {
    let (toward, color) = light(frame, strength)?;
    let [intensity, reach, decay, _] = params(strength);
    // The sun at infinity: w = 0.
    let c = frame.view_proj * toward.extend(0.0);
    if c.w <= 1e-4 {
        return None;
    }
    let ndc = c.xy() / c.w;
    let uv = [ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5];
    // Faded out as the sun leaves the screen (gone half a screen past the edge; ndc spans 2 across).
    let off = (ndc.x.abs().max(ndc.y.abs()) - 1.0).max(0.0);
    let fade = 1.0 - off.clamp(0.0, 1.0);
    if fade <= 0.0 {
        return None;
    }
    let t = color * intensity * fade * fade;
    Some([uv[0], uv[1], reach, decay, t.x, t.y, t.z, FLOOR])
}

pub struct GodRays {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    mask: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    apply: wgpu::RenderPipeline,
    format: wgpu::TextureFormat,
    /// The scene size, the two half-size targets and the groups reading the first (blur) and the second (apply).
    size: [u32; 2],
    half: Option<[wgpu::TextureView; 2]>,
    groups: Option<[wgpu::BindGroup; 2]>,
    /// A 1 x 1 unfilterable stand-in for the depth slot of the passes that don't read it.
    no_depth: wgpu::TextureView,
    /// The mask's group, by the scene and depth views it reads.
    scene_group: super::BindCache<(wgpu::TextureView, wgpu::TextureView)>,
    strength: u32,
}

impl GodRays {
    /// `scene`: the scene target's format.
    pub fn new(gpu: &Gpu, scene: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let tex = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("god rays"),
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
                tex(1, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                tex(3, false),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("god rays"),
            source: wgpu::ShaderSource::Wgsl(
                format!("const STEPS: u32 = {STEPS}u;\n{}{WGSL}", super::scenefx::VERTEX).into(),
            ),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("god rays"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let format = soft_format(&gpu.adapter);
        let pipe = |entry, format, blend| pipeline(device, "god rays", &pl, &module, entry, format, blend);
        Self {
            mask: pipe("fs_mask", format, None),
            blur: pipe("fs_blur", format, None),
            apply: pipe("fs_apply", scene, Some(ADD)),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("god rays"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("god rays"),
                size: 32,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            layout,
            format,
            size: [0, 0],
            half: None,
            groups: None,
            no_depth: target(device, "god rays", [1, 1], wgpu::TextureFormat::Rgba8Unorm),
            scene_group: Default::default(),
            strength: 0,
        }
    }

    /// The half-size targets for a scene of `size`, made on first use or a size change.
    pub fn resize(&mut self, gpu: &Gpu, size: [u32; 2]) {
        if self.size == size && self.half.is_some() {
            return;
        }
        self.size = size;
        let half = size.map(|v| v.div_ceil(2).max(1));
        let [a, b] = [0, 1].map(|_| target(&gpu.device, "god rays", half, self.format));
        self.groups = Some([self.group(gpu, &a, &self.no_depth), self.group(gpu, &b, &self.no_depth)]);
        self.half = Some([a, b]);
        self.scene_group.clear();
    }

    pub fn set_strength(&mut self, strength: u32) {
        self.strength = strength;
    }

    fn group(&self, gpu: &Gpu, src: &wgpu::TextureView, depth: &wgpu::TextureView) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("god rays"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(depth) },
            ],
        })
    }

    /// The shafts added to `scene` (with its `depth`, the size given to `resize`), when the frame has a sun to cast
    /// them.
    pub fn draw(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: &Frame,
    ) {
        let (Some([a, b]), Some([g_blur, g_apply]), Some(u)) =
            (&self.half, &self.groups, uniform(frame, self.strength))
        else {
            return;
        };
        super::Put::put(&gpu.queue, &self.uniform, 0, bytemuck::cast_slice(&u));
        let g_mask = self.scene_group.get((scene.clone(), depth.clone()), || self.group(gpu, scene, depth));
        pass(encoder, "god rays mask", a, false, &self.mask, &g_mask);
        pass(encoder, "god rays blur", b, false, &self.blur, g_blur);
        pass(encoder, "god rays apply", scene, true, &self.apply, g_apply);
    }
}

#[cfg(test)]
mod tests {
    use super::super::scenefx::test_util::{filled, read};
    use super::super::scenefx::{Frame, SunFrame};
    use super::*;

    /// Open sky with the sun in the middle of the screen brightens round it more than at the edge; the same view
    /// with scenery everywhere (no sky) is left exactly as it was.
    #[test]
    fn sky_round_the_sun_shines_scenery_alone_does_not() {
        let Ok(gpu) = Gpu::headless() else { return };
        let n = 32u32;
        // Looking straight at a sun up and ahead (y down).
        let toward = Vec3::new(0.0, -0.5, 1.0).normalize();
        let cam = crate::render::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::ZERO,
            target: toward * 10.0,
            up: Vec3::NEG_Y,
            fov_y: 0.8,
        };
        let sun = SunFrame { dir: (-toward).to_array(), color: [1.0; 3], moon: false };
        let fr = Frame {
            view_proj: cam.view_proj(1.0),
            eye: cam.eye,
            target: cam.target,
            fog: None,
            sun: Some(sun),
            shade: 0.0,
        };
        let mut rays = GodRays::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        rays.resize(&gpu, [n, n]);
        rays.set_strength(2);
        let mut out = Vec::new();
        for z in [1.0f32, 0.5] {
            let (tex, view) = filled(&gpu, [n, n], |_, _| [60, 60, 60, 255]);
            let depth = crate::render::depth_view(&gpu.device, n, n);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(z), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rays.draw(&gpu, &mut enc, &view, &depth, &fr);
            gpu.queue.submit([enc.finish()]);
            out.push(read(&gpu, &tex));
        }
        let at = |px: &Vec<[u8; 4]>, x: u32, y: u32| px[(y * n + x) as usize][0];
        assert!(at(&out[0], 16, 16) > at(&out[0], 0, 0) && at(&out[0], 16, 16) > 60, "sky");
        assert!(out[1].iter().all(|p| *p == [60, 60, 60, 255]), "scenery only");
    }

    /// A one-pixel gap of sky in scenery lets light through whichever column it falls on, odd or even.
    #[test]
    fn one_pixel_gaps_shine_on_any_column() {
        let Ok(gpu) = Gpu::headless() else { return };
        let n = 32u32;
        let toward = Vec3::new(0.0, -0.5, 1.0).normalize();
        let cam = crate::render::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::ZERO,
            target: toward * 10.0,
            up: Vec3::NEG_Y,
            fov_y: 0.8,
        };
        let sun = SunFrame { dir: (-toward).to_array(), color: [1.0; 3], moon: false };
        let fr = Frame {
            view_proj: cam.view_proj(1.0),
            eye: cam.eye,
            target: cam.target,
            fog: None,
            sun: Some(sun),
            shade: 0.0,
        };
        let mut rays = GodRays::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        rays.resize(&gpu, [n, n]);
        rays.set_strength(2);
        for gap in [16u32, 17] {
            let (tex, view) = filled(&gpu, [n, n], |_, _| [40, 40, 40, 255]);
            let depth_data: Vec<f32> = (0..n * n).map(|i| if i % n == gap { 1.0 } else { 0.5 }).collect();
            let depth_tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            gpu.queue.write_texture(
                depth_tex.as_image_copy(),
                bytemuck::cast_slice(&depth_data),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n * 4), rows_per_image: Some(n) },
                wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
            );
            let depth = depth_tex.create_view(&Default::default());
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            rays.draw(&gpu, &mut enc, &view, &depth, &fr);
            gpu.queue.submit([enc.finish()]);
            let lit = read(&gpu, &tex).iter().filter(|p| p[0] > 40).count();
            assert!(lit > 0, "gap at column {gap}");
        }
    }

    /// At a silhouette the mask takes only the sky's own colour: bright scenery beside dim sky gives the same shafts
    /// as dark scenery would.
    #[test]
    fn scenery_colour_stays_out_of_the_mask() {
        let Ok(gpu) = Gpu::headless() else { return };
        let n = 32u32;
        let toward = Vec3::new(0.0, -0.5, 1.0).normalize();
        let cam = crate::render::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::ZERO,
            target: toward * 10.0,
            up: Vec3::NEG_Y,
            fov_y: 0.8,
        };
        let sun = SunFrame { dir: (-toward).to_array(), color: [1.0; 3], moon: false };
        let fr = Frame {
            view_proj: cam.view_proj(1.0),
            eye: cam.eye,
            target: cam.target,
            fog: None,
            sun: Some(sun),
            shade: 0.0,
        };
        let mut rays = GodRays::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        rays.resize(&gpu, [n, n]);
        rays.set_strength(2);
        // Scenery in even columns (depth 0.5), dim sky in odd ones (depth at the clear value): the mask reads odd columns
        // (each half-size pixel's centre lands on full-size x = 2k + 1), so a filtered colour tap there would take half
        // of the scenery beside it.
        let depth_data: Vec<f32> = (0..n * n).map(|i| if (i % n).is_multiple_of(2) { 0.5 } else { 1.0 }).collect();
        let mut out = Vec::new();
        for bright in [255u8, 0] {
            let (tex, view) = filled(&gpu, [n, n], |x, _| {
                if x.is_multiple_of(2) { [bright, bright, bright, 255] } else { [40, 40, 40, 255] }
            });
            let depth_tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            gpu.queue.write_texture(
                depth_tex.as_image_copy(),
                bytemuck::cast_slice(&depth_data),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n * 4), rows_per_image: Some(n) },
                wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
            );
            let depth = depth_tex.create_view(&Default::default());
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            rays.draw(&gpu, &mut enc, &view, &depth, &fr);
            gpu.queue.submit([enc.finish()]);
            // The sky columns only (the scenery's own colour differs between the runs).
            out.push(
                read(&gpu, &tex)
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| !(*i as u32 % n).is_multiple_of(2))
                    .map(|(_, p)| p)
                    .collect::<Vec<_>>(),
            );
        }
        assert_eq!(out[0], out[1]);
    }

    fn frame(sun: Option<SunFrame>, target: Vec3) -> Frame {
        let cam =
            crate::render::Camera { jitter: glam::Vec2::ZERO, eye: Vec3::ZERO, target, up: Vec3::NEG_Y, fov_y: 0.8 };
        Frame { view_proj: cam.view_proj(16.0 / 9.0), eye: cam.eye, target: cam.target, fog: None, sun, shade: 0.0 }
    }

    /// The sun ahead and up (y down) lands in the upper half of the screen; behind the camera, under the horizon or
    /// with no sun there is nothing; the moon only on Strong.
    #[test]
    fn sun_on_screen_or_nothing() {
        // Travelling toward +z and down (+y): it is behind us and up, so looking toward -z we face it.
        let sun = SunFrame { dir: [0.0, 0.5, 1.0], color: [1.0, 0.9, 0.8], moon: false };
        let ahead = Vec3::new(0.0, 0.0, -10.0);
        let u = uniform(&frame(Some(sun), ahead), 1).unwrap();
        assert!((u[0] - 0.5).abs() < 1e-4 && u[1] < 0.5, "{u:?}");
        assert!(u[4] > 0.0);
        assert!(uniform(&frame(Some(sun), -ahead), 1).is_none(), "behind");
        let below = SunFrame { dir: [0.0, -0.5, 1.0], ..sun };
        assert!(uniform(&frame(Some(below), ahead), 2).is_none(), "under the horizon");
        assert!(uniform(&frame(None, ahead), 2).is_none());
        let moon = SunFrame { moon: true, ..sun };
        assert!(uniform(&frame(Some(moon), ahead), 1).is_none());
        let strong = uniform(&frame(Some(moon), ahead), 2).unwrap();
        assert!(strong[4] < uniform(&frame(Some(sun), ahead), 2).unwrap()[4]);
    }
}
