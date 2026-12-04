//! Scene effects (ours, not retail; Settings > Scene, each one Off by default): full-screen passes over the finished
//! 3D scene at its own size, after the actors and the effect elements and before the mods' post passes, the screen
//! fades, the scaling pass and the 2D layer. One file each (render/bloom.rs, ...); this one holds what they share and
//! keeps only the ones turned on: an effect that is off has no pass, no target and no pipeline.
//!
//! They use plain render passes on Rgba8 / Rgba16Float targets (no compute, no storage buffers) and read depth as an
//! unfilterable float, so they run on the GL / GLES backend too.

use super::Gpu;
use super::bloom::Bloom;
use super::dof::Dof;
use super::fog::Fog;
use super::godrays::GodRays;
use super::rain::Rain;
use super::volfog::VolFog;
use super::weatherfx::WeatherFx;
use glam::{Mat4, Vec3};

/// What the settings turn on, each 0 = off (retail). `bloom`: config `bloom`, 1 Subtle, 2 Strong. `fog`: config
/// `height_fog`, 1 Height, 2 Dense. `rays`: config `god_rays`, 1 Subtle, 2 Strong. `dof`: config `depth_of_field`, a percent
/// (1..100). `wet`: config `wet_ground`, 1 Subtle, 2 Strong. `air`: config `weather_particles` and `weather_kinds`.
/// `vol`: config `volumetric_fog`, 1 Subtle, 2 Strong.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Want {
    pub bloom: u32,
    pub fog: u32,
    pub rays: u32,
    pub dof: u32,
    pub wet: u32,
    pub air: super::weatherfx::Want,
    pub vol: u32,
}

/// The frame the effects are drawn for.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// The camera's (as the scene was drawn).
    pub view_proj: Mat4,
    pub eye: Vec3,
    /// What the camera looks at: our character in play, the event camera's target in a cutscene.
    pub target: Vec3,
    /// The zone's fog this frame (render::ZoneRenderer::lighting), None without zone lighting.
    pub fog: Option<FogFrame>,
    /// The zone's sun (or moon) this frame, None indoors (no sky dome, or a fixed light) or without zone lighting.
    pub sun: Option<SunFrame>,
    /// The brightest a character in shade can be (render/bloom.rs `shade`), 0 without zone lighting.
    pub shade: f32,
}

/// The light in the sky: the way it travels (world y down), its colour, and whether it is the moon.
#[derive(Clone, Copy, Debug)]
pub struct SunFrame {
    pub dir: [f32; 3],
    pub color: [f32; 3],
    pub moon: bool,
}

/// Retail's fog this frame: colour (gamma space) and range.
#[derive(Clone, Copy, Debug)]
pub struct FogFrame {
    pub color: [f32; 3],
    pub start: f32,
    pub end: f32,
}

impl Frame {
    /// The frame seen by `camera` at `aspect` under `lighting`.
    pub fn new(camera: &super::Camera, aspect: f32, lighting: Option<&crate::dat::weather::Lighting>) -> Self {
        Self {
            view_proj: camera.view_proj(aspect),
            eye: camera.eye,
            target: camera.target,
            fog: lighting.map(|l| FogFrame { color: l.fog.to_array(), start: l.fog_start, end: l.fog_end }),
            sun: lighting.filter(|l| l.sky.is_some() && !l.fixed).map(|l| {
                // `two` holds the sun and the moon (direction, colour each). The sun while it is above the horizon
                // (y down: its light travels downward), else the moon (the eased bump-mapping light `dir` can't tell
                // them apart: it lags both).
                let moon = l.two[0].y <= 0.0;
                let (dir, color) = if moon { (l.two[2], l.two[3]) } else { (l.two[0], l.two[1]) };
                SunFrame { dir: dir.to_array(), color: color.to_array(), moon }
            }),
            shade: lighting.map_or(0.0, |l| super::bloom::shade(l.actor_ambient, [0.0; 4])),
        }
    }
}

impl Want {
    /// Enhanced Graphics' Bloom, Fog, Light Shafts, Depth of Field, Wet Ground and Weather Particles as the frame
    /// draws them.
    pub fn of(e: &crate::enhanced::Enhanced) -> Self {
        Self {
            bloom: e.bloom,
            fog: e.height_fog,
            rays: e.god_rays,
            dof: e.dof,
            wet: e.wet_ground,
            air: super::weatherfx::Want { strength: e.weather_particles, kinds: e.weather_kinds },
            vol: e.volumetric_fog,
        }
    }

    /// zone-shot's switches: FFXI_BLOOM=1|2, FFXI_HEIGHT_FOG=1|2, FFXI_GOD_RAYS=1|2, FFXI_DOF=1..100 (percent),
    /// FFXI_WET_GROUND=1|2 (drawn soaked, whatever the weather), FFXI_WEATHER_PARTICLES=1|2 (with FFXI_WEATHER, the
    /// weather's number or tag, whatever the zone's), FFXI_VOLUMETRIC_FOG=1|2.
    pub fn from_env() -> Self {
        let n = |k: &str| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        Self {
            bloom: n("FFXI_BLOOM"),
            fog: n("FFXI_HEIGHT_FOG"),
            rays: n("FFXI_GOD_RAYS"),
            dof: n("FFXI_DOF"),
            wet: n("FFXI_WET_GROUND"),
            air: super::weatherfx::Want { strength: n("FFXI_WEATHER_PARTICLES"), kinds: super::weatherfx::ALL },
            vol: n("FFXI_VOLUMETRIC_FOG"),
        }
    }

    /// Whether any effect is on (the stage is made only then).
    pub fn any(&self) -> bool {
        self.bloom != 0
            || self.fog != 0
            || self.rays != 0
            || self.dof != 0
            || self.wet != 0
            || self.air.any()
            || self.vol != 0
    }
}

pub struct SceneFx {
    /// The scene target's format (the passes that write it are made for it).
    format: wgpu::TextureFormat,
    bloom: Option<Bloom>,
    fog: Option<Fog>,
    rays: Option<GodRays>,
    dof: Option<Dof>,
    rain: Option<Rain>,
    air: Option<WeatherFx>,
    vol: Option<VolFog>,
    /// The volumetric fog's state this frame (render/volfog.rs).
    vol_state: super::volfog::Volume,
    /// The ground's wetness this frame (render/rain.rs).
    wetness: super::rain::Wetness,
    /// The weather particles' state this frame (render/weatherfx.rs).
    air_state: super::weatherfx::Air,
    /// The scene's size, as `prepare` was given it.
    size: [u32; 2],
}

impl SceneFx {
    pub fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            bloom: None,
            fog: None,
            rays: None,
            dof: None,
            rain: None,
            air: None,
            vol: None,
            vol_state: Default::default(),
            wetness: Default::default(),
            air_state: Default::default(),
            size: [1, 1],
        }
    }

    /// Makes what `want` turns on for a scene of `size` (made on first use or a size change) and lets go of what it
    /// turns off.
    pub fn prepare(&mut self, gpu: &Gpu, want: Want, size: [u32; 2]) {
        self.size = size;
        if want.bloom == 0 {
            self.bloom = None;
        } else {
            let b = self.bloom.get_or_insert_with(|| Bloom::new(gpu, self.format));
            b.resize(gpu, size);
            b.set_strength(gpu, want.bloom);
        }
        if want.fog == 0 {
            self.fog = None;
        } else {
            self.fog.get_or_insert_with(|| Fog::new(gpu, self.format)).set_strength(want.fog);
        }
        if want.rays == 0 {
            self.rays = None;
        } else {
            let r = self.rays.get_or_insert_with(|| GodRays::new(gpu, self.format));
            r.resize(gpu, size);
            r.set_strength(want.rays);
        }
        if want.dof == 0 {
            self.dof = None;
        } else {
            let d = self.dof.get_or_insert_with(|| Dof::new(gpu, self.format));
            d.resize(gpu, size);
            d.set_strength(want.dof);
        }
        if want.wet == 0 {
            self.rain = None;
        } else {
            self.rain.get_or_insert_with(|| Rain::new(gpu, self.format)).set_strength(want.wet);
        }
        // Kept while the particles fade out after the setting goes off (Air::shows; never on a gated adapter, whose
        // setting is always off, so none ever shows).
        if want.air.any() || self.air_state.shows() {
            self.air.get_or_insert_with(|| WeatherFx::new(gpu, self.format));
        } else {
            self.air = None;
        }
        // Kept while it fades out after the setting goes off (Volume::shows).
        if want.vol != 0 || self.vol_state.shows() {
            self.vol.get_or_insert_with(|| VolFog::new(gpu, self.format)).resize(gpu, size);
        } else {
            self.vol = None;
        }
    }

    /// The volumetric fog's state for the frames drawn next (set before `prepare`, which keeps the pass while it
    /// fades out).
    pub fn set_volume(&mut self, vol: &super::volfog::Volume) {
        self.vol_state.clone_from(vol);
    }

    /// The weather particles' state for the frames drawn next (set before `prepare`, which keeps the pass while any
    /// show).
    pub fn set_air(&mut self, air: super::weatherfx::Air) {
        self.air_state = air;
    }

    /// The ground's wetness for the frames drawn next.
    pub fn set_rain(&mut self, wetness: super::rain::Wetness) {
        self.wetness = wetness;
    }

    /// The effects turned on, over `scene` (the plain, not sRGB, view of the scene target, the size `prepare` was
    /// given) with its `depth`, in the order light travels: the wet ground's surface, the fog in the air (the height
    /// fog, then the volume's mist and lamp halos), the shafts
    /// through it, what the weather carries close by (it fades in retail's fog itself), the glow of what is bright,
    /// then the lens's focus over all of it.
    pub fn draw(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: &Frame,
    ) {
        if let Some(w) = &self.rain {
            w.draw(gpu, encoder, scene, depth, frame, &self.wetness);
        }
        if let Some(f) = &self.fog {
            f.draw(gpu, encoder, scene, depth, frame);
        }
        if let Some(v) = &self.vol {
            v.draw(gpu, encoder, scene, depth, frame, &self.vol_state);
        }
        if let Some(r) = &self.rays {
            r.draw(gpu, encoder, scene, depth, frame);
        }
        if let Some(a) = &self.air {
            a.draw(gpu, encoder, scene, depth, self.size, frame, &self.air_state);
        }
        if let Some(b) = &self.bloom {
            b.draw(gpu, encoder, scene, super::bloom::daylight(frame), frame.shade);
        }
        if let Some(d) = &self.dof {
            d.draw(gpu, encoder, scene, depth, frame);
        }
    }
}

/// The full-screen triangle every pass draws (`uv` 0..1, top left 0).
pub(super) const VERTEX: &str = r#"
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> VOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
"#;

/// Colour added to what is there, alpha kept.
pub(super) const ADD: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

/// The intermediate targets' format: Rgba16Float where the device renders, filters and blends it (no banding in the
/// soft gradients), else Rgba8Unorm, which every backend can.
pub(super) fn soft_format(adapter: &wgpu::Adapter) -> wgpu::TextureFormat {
    use wgpu::TextureFormatFeatureFlags as F;
    let f = wgpu::TextureFormat::Rgba16Float;
    let ff = adapter.get_texture_format_features(f);
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    if ff.allowed_usages.contains(usage) && ff.flags.contains(F::FILTERABLE | F::BLENDABLE) {
        f
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    }
}

/// A full-screen pipeline of `module`'s `vs` and `entry`.
pub(super) fn pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    entry: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// A target the passes render into and then sample.
pub(super) fn target(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// One full-screen draw into `view`: cleared first (`load` None) or drawn over.
pub(super) fn pass(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    keep: bool,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
) {
    let load = if keep { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) };
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
pub(crate) mod test_util {
    use super::Gpu;

    /// An Rgba8Unorm scene target filled with `rgba`, and its view.
    pub fn filled(gpu: &Gpu, size: [u32; 2], rgba: impl Fn(u32, u32) -> [u8; 4]) -> (wgpu::Texture, wgpu::TextureView) {
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let data: Vec<u8> =
            (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| (x, y))).flat_map(|(x, y)| rgba(x, y)).collect();
        gpu.queue.write_texture(
            tex.as_image_copy(),
            &data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * 4), rows_per_image: Some(size[1]) },
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
        let view = tex.create_view(&Default::default());
        (tex, view)
    }

    /// The texture's pixels, row by row.
    pub fn read(gpu: &Gpu, tex: &wgpu::Texture) -> Vec<[u8; 4]> {
        let (w, h) = (tex.width(), tex.height());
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
        (0..h).flat_map(|y| d[(y * row) as usize..(y * row + w * 4) as usize].as_chunks::<4>().0.to_vec()).collect()
    }

    /// WCAG 2.3.1's general flash counted on one pixel's light over time (relative luminance, linear): a change
    /// counts once the light has moved 0.1 from its last extreme the other way while the darker is under 0.8 (as
    /// render/reflect.rs counts the water's). Returns the changes.
    pub fn changes(light: &[f32]) -> u32 {
        let (mut lo, mut hi, mut dir, mut n) = (light[0], light[0], 0i32, 0u32);
        for &l in &light[1..] {
            lo = lo.min(l);
            hi = hi.max(l);
            if dir >= 0 && hi - l >= 0.1 && l < 0.8 {
                (n, dir, lo) = (n + 1, -1, l);
            } else if dir <= 0 && l - lo >= 0.1 && lo < 0.8 {
                (n, dir, hi) = (n + 1, 1, l);
            }
            if dir < 0 {
                hi = l;
            } else if dir > 0 {
                lo = l;
            }
        }
        n
    }

    /// Relative luminance (linear) of a gamma-space colour.
    pub fn luminance(c: [f32; 3]) -> f32 {
        let l = |x: f32| x.clamp(0.0, 1.0).powf(2.2);
        0.2126 * l(c[0]) + 0.7152 * l(c[1]) + 0.0722 * l(c[2])
    }
}
