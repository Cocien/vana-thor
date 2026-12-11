//! wgpu renderer for zone scenery.

pub mod anim;
pub mod bloom;
pub mod blurfx;
pub mod character;
pub mod cloth;
pub mod clouds;
pub mod cull;
pub mod dancer;
pub mod disint;
pub mod dof;
pub mod effects;
pub mod fog;
pub mod fsr1;
pub mod godrays;
pub mod gputime;
pub mod grass;
pub mod invwin;
pub mod lampshadow;
pub mod leak;
pub mod mipgen;
pub mod movie;
pub mod mtext;
pub mod occlusion;
pub mod points;
pub mod portrait;
pub mod postfx;
pub mod probes;
pub mod rain;
pub mod reflect;
pub mod scale;
pub mod scenefx;
pub mod screenfx;
pub mod screens;
pub mod shadow;
pub mod shore;
pub mod smaa;
pub mod ssao;
pub mod sway;
pub mod tonemap;
pub mod ui;
pub mod upload;
pub mod upscale;
pub mod volfog;
pub mod weatherfx;
pub mod worldshadow;

use crate::dat::zone::ZoneScene;
use anyhow::{Context, Result};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

/// Retail's depth buffer is D24S8 (FUN_100033c0, the table at 0x10350650; D16 only as the 16-bit fallback). A float
/// just under 1.0 steps by 2^-24, a 24-bit buffer's step, so stacked layers (Port Bastok's harbour water) separate
/// as on retail.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

pub struct Gpu {
    /// The instance the surface came from (held, never read).
    #[allow(dead_code)]
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// Mip jobs waiting for a frame (render/mipgen.rs) and this frame's copy budget (render/upload.rs).
    pub mips: std::sync::Mutex<mipgen::MipGen>,
    pub uploads: std::sync::Mutex<upload::Budget>,
    pub pipes: std::sync::Arc<PipeCache>,
    /// The device's `max_texture_dimension_2d` (fixed when it is made; Device::limits copies every limit).
    pub max_texture_2d: u32,
}

/// Per-format `OnceLock` slots so compiling pipelines for one `TextureFormat` (e.g. `HDR_FORMAT`)
/// never holds a map lock that blocks another format (`config.format`).
struct FormatSlots<T> {
    slots: std::sync::Mutex<HashMap<wgpu::TextureFormat, std::sync::Arc<std::sync::OnceLock<T>>>>,
}

impl<T> Default for FormatSlots<T> {
    fn default() -> Self {
        Self { slots: std::sync::Mutex::new(HashMap::new()) }
    }
}

impl<T: Clone> FormatSlots<T> {
    fn slot(&self, format: wgpu::TextureFormat) -> std::sync::Arc<std::sync::OnceLock<T>> {
        let mut map = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        map.entry(format).or_default().clone()
    }

    fn get_or_init(&self, format: wgpu::TextureFormat, build: impl FnOnce() -> T) -> T {
        self.slot(format).get_or_init(build).clone()
    }

    fn is_ready(&self, format: wgpu::TextureFormat) -> bool {
        let map = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        map.get(&format).is_some_and(|slot| slot.get().is_some())
    }
}

/// Pipelines made once per device, by any thread (Gpu::warm makes them at start-up).
pub struct PipeCache {
    device: wgpu::Device,
    mips: std::sync::OnceLock<mipgen::Pipes>,
    anim: std::sync::OnceLock<(wgpu::ComputePipeline, wgpu::BindGroupLayout)>,
    cloth: std::sync::OnceLock<(wgpu::ComputePipeline, wgpu::ComputePipeline, wgpu::BindGroupLayout)>,
    zone: FormatSlots<ZonePipes>,
    effects: FormatSlots<std::result::Result<std::sync::Arc<effects::EffectsPipes>, String>>,
    /// Grass (render/grass.rs), made at its first use.
    grass: FormatSlots<grass::Pipes>,
    /// Formats currently queued on a background warm thread.
    warming: std::sync::Mutex<std::collections::HashSet<wgpu::TextureFormat>>,
    /// The material maps of a texture without any: a flat normal, roughness 1, metal 0.
    flat_material: std::sync::OnceLock<(wgpu::TextureView, wgpu::TextureView)>,
}

impl PipeCache {
    pub fn mips(&self) -> &mipgen::Pipes {
        self.mips.get_or_init(|| mipgen::Pipes::new(&self.device))
    }

    pub fn anim(&self) -> &(wgpu::ComputePipeline, wgpu::BindGroupLayout) {
        self.anim.get_or_init(|| anim::pipeline(&self.device))
    }

    pub fn cloth(&self) -> &(wgpu::ComputePipeline, wgpu::ComputePipeline, wgpu::BindGroupLayout) {
        self.cloth.get_or_init(|| cloth::pipelines(&self.device))
    }

    pub fn zone(&self, format: wgpu::TextureFormat) -> ZonePipes {
        self.zone.get_or_init(format, || ZonePipes::new(&self.device, format))
    }

    /// True once zone pipelines for `format` are compiled, without blocking.
    pub fn zone_ready(&self, format: wgpu::TextureFormat) -> bool {
        self.zone.is_ready(format)
    }

    pub fn effects(&self, format: wgpu::TextureFormat) -> Result<std::sync::Arc<effects::EffectsPipes>> {
        let res = self.effects.get_or_init(format, || {
            effects::EffectsPipes::new(&self.device, format).map(std::sync::Arc::new).map_err(|e| format!("{e:#}"))
        });
        res.map_err(|e| anyhow::anyhow!("{e}"))
    }

    /// True once effects pipelines for `format` have finished compiling (or failed on an underspec GPU), without blocking.
    pub fn effects_ready(&self, format: wgpu::TextureFormat) -> bool {
        self.effects.is_ready(format)
    }

    /// Starts warming `format`'s zone and effects pipelines in the background if not already ready or warming.
    pub fn ensure_warm(self: &std::sync::Arc<Self>, format: wgpu::TextureFormat) {
        if self.zone_ready(format) && self.effects_ready(format) {
            return;
        }
        let inserted = {
            let mut w = self.warming.lock().unwrap_or_else(|e| e.into_inner());
            w.insert(format)
        };
        if !inserted {
            return;
        }
        let pipes = self.clone();
        std::thread::spawn(move || {
            pipes.zone(format);
            let _ = pipes.effects(format);
        });
    }

    pub fn grass(&self, format: wgpu::TextureFormat) -> grass::Pipes {
        let zone = self.zone(format);
        self.grass
            .get_or_init(format, || grass::pipes(&self.device, &zone.globals_layout, &zone.texture_layout, format))
    }
}

/// How much the first start trusts the GPU with (Config::low_spec_defaults).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GpuClass {
    Capable,
    /// The GL / GLES backend (no Vulkan, DX12 or Metal driver: old iGPUs, a Raspberry Pi's GL, ARM handhelds) or a
    /// GPU without BC textures (every desktop GPU has them; mobile and SBC GPUs don't).
    LowSpec,
    /// A software rasterizer (llvmpipe, WARP).
    Software,
}

impl GpuClass {
    /// `features`: the adapter's, not the device's (BC is left off the device on GL).
    pub fn of(info: &wgpu::AdapterInfo, features: wgpu::Features) -> Self {
        if info.device_type == wgpu::DeviceType::Cpu {
            Self::Software
        } else if info.backend == wgpu::Backend::Gl || !features.contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
            Self::LowSpec
        } else {
            Self::Capable
        }
    }
}

/// FFXI_LOW_LIMITS's limits: a GLES 3.1 Mali / V3D class device. wgpu's downlevel defaults (16 KiB uniform buffers,
/// 15 inter-stage variables, 4 colour attachments, 256 3D textures, 16352 bytes of workgroup storage, the rest
/// WebGPU's defaults) with 8 storage buffers per stage and 4096 textures.
const LOW_LIMITS: wgpu::Limits = wgpu::Limits {
    max_storage_buffers_per_shader_stage: 8,
    max_texture_dimension_1d: 4096,
    max_texture_dimension_2d: 4096,
    ..wgpu::Limits::downlevel_defaults()
};

/// What the client needs of a device, every limit: LOW_LIMITS, where the whole test suite runs on GLES 3.1, with the
/// effects update's 8 storage buffers in one stage (render/effects.rs). zone.wgsl's widest vertex output takes 14
/// inter-stage variables and the mip generator's solve pass 256 invocations in x (render/mipgen.rs), both within it.
const NEEDED: wgpu::Limits = wgpu::Limits {
    max_storage_buffers_per_shader_stage: effects::STORAGE_NEEDED,
    max_texture_dimension_1d: 2048,
    max_inter_stage_shader_variables: 14,
    ..LOW_LIMITS
};

/// The device limits to ask for: WebGPU's defaults with up to 16 storage buffers per stage (the GPU culling binds 8 in
/// compute, the effects update 8; desktop GPUs allow far more), lowered to whatever the adapter can't meet. A GLES
/// device (a Raspberry Pi's V3D has 15 inter-stage variables, the default is 16) then still opens; short_limits says
/// whether that is enough.
fn wanted_limits(adapter: &wgpu::Limits) -> wgpu::Limits {
    wgpu::Limits {
        max_storage_buffers_per_shader_stage: adapter.max_storage_buffers_per_shader_stage.min(16),
        // FSR's shading change pyramid binds 6 storage textures (default 4).
        max_storage_textures_per_shader_stage: adapter.max_storage_textures_per_shader_stage.min(16),
        ..Default::default()
    }
    .or_worse_values_from(adapter)
}

/// Every limit of `limits` below what the client needs (NEEDED), one line each.
fn short_limits(limits: &wgpu::Limits) -> Vec<String> {
    let mut out = Vec::new();
    NEEDED.check_limits_with_fail_fn(limits, false, |name, needed, has| {
        out.push(format!("{name} is {has}, the client needs {needed}"));
    });
    out
}

/// The limits the client sees of `adapter`: its own, or under FFXI_LOW_LIMITS (tests) no more than LOW_LIMITS.
fn adapter_limits(adapter: &wgpu::Adapter) -> wgpu::Limits {
    match std::env::var_os("FFXI_LOW_LIMITS") {
        Some(_) => adapter.limits().or_worse_values_from(&LOW_LIMITS),
        None => adapter.limits(),
    }
}

/// The GPUs that can draw to `surface` (or any, headless), by name.
pub fn adapter_names(instance: &wgpu::Instance, surface: Option<&wgpu::Surface>) -> Vec<String> {
    let mut names: Vec<String> = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()))
        .into_iter()
        .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
        .map(|a| a.get_info().name)
        .collect();
    // One per card: each backend (Vulkan, GL, ...) lists it, with its driver part ("... (RADV NAVI21)", "...
    // (radeonsi, navi21, ...)"); the first (the preferred backend's) stays.
    let mut seen = std::collections::HashSet::new();
    names.retain(|n| seen.insert(n.split(" (").next().unwrap_or(n).trim().to_string()));
    names
}

/// Adapters by kind, best first: discrete, integrated, virtual, other, software.
fn rank(t: wgpu::DeviceType) -> u8 {
    match t {
        wgpu::DeviceType::DiscreteGpu => 0,
        wgpu::DeviceType::IntegratedGpu => 1,
        wgpu::DeviceType::VirtualGpu => 2,
        wgpu::DeviceType::Other => 3,
        wgpu::DeviceType::Cpu => 4,
    }
}

/// With WGPU_BACKEND set, the best adapter (discrete first, software last) of its backends.
fn preferred_backend(instance: &wgpu::Instance, surface: Option<&wgpu::Surface>) -> Option<wgpu::Adapter> {
    let backends = wgpu::Backends::from_env()?;
    pollster::block_on(instance.enumerate_adapters(backends))
        .into_iter()
        .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
        .min_by_key(|a| rank(a.get_info().device_type))
}

impl Gpu {
    pub fn new(instance: wgpu::Instance, surface: Option<&wgpu::Surface>) -> Result<Self> {
        Self::with_adapter(instance, surface, "")
    }

    /// The adapter named `preferred` when it can drive the surface; otherwise (or empty) the high-performance one.
    pub fn with_adapter(instance: wgpu::Instance, surface: Option<&wgpu::Surface>, preferred: &str) -> Result<Self> {
        // By name, WGPU_BACKEND's copy of the card first.
        let first = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::all());
        let named = (!preferred.is_empty())
            .then(|| {
                pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()))
                    .into_iter()
                    .filter(|a| a.get_info().name == preferred && surface.is_none_or(|s| a.is_surface_supported(s)))
                    .min_by_key(|a| !first.contains(a.get_info().backend.into()))
            })
            .flatten();
        if !preferred.is_empty() && named.is_none() {
            log::warn!("GPU {preferred:?} not found or can't drive the window; using the default");
        }
        let first_pick = match named.or_else(|| preferred_backend(&instance, surface)) {
            Some(a) => a,
            None => pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            }))
            .context("no suitable GPU adapter")?,
        };
        // The game (a surface) needs every limit (short_limits): when the first pick is short and another adapter for
        // the window has enough (another backend of the card, a second GPU), that one runs. FFXI_LOW_LIMITS and
        // headless tools keep the first pick.
        let enough = |a: &wgpu::Adapter| short_limits(&wanted_limits(&adapter_limits(a))).is_empty();
        let adapter = if surface.is_some() && std::env::var_os("FFXI_LOW_LIMITS").is_none() && !enough(&first_pick) {
            let other = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()))
                .into_iter()
                .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)) && enough(a))
                .min_by_key(|a| rank(a.get_info().device_type));
            match other {
                Some(a) => {
                    let (was, now) = (first_pick.get_info(), a.get_info());
                    log::warn!(
                        "{} ({:?}) is short of what the client needs; using {} ({:?})",
                        was.name,
                        was.backend,
                        now.name,
                        now.backend
                    );
                    a
                }
                None => first_pick,
            }
        } else {
            first_pick
        };
        let info = adapter.get_info();
        log::info!("GPU: {} ({:?}, {:?})", info.name, info.backend, info.device_type);
        // BC textures go up compressed when the adapter has them (zone and model DXT1 / DXT3); timestamps between
        // passes give the F12 overlay its GPU times (render/gputime.rs); indirect draws from any instance let the
        // scenery be culled on the GPU (render/cull.rs).
        let mut wanted = wgpu::Features::TEXTURE_COMPRESSION_BC
            | wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
            | wgpu::Features::INDIRECT_FIRST_INSTANCE
            | wgpu::Features::POLYGON_MODE_LINE
            // The upscaler's inputs and FSR's passes: read-write storage in R8 / R16F / RG16F and others, R32F filtered,
            // coherent storage buffers (SPD's cross-workgroup reads; render/upscale).
            | wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
            | wgpu::Features::FLOAT32_FILTERABLE
            | wgpu::Features::MEMORY_DECORATION_COHERENT
            | wgpu::Features::CLEAR_TEXTURE;
        // FFXI_NO_GPU_TIME / FFXI_NO_CULL: without the timestamps or the culling's indirect draws (driver checks).
        if std::env::var_os("FFXI_NO_GPU_TIME").is_some() {
            wanted.remove(wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
        }
        if std::env::var_os("FFXI_NO_CULL").is_some() {
            wanted.remove(wgpu::Features::INDIRECT_FIRST_INSTANCE);
        }
        // Not BC on GL: wgpu's GL backend drops a compressed copy from a buffer whose rows are padded (it passes the
        // padded size to glCompressedTexSubImage2D), so the GPU-made mips of BC textures (render/mipgen.rs) would
        // stay black. GL takes the RGBA path instead.
        // GLES compute scenery culling often drops every run (actors still draw). On Android, Adreno often does the
        // same on Vulkan (sky and actors, no scenery). FFXI_NO_CULL still forces the unculled path for debugging.
        if info.backend == wgpu::Backend::Gl {
            wanted.remove(wgpu::Features::TEXTURE_COMPRESSION_BC | wgpu::Features::INDIRECT_FIRST_INSTANCE);
        }
        #[cfg(target_os = "android")]
        wanted.remove(wgpu::Features::INDIRECT_FIRST_INSTANCE);
        let required_features = adapter.features() & wanted;
        log::info!("device features {required_features:?}");
        BC.store(
            required_features.contains(wgpu::Features::TEXTURE_COMPRESSION_BC),
            std::sync::atomic::Ordering::Relaxed,
        );
        crate::material::set_gpu_support(required_features.contains(wgpu::Features::TEXTURE_COMPRESSION_BC));
        set_uncompressed(uncompressed());
        let required_limits = wanted_limits(&adapter_limits(&adapter));
        log::info!("device limits {required_limits:?}");
        // Below what the world's pipelines need, the game's device would open and the first such pipeline panic: the
        // game (a surface) stops here and says why. Headless tools (UI shots and the like) and FFXI_LOW_LIMITS, which
        // looks for those pipelines, go on with the errors logged.
        let short = short_limits(&required_limits);
        for line in &short {
            log::error!("below what the client needs: {line}");
        }
        if !short.is_empty() && surface.is_some() && std::env::var_os("FFXI_LOW_LIMITS").is_none() {
            anyhow::bail!("{} ({:?}) can't run the client: {}", info.name, info.backend, short.join("; "));
        }
        let desc = wgpu::DeviceDescriptor { required_features, required_limits, ..Default::default() };
        // The neural engine's device, else DLSS's (NGX's extensions, an NVIDIA GPU on Vulkan with the runtime only),
        // else the usual one.
        let (device, queue) = match neural_device(&adapter, &desc) {
            Some(made) => {
                upscale::dlss::set_status(Err("the neural rendering engine's device is in use".into()));
                made
            }
            None => match upscale::dlss::device(&adapter, &desc) {
                Some(made) => made,
                None => pollster::block_on(adapter.request_device(&desc))?,
            },
        };
        let pipes = std::sync::Arc::new(PipeCache {
            device: device.clone(),
            mips: Default::default(),
            anim: Default::default(),
            cloth: Default::default(),
            zone: Default::default(),
            effects: Default::default(),
            grass: Default::default(),
            warming: Default::default(),
            flat_material: Default::default(),
        });
        let max_texture_2d = device.limits().max_texture_dimension_2d;
        let gpu = Self {
            instance,
            adapter,
            device,
            queue,
            mips: Default::default(),
            uploads: Default::default(),
            pipes,
            max_texture_2d,
        };
        upscale::set_status(upscale::supported(&gpu));
        crate::enhanced::Caps::set_running(&gpu.adapter.get_info());
        Ok(gpu)
    }

    /// Makes the shared pipelines on a worker thread, so no frame compiles them later.
    pub fn warm(&self, formats: &[wgpu::TextureFormat]) {
        let (pipes, formats) = (self.pipes.clone(), formats.to_vec());
        {
            let mut w = pipes.warming.lock().unwrap_or_else(|e| e.into_inner());
            for &f in &formats {
                w.insert(f);
            }
        }
        std::thread::spawn(move || {
            let t = std::time::Instant::now();
            pipes.mips();
            pipes.anim();
            pipes.cloth();
            for f in formats {
                pipes.zone(f);
                let _ = pipes.effects(f);
            }
            log::info!("pipelines ready in {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
        });
    }

    /// Records waiting mip jobs, up to `budget` level-0 texels.
    pub fn run_mips(&self, encoder: &mut wgpu::CommandEncoder, budget: u64) {
        if let Ok(mut m) = self.mips.lock()
            && m.pending()
        {
            m.run(&self.device, self.pipes.mips(), encoder, budget);
        }
    }

    /// Every waiting mip job, submitted now.
    pub fn flush_mips(&self) {
        if self.mips.lock().is_ok_and(|m| m.pending()) {
            let mut enc = self.device.create_command_encoder(&Default::default());
            self.run_mips(&mut enc, u64::MAX);
            self.queue.submit([enc.finish()]);
        }
    }

    pub fn mips_done(&self) -> u64 {
        self.mips.lock().map_or(0, |m| m.done())
    }

    pub fn headless() -> Result<Self> {
        Self::new(wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle()), None)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    color: [u8; 4],
    uv: [f32; 2],
    /// Bit 0: the MMB model's flag 0x1000 (header u32 +0x10 bit 28): lit by the sub-area's 'ev10' while one is in.
    /// Bit 1: a bump-mapped corner (config 0017). Bits 8..31: ZoneGeometry::deltas index + 1 (0 none): an animated
    /// mesh's delta (render/sway.rs), or with bit 1 the corner's tangent.
    flags: u32,
}

/// An overlay line end: world position and colour (gamma-space RGBA).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq, Debug)]
pub struct LineVertex {
    pub pos: [f32; 3],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Uniforms {
    view_proj: [[f32; 4]; 4],
    light: [f32; 4],
    fog_color: [f32; 4],
    fog: [f32; 4],
    eye: [f32; 4],
    inv_view_proj: [[f32; 4]; 4],
    // Zone lighting (dat/weather.rs); sun[3] = 1 when enabled.
    sun: [f32; 4],
    sun_color: [f32; 4],
    ambient: [f32; 4],
    actor_sun: [f32; 4],
    actor_color: [f32; 4],
    actor_ambient: [f32; 4],
    sky_info: [f32; 4],
    clear: [f32; 4],
    sky_colors: [[f32; 4]; 8],
    sky_stops: [[f32; 4]; 2],
    /// x: the area slot of 'ev10' while a sub-area is shown (0 none).
    area_info: [f32; 4],
    /// The voyage matrix (identity off a ship's voyage).
    voyage: [[f32; 4]; 4],
    /// Config 0017 off (FUN_10181b50): the sun and the moon as two lights, (direction, colour) each.
    two: [[f32; 4]; 4],
    /// x: 1 with bump mapping on (one eased light, vertex fog), 0 off (two lights, table fog); y: Lighting
    /// Enhanced (per-pixel lights); z: 1 with Material Maps, w their strength.
    modes: [f32; 4],
    /// Windowed mode's light boost (light_boost): rgb factors, w = 1 on.
    boost: [f32; 4],
    /// x: the textures' LOD bias (lod_bias); y, z: Model Detail (cull::Detail::uniform).
    lod: [f32; 4],
    /// The view matrix (D3DXMatrixLookAtRH): the gear shine's camera space (D3DTSS_TCI_CAMERASPACE*).
    view: [[f32; 4]; 4],
    /// x: 1 with PS2 Accuracy on.
    ps2: [f32; 4],
}

/// Windowed mode's light boost (FUN_1000be50, the SetLight wrapper FUN_1000bf30's helper; only while config 0034 !=
/// 0, where no gamma ramp is set): a light whose diffuse r, g and b are all below 0.8 has each multiplied by 2.3 x
/// ramp[i] / 65535 of its channel's gamma ramp (FUN_10017100: red entry 120, green 116, blue 128) and capped at 1.
/// The ramp is FUN_100171b0's, built whether or not it is set: ftol(65535 (i / 255)^(1 / max(g, 0.01))), g the
/// channel's gamma (base 0028 + 1 + Gameplay R / G / B / 100). Returns the factors, w = 1.
pub fn light_boost(gamma: [f32; 3]) -> [f32; 4] {
    let ramp = |i: u32, g: f32| -> u16 {
        let g = g.max(0.01) as f64;
        ((i as f64 * (1.0f32 / 255.0) as f64).powf(1.0 / g) * 65535.0) as u16
    };
    let f = |i: u32, g: f32| ramp(i, g) as f32 * f32::from_bits(0x381333c6);
    [f(120, gamma[0]), f(116, gamma[1]), f(128, gamma[2]), 1.0]
}

/// Bump mapping's light mode (zone +0x3949c): config 0017 (copied from +0x394a0 at each zone load, FUN_1017a560
/// 0x1017a76e), forced off in zones 0xb6, 0x2d3 and 0x2e6 (env +0x1b4, 0x1017a784..0x1017a7a4). On: one eased light
/// for the scenery and the lit effects (FUN_100467e0 0x10046c01); off: the sun and the moon as two lights.
pub fn bump_lighting(tool_0017: u32, zone: u32) -> bool {
    tool_0017 != 0 && !matches!(zone, 0xb6 | 0x2d3 | 0x2e6)
}

/// A colour through the windowed boost (zone.wgsl `boost`, FUN_1000be50 for lights, FUN_10188e00 for the ambient):
/// with the boost on and every part below 0.8, each part times its factor, capped at 1.
pub fn boosted(c: glam::Vec3, boost: [f32; 4]) -> glam::Vec3 {
    if boost[3] > 0.5 && c.max_element() < 0.8 {
        (c * glam::Vec3::new(boost[0], boost[1], boost[2])).min(glam::Vec3::ONE)
    } else {
        c
    }
}

/// Area environments (DAT_10631f24 area objects) the scenery is lit by, slot 0 unused.
pub const AREAS: usize = 64;

/// One area's lighting as the shader takes it: sun (w = 1 when it has an environment), sun colour, ambient, fog
/// colour, fog (start, end).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AreaGpu {
    sun: [f32; 4],
    sun_color: [f32; 4],
    ambient: [f32; 4],
    fog_color: [f32; 4],
    fog: [f32; 4],
    actor_sun: [f32; 4],
    actor_color: [f32; 4],
    actor_ambient: [f32; 4],
    /// The two lights of bump-off mode, as Uniforms::two.
    two: [[f32; 4]; 4],
}

/// Door parts the GPU animates (slot 0 unused).
pub const PARTS: usize = 512;

/// A door part's two channels (scheduler ops 0x0d rotate / 0x0c translate): from, to, (start tick, ticks).
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
pub struct PartGpu {
    rot_from: [f32; 4],
    rot_to: [f32; 4],
    rot_time: [f32; 4],
    pos_from: [f32; 4],
    pos_to: [f32; 4],
    pos_time: [f32; 4],
}

impl PartGpu {
    /// A channel's value at tick `now` (linear, exact at the end: FUN_10043b00 / FUN_10043ab0).
    fn at(from: [f32; 4], to: [f32; 4], time: [f32; 4], now: f32) -> [f32; 3] {
        let k = if time[1] <= 0.0 { 1.0 } else { ((now - time[0]) / time[1]).clamp(0.0, 1.0) };
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k)
    }
}

/// One scenery model: a range of the shared index buffer, its base vertex in the shared vertex buffer.
#[derive(Clone)]
struct Draw {
    first_index: u32,
    index_count: u32,
    base_vertex: i32,
    instances: std::ops::Range<u32>,
    texture: usize,
    /// Instances placed mirrored (scale.x * scale.z < 0, inst+0xd4): culled the other way.
    mirrored: std::ops::Range<u32>,
    /// Back faces culled (CCW, or CW when mirrored); MMB model bit 29 draws both sides.
    cull: bool,
    /// FUN_1017c9c0's states: bit 0 alpha test (placements named '_', inst+0xd6), bit 1 alpha blend (MMB model bit 31:
    /// no depth write, ZBIAS 8). Drawn in that order: opaque, cut out, blended.
    mode: u8,
    /// The indirect argument slots of its two runs (draw_runs), when the scenery is culled.
    args: [u32; 2],
    /// A bump-mapped model's normal map (ZoneGeometry::bumps index; config 0017).
    bump: Option<usize>,
}

impl Draw {
    /// Its runs: the normal placements culled back and the mirrored ones front, or all of them in one draw.
    fn runs(&self) -> [(usize, std::ops::Range<u32>); 2] {
        if self.cull {
            [(1, self.instances.clone()), (2, self.mirrored.clone())]
        } else {
            [(0, self.instances.start..self.mirrored.end), (0, 0..0)]
        }
    }
}

/// The whole scene mirrored's culling (ZoneRenderer::mirror_scene_cull): the runs that may show (GPU culling) or each
/// run's placed instances (CPU culling), for the zone and a shown sub-area.
struct MirrorCull {
    zone_shown: Vec<bool>,
    zone_placed: Vec<std::ops::Range<u32>>,
    sub_shown: Vec<bool>,
    sub_placed: Vec<std::ops::Range<u32>>,
}

/// How a scenery draw's instances were culled this frame: on the GPU (its culled instances' indirect arguments, and
/// the runs that may show), or on the CPU (each run's instances in its `out`).
#[derive(Clone, Copy)]
enum Culled<'a> {
    Gpu(&'a cull::Cull, &'a wgpu::Buffer, &'a [bool]),
    Cpu(&'a cull::CpuCull, &'a [std::ops::Range<u32>]),
}

/// The scene projection's near plane. Near is retail's 0.1 (FUN_100146e0): the eye keeps only 0.17 off the
/// floor, and a deeper near plane cut into slopes beside it.
pub const NEAR: f32 = 0.1;
/// A sub-area draw's texture from this up is the zone's slot (texture - ZONE_TEXTURE).
const ZONE_TEXTURE: usize = 1 << 20;
/// Far is retail's 65535 (camera +0x2e0, FUN_10015490). The draw distance is a cull, not this plane, and a ship has no
/// distance test at all (its +0x8c stays 1.0): Selbina's ferry sails 1,975 units out from its berth.
pub const FAR: f32 = 65535.0;

#[derive(Clone, Copy, Default)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov_y: f32,
    /// Ours: the upscaler's sub-pixel jitter, as an NDC offset (zero when it is off).
    pub jitter: glam::Vec2,
}

impl Camera {
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        self.proj(aspect) * self.view()
    }

    pub fn view(&self) -> Mat4 {
        glam::camera::rh::view::look_at_mat4(self.eye, self.target, self.up)
    }

    pub fn proj(&self, aspect: f32) -> Mat4 {
        let mut m = glam::camera::rh::proj::directx::perspective(self.fov_y, aspect, NEAR, FAR);
        // clip.w = -z view, so the NDC offset goes into the z column negated.
        m.z_axis.x -= self.jitter.x;
        m.z_axis.y -= self.jitter.y;
        m
    }

    /// The camera without the upscaler's jitter (motion vectors and the UI's projections).
    pub fn steady(&self) -> Camera {
        Camera { jitter: glam::Vec2::ZERO, ..*self }
    }
}

pub struct ZoneRenderer {
    /// The point-light table the scenery reads, and its keys by slot.
    pub lights: wgpu::Buffer,
    pub light_keys: Vec<u32>,
    scenery: [[wgpu::RenderPipeline; 3]; 4],
    /// Modes 2 / 3 (the blended classes) for furniture: depth writes on, no bias (batch 7 item 23).
    scenery_furn: [[wgpu::RenderPipeline; 3]; 2],
    scenery_bump: [wgpu::RenderPipeline; 3],
    /// The scenery as lines by cull, where the device draws lines (a mod's wireframe switch).
    scenery_wire: Option<[wgpu::RenderPipeline; 3]>,
    pub wireframe: bool,
    actor_pipeline: wgpu::RenderPipeline,
    sky_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    /// Layout mode's overlay lines (set_lines): the buffer and its capacity in vertices, and what it holds.
    line_buf: Option<(wgpu::Buffer, usize)>,
    lines: Vec<LineVertex>,
    /// The Lua mods' world shapes (set_world_shapes): line and triangle lists tested against the scene's depth.
    world_pipelines: [wgpu::RenderPipeline; 2],
    world_bufs: [Option<(wgpu::Buffer, usize)>; 2],
    world_shapes: [Vec<LineVertex>; 2],
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    globals: wgpu::BindGroup,
    textures: Vec<wgpu::BindGroup>,
    instances: wgpu::Buffer,
    /// The animated meshes' sway (config 0011, render/sway.rs), run before the culling.
    sway: Option<sway::Sway>,
    /// Config 0017: the bumped draws' normal maps, the bumped pipelines, and the lighting mode (on: one eased light
    /// and vertex fog; off: two lights and table fog).
    bump_groups: Vec<wgpu::BindGroup>,
    pub bump_mode: bool,
    /// Enhanced Graphics' Lighting (ours): false Retail (the scenery's point lights per vertex, hard cut at the range),
    /// true Enhanced (per pixel, soft edge; not retail).
    pub smooth_lights: bool,
    /// Settings' Material Maps (ours, material.rs): textures' normal / roughness / metal maps light the scenery and
    /// actors.
    pub material_maps: bool,
    /// Enhanced Graphics' PS2 Accuracy: the gear shine as the PS2 draws it (zone.wgsl gear_shine).
    pub ps2_accuracy: bool,
    /// PS2 Accuracy's disintegrate (render/disint.rs), and zone.wgsl for its pipelines.
    disint: disint::Disint,
    zone_shader: wgpu::ShaderModule,
    /// Their strength: the normal maps' tilt and the relief they put on the baked light (1 = as generated).
    pub material_strength: f32,
    /// Windowed mode's light boost (light_boost; zero = off).
    pub light_boost: [f32; 4],
    /// The zone's scenery culled on the GPU (render/cull.rs) when the device draws indirectly, and its passes.
    cull: Option<cull::Cull>,
    /// Culled on the CPU where the GPU's can't run (render/cull.rs CpuCull).
    cpu_cull: Option<cull::CpuCull>,
    /// The GPU culling's group 3 layout and passes (None where it can't run, cull::on_gpu).
    cull_gpu: Option<(wgpu::BindGroupLayout, [wgpu::ComputePipeline; 2])>,
    /// Ours (Enhanced Graphics' Lighting): each zone instance's light slots and world sphere, the light slots
    /// written over them now (instance -> slots), and lamps waiting for the streamed geometry (set_lamps).
    inst_lights: Vec<[u32; 4]>,
    spheres: Vec<[f32; 4]>,
    lamp_patch: HashMap<u32, [u32; 4]>,
    lamps_wanted: Option<Vec<(Vec3, u32)>>,
    /// The lamps last applied (a sub-area loading after them takes them too).
    lamps_last: Vec<(Vec3, u32)>,
    /// The zone's instances' placements and camera lists (ZoneGeometry), and the list in force (MZB offset, 0 none).
    inst_placement: Vec<u32>,
    camera_lists: HashMap<u32, Vec<u32>>,
    list_base: u32,
    /// The point-light slot leak replayed per frame (render/leak.rs), when a scenery placement has a 'c' ref.
    leak: Option<leak::LeakState>,
    /// The list in force and, beyond retail's draw distance, the reach past which unlisted placements draw (ours).
    camera_list: (u32, Option<f32>),
    /// Per placement its variant group and whether it is the group's simplest mesh (ZoneScene::variant_groups).
    variants: Vec<Option<(u32, bool)>>,
    /// All scenery in one vertex and one index buffer, uploaded once; draws keep the file order.
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    draws: Vec<Draw>,
    skin_pipeline: wgpu::RenderPipeline,
    shine_pipeline: wgpu::RenderPipeline,
    shine_buf: wgpu::Buffer,
    shine_wrap_layout: wgpu::BindGroupLayout,
    refract_pipeline: wgpu::RenderPipeline,
    /// Actor ground shadows (render/shadow.rs): the zone layouts they draw with, the silhouette pass and its layout,
    /// and their state (made at the first shadow).
    globals_layout: wgpu::BindGroupLayout,
    sil_layout: wgpu::BindGroupLayout,
    sil_pipeline: wgpu::RenderPipeline,
    shadows: Option<shadow::Shadows>,
    /// World sun shadows (render/worldshadow.rs; prepare_world_shadow): their depth pipelines, their maps and cache,
    /// the bindings in their place while they are off, and the globals with those (the depth pass's: its map can't
    /// be bound while drawn into; `globals` is these too while they are off).
    world_depth: [wgpu::RenderPipeline; 2],
    world_shadow: Option<worldshadow::WorldShadow>,
    /// Dynamic shadows: the characters' depth pipeline (their map's and the lamps'), and whether the characters cast into
    /// their map (the client clears it with config 0x3a's shadows off; the scenery's cascades still draw).
    char_depth: wgpu::RenderPipeline,
    /// The near map's square erased from the characters' map.
    char_erase: wgpu::RenderPipeline,
    pub char_shadows: bool,
    /// Our own character's (and mount's) centre and radius this frame, for its near map (worldshadow::focus).
    pub near_focus: Option<(Vec3, f32)>,
    world_off: worldshadow::Off,
    /// Indirect Light (render/probes.rs; update_probes): the probes the frame's globals hold, and an unlit set for
    /// portraits and mirrored actors.
    probes: probes::Probes,
    probes_off: probes::Probes,
    globals_plain: wgpu::BindGroup,
    /// The scenery's culling data and instances as built, from which the world shadows' own CPU culling is made at
    /// their first use (shadow_cull; dropped with them).
    shadow_src: Option<(std::sync::Arc<cull::CullData>, std::sync::Arc<Vec<Instance>>)>,
    shadow_cull: std::sync::OnceLock<Option<cull::CpuCull>>,
    /// The camera list's mask in force (set_camera_list), for the world shadows' culling made after it.
    list_mask: Option<(Vec<bool>, Vec<bool>, f32)>,
    /// Ambient occlusion on the scenery (render/ssao.rs; prepare_ssao).
    ssao: Option<ssao::Ssao>,
    /// Grass (ours, render/grass.rs; prepare_grass).
    grass: Option<grass::Grass>,
    /// Water reflections (ours, render/reflect.rs): the zone's water faces, and the pass while the option is on.
    water: std::sync::Arc<reflect::WaterSurface>,
    levels: std::sync::Arc<Vec<reflect::Level>>,
    shore: std::sync::Arc<shore::Shore>,
    reflections: Option<reflect::Reflections>,
    /// The rain on the water this frame for Water's rain rings (render/rain.rs Wetness `fall`, `clock`).
    pub water_rain: [f32; 2],
    /// Lamp shadows (render/lampshadow.rs; prepare_lamp_shadows), and their uniform in place while they are off.
    pub lamp_shadow: Option<lampshadow::LampShadows>,
    /// zone-shot's lamps for the volumetric fog's halos (FFXI_VOLUMETRIC_FOG; the client keeps its own, client/lamps.rs).
    pub halo_sources: Vec<volfog::Source>,
    lamp_off: wgpu::Buffer,
    /// '#' placements' sampler (globals binding 10).
    clamp_sampler: wgpu::Sampler,
    /// The Dynamic shadows' level from the Vana'diel clock (worldshadow::twilight; 0 at the sun / moon change).
    pub shadow_level: f32,
    /// Whether the zone's light is the moon now (worldshadow::night, from the Vana'diel clock).
    pub night: bool,
    /// Enhanced Graphics' Night Shadows (config `night_shadows`): 0 As Day, 1 Moonlit (the moon's shadows fainter and
    /// filled by lamplight; worldshadow::night_share, zone.wgsl lamp_fill).
    pub night_shadows: u32,
    /// Indoors, the light the characters' map falls from: our character's, eased as retail's silhouette's
    /// (step_room_light).
    room_light: Option<worldshadow::RoomCaster>,
    /// Indoors, every other character's own room light by actor id (step_room_casters): each casts along it, sheared
    /// into the map (set_room_shear).
    room_casters: HashMap<u32, worldshadow::RoomCaster>,
    /// Indirect Light's daylight from the Vana'diel clock (probes::daylight; 0 by night).
    pub daylight: f32,
    refract_buf: wgpu::Buffer,
    refract_group: wgpu::BindGroup,
    /// The refraction pass's scene copy (DAT_10456e6c: scene size, one per frame per refracting actor).
    refract_copy: Option<(wgpu::Texture, wgpu::BindGroup)>,
    skin_solid_pipeline: wgpu::RenderPipeline,
    faded_pipeline: wgpu::RenderPipeline,
    /// Zeroes the offscreen target inside a faded actor's scissor rect before it is drawn there.
    faded_clear_pipeline: wgpu::RenderPipeline,
    /// The faded actors' fade alpha per slot (refr.a.z), and the offscreen target (FUN_1001d240's helper target, scene
    /// size) set by prepare_faded; without one render blends faded actors triangle by triangle.
    faded_buf: wgpu::Buffer,
    faded_group: wgpu::BindGroup,
    faded_rt: Option<(wgpu::Texture, wgpu::TextureView, wgpu::BindGroup)>,
    /// The blur effect's copy texture and passes (between a blur actor's offscreen pass and its composite).
    blurfx: blurfx::BlurFx,
    color_format: wgpu::TextureFormat,
    /// Shine images by (effect file, IMG node).
    shine_tex: HashMap<(u32, usize), wgpu::BindGroup>,
    pose_layout: wgpu::BindGroupLayout,
    /// The gear shine (zone.wgsl gear_shine): its group layout and sampler, a black stand-in image, DAT 0's
    /// `cubemap spec` once the effects have it (set_spec_cube), and the group of actors without an `evev` image.
    gear_shine_layout: wgpu::BindGroupLayout,
    gear_sampler: wgpu::Sampler,
    gear_black: wgpu::TextureView,
    gear_cube: Option<wgpu::TextureView>,
    /// The cube was looked for (want_spec_cube): once per renderer, found or not.
    gear_cube_tried: bool,
    gear_default: wgpu::BindGroup,
    /// This frame's pose regions (256-byte aligned), and the buffer they go up in with its bind group.
    poses: Vec<[f32; 4]>,
    pose_gpu: Option<(wgpu::Buffer, wgpu::BindGroup, u64)>,
    pose_frame: u64,
    /// This frame's poses have gone up (upload_poses): a row written after it would never reach the GPU.
    poses_up: bool,
    /// Motions evaluated on the GPU into the pose regions (render/anim.rs).
    anim: anim::GpuAnim,
    /// The actors' cloth, stepped on the GPU after the bones (render/cloth.rs).
    cloth: cloth::ClothGpu,
    /// Skinned models on the GPU by model address (the Arc keeps it).
    models: HashMap<usize, (std::sync::Arc<crate::dat::character::Character>, ActorGpu)>,
    /// Models going up piece by piece, oldest first, and the magenta slot-0 texture of actors.
    builds: Vec<(usize, Build)>,
    magenta: wgpu::BindGroup,
    /// A streamed zone (the world's): mips wait for the frame budget, textures and geometry still to go up
    /// (geometry by byte offset), the last mip job of its textures, and (bytes before, RGBA bytes, count) for the log.
    budgeted: bool,
    /// Faded actors are composited later, by render_faded_after (the world: after the effects, as retail's sorted
    /// transparent list puts them over what is behind them); others draw them at the end of render.
    pub defer_faded: bool,
    /// The upscaler's actor motion (render/upscale): this frame's target and matrices, last frame's poses (with
    /// the groups over them and over this frame's), and the pose frame they were copied in.
    pub motion_target: Option<upscale::MotionTarget>,
    motion_layout: wgpu::BindGroupLayout,
    motion_pipeline: wgpu::RenderPipeline,
    motion_scenery_pipeline: wgpu::RenderPipeline,
    motion_prev: Option<MotionPrev>,
    motion_copied: std::cell::Cell<u64>,
    /// The part clock until which a door or lift part moves, and last frame's clock and voyage matrix (the moving
    /// scenery's motion).
    parts_busy: f32,
    motion_last: std::cell::Cell<(f32, Mat4)>,
    /// The upscaler's colour snapshots (render/upscale): the scene texture, then the copies taken after the opaque
    /// scenery and after the blended scenery (and, by the world, before the effects).
    pub snaps: Option<(wgpu::Texture, [wgpu::Texture; 3])>,
    /// The shine slots render used, for render_faded_after's.
    faded_slot: std::cell::Cell<u64>,
    pending: std::collections::VecDeque<(usize, crate::dat::zone::Texture, Option<upload::TexUp>)>,
    bump_pending: std::collections::VecDeque<(usize, crate::dat::zone::Texture, Option<upload::TexUp>)>,
    geo_pending: Option<(std::sync::Arc<ZoneGeometry>, u64)>,
    mips_seq: u64,
    tex_bytes: (u64, u64, usize),
    /// The target is not sRGB, so the shader applies gamma itself.
    encode_gamma: bool,
    /// The sky's clouds (render/clouds.rs): made at the first frame they show, and their state this frame.
    clouds: Option<clouds::Clouds>,
    /// The scene's height in pixels (the cloud shadows' far blur: cloud_shadow.wgsl cloud_lod); 0 = unknown (taken as
    /// 540, which only blurs larger screens more than they need).
    pub view_height: u32,
    cloud_sky: clouds::Sky,
    pub fog_color: [f32; 3],
    /// Clear the colour target to the fog colour first (off to draw over something, e.g. the lobby art).
    pub clear_color: bool,
    /// Retail D3D8 lighting from the zone's weather keys; None keeps the placeholder shading.
    pub lighting: Option<crate::dat::weather::Lighting>,
    /// The sun's direction the characters' map is held at (char_light): it follows the sun in steps of
    /// worldshadow::CHAR_TURN, not every frame.
    char_sun: std::cell::Cell<Option<Vec3>>,
    /// The point the characters' map is centred and turns about (char_shadow_light, worldshadow::pivot).
    char_pivot: std::cell::Cell<Option<Vec3>>,
    /// Posed actor points read back (footsteps).
    pub points: points::Points,
    /// The actors' occlusion test (FUN_1006c280), for the target keys.
    pub occl: occlusion::Occlusion,
    /// The loaded sub-area (an interior), drawn after the zone's scenery.
    sub: Option<SubGeometry>,
    /// Mog House furniture (client/furniture.rs): a geometry per model file, its textures after `furn_base`, and each
    /// file's instances as written (move_furniture).
    furniture: Vec<SubGeometry>,
    furn_base: Option<usize>,
    furn_inst: Vec<Vec<Instance>>,
    /// Ship model actors (client/ships.rs) by entity.
    model_actors: HashMap<u32, ModelGeo>,
    /// Zone instances standing in for a sub-area (instance, link, as built), the link hidden now, and how many of
    /// `light_keys` are the zone's.
    links: Vec<(u32, u32, Instance)>,
    hidden: u32,
    /// Layout mode's top-down view hides the link-999 placements (show_link999).
    link999_off: bool,
    zone_keys: usize,
    /// Area 4ccs by slot - 1, how many are the zone's, and each slot's lighting for this frame (set_area_lights).
    area_keys: Vec<u32>,
    zone_areas: usize,
    area_lights: Vec<Option<crate::dat::weather::Lighting>>,
    areas: wgpu::Buffer,
    /// The sway deltas (globals binding 4), and each portrait's uniforms and globals (render_portrait).
    deltas_gpu: wgpu::Buffer,
    portrait_globals: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    /// The mirrored characters' uniforms, one per reflecting plane a frame (render/reflect.rs).
    mirror_globals: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    /// Door parts: slots by door id, their base matrices, their animations (CPU copy of the GPU table) and the tick
    /// they run against.
    pub door_parts: HashMap<u32, Vec<u32>>,
    pub door_bases: HashMap<u32, Vec<glam::Mat4>>,
    parts: Vec<PartGpu>,
    parts_gpu: wgpu::Buffer,
    pub now: f32,
    /// FUN_10178b30's V for the world slot (zone +0x38e1c).
    pub voyage: Mat4,
    /// A Lua mod's scene background colour and ambient light in place of the zone's (gamma-space RGB).
    pub mod_clear: Option<[f32; 3]>,
    pub mod_ambient: Option<[f32; 3]>,
    /// The scenery's draw distance D and Clipping factor K (dat/weather.rs clipping); D 0 draws at any distance.
    pub clip: [f32; 2],
    /// Enhanced Graphics' Model Detail (render/cull.rs); Detail::RETAIL is retail's pick.
    pub detail: cull::Detail,
    /// Retail's D whatever the Draw Distance setting: where the camera list's reach ends (set_camera_list).
    pub retail_reach: f32,
    /// The characters' draw distance (ours, Character Distance; clip's D unless set apart): 0 draws them at any
    /// distance.
    pub actor_clip: f32,
}

/// A sub-area's scenery (FUN_101787c0 loads it into zone slot 1): its buffers and draws, its textures in the
/// slots after the zone's; drawn once all of it is on the GPU.
struct SubGeometry {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    /// Culled as the zone's scenery is (render/cull.rs).
    cull: Option<cull::Cull>,
    /// Culled on the CPU where the GPU's can't run (render/cull.rs CpuCull).
    cpu_cull: Option<cull::CpuCull>,
    /// The world shadows' culling, as the zone's (ZoneRenderer::shadow_src).
    shadow_src: Option<(std::sync::Arc<cull::CullData>, std::sync::Arc<Vec<Instance>>)>,
    shadow_cull: std::sync::OnceLock<Option<cull::CpuCull>>,
    draws: Vec<Draw>,
    tex_base: usize,
    link: u32,
    shown: bool,
    /// Ours (Enhanced Graphics' Lighting, a sub-area only): each instance's light slots and world sphere, and the lamp slots
    /// written over them now.
    inst_lights: Vec<[u32; 4]>,
    spheres: Vec<[f32; 4]>,
    lamp_patch: HashMap<u32, [u32; 4]>,
}

/// A ship's model (FUN_100c4c20 -> FUN_101844c0, drawn as furniture is): its buffers, one instance that moves with
/// the actor, and its textures (slot 0 white), since the shared list is cut back by sub-areas and furniture; drawn
/// once they and their mips are up and while the actor shows.
struct ModelGeo {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    draws: Vec<Draw>,
    inst: Instance,
    textures: Vec<wgpu::BindGroup>,
    pending: std::collections::VecDeque<(usize, crate::dat::zone::Texture, Option<upload::TexUp>)>,
    mips: u64,
    up: bool,
    shown: bool,
}

/// Anisotropic filtering for scenery, actor and creator samplers (config `anisotropy`, 1 = off).
pub static ANISOTROPY: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(16);

/// A bind group kept until one of the resources it binds changes (they were made afresh every frame).
pub struct BindCache<K>(std::sync::Mutex<Option<(K, wgpu::BindGroup)>>);

impl<K> Default for BindCache<K> {
    fn default() -> Self {
        Self(Default::default())
    }
}

impl<K> BindCache<K> {
    /// Lets go of the kept group and what it binds (a pass turned off or its targets remade).
    pub fn clear(&self) {
        if let Ok(mut c) = self.0.lock() {
            *c = None;
        }
    }
}

impl<K: PartialEq> BindCache<K> {
    pub fn get(&self, key: K, make: impl FnOnce() -> wgpu::BindGroup) -> wgpu::BindGroup {
        let Ok(mut c) = self.0.lock() else { return make() };
        match &*c {
            Some((k, g)) if *k == key => g.clone(),
            _ => {
                let g = make();
                *c = Some((key, g.clone()));
                g
            }
        }
    }
}

/// Config-tool 0000 (MIP mapping: D3DTSS_MIPFILTER LINEAR, else NONE = level 0 only) and 0018 = 2 (textures
/// uploaded uncompressed); read when samplers and textures are made, so at the next zone load.
pub static MIPMAPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static UNCOMPRESSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Whether the device samples BC textures.
static BC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The textures' LOD bias while the world draws below the window's size for an upscaler (AMD's FSR 3.1 notes:
/// log2(render / display) - 1), else 0; set each frame, read by the scenery, actor and effect shaders.
static LOD_BIAS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn set_lod_bias(b: f32) {
    LOD_BIAS.store(b.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub fn lod_bias() -> f32 {
    f32::from_bits(LOD_BIAS.load(std::sync::atomic::Ordering::Relaxed))
}

/// Config-tool 0018 = 2; with the device's BC support, whether loaders decode DXT to RGBA up front.
pub fn set_uncompressed(on: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    UNCOMPRESSED.store(on, Relaxed);
    crate::dat::zone::EAGER_RGBA.store(on || !BC.load(Relaxed) || old_textures(), Relaxed);
}

pub fn uncompressed() -> bool {
    UNCOMPRESSED.load(std::sync::atomic::Ordering::Relaxed)
}
/// Config-tool 0040 = 0 (Graphics Stabilization Off, the default): the shine pass wraps its coordinates (D3DRS_WRAP0 = 7).
pub static SHINE_WRAP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// Config-tool 0019 = 0 (2-D Mapping Compressed): the palettized map images go through DXT3 at load (client/map.rs).
pub static MAP_COMPRESSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// FFXI_TEX_OLD=1: the old upload (RGBA level 0 only, bilinear), for before / after shots.
fn old_textures() -> bool {
    static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OLD.get_or_init(|| std::env::var_os("FFXI_TEX_OLD").is_some())
}

/// Trilinear sampler with the configured anisotropy, repeating (scenery, actors, the creator).
pub fn mip_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    if old_textures() {
        return device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
    }
    device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        lod_max_clamp: if MIPMAPS.load(std::sync::atomic::Ordering::Relaxed) { 32.0 } else { 0.0 },
        anisotropy_clamp: ANISOTROPY.load(std::sync::atomic::Ordering::Relaxed).clamp(1, 16),
        ..Default::default()
    })
}

/// mip_sampler with ADDRESSU / ADDRESSV CLAMP ('#' placements).
pub fn clamp_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    let clamp = wgpu::AddressMode::ClampToEdge;
    if old_textures() {
        return device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: clamp,
            address_mode_v: clamp,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
    }
    device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: clamp,
        address_mode_v: clamp,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        lod_max_clamp: if MIPMAPS.load(std::sync::atomic::Ordering::Relaxed) { 32.0 } else { 0.0 },
        anisotropy_clamp: ANISOTROPY.load(std::sync::atomic::Ordering::Relaxed).clamp(1, 16),
        ..Default::default()
    })
}

/// Bytes of texture memory uploaded so far (the F12 overlay and zone logs).
pub static TEXTURE_BYTES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Bytes given to Queue::write_buffer (Put), read and cleared once a frame for the F12 overlay: what crosses to the
/// GPU every frame, the limit behind a narrow eGPU link.
pub static WRITTEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Queue::write_buffer, counted in WRITTEN.
pub trait Put {
    fn put(&self, buffer: &wgpu::Buffer, offset: u64, data: &[u8]);
}

impl Put for wgpu::Queue {
    fn put(&self, buffer: &wgpu::Buffer, offset: u64, data: &[u8]) {
        WRITTEN.fetch_add(data.len() as u64, std::sync::atomic::Ordering::Relaxed);
        self.write_buffer(buffer, offset, data);
    }
}

/// A texture with its full mip chain; see upload_texture_seq.
pub fn upload_texture(gpu: &Gpu, t: &crate::dat::zone::Texture, srgb: bool) -> wgpu::TextureView {
    upload_texture_seq(gpu, t, srgb).0
}

/// Level 0 goes up as stored: the file's DXT1 / DXT3 blocks as BC1 / BC2 when the device samples them (both
/// sides a multiple of 4), else RGBA. The lower levels are made on the GPU (render/mipgen.rs); returns the view
/// and the mip job to wait for.
pub fn upload_texture_seq(gpu: &Gpu, t: &crate::dat::zone::Texture, srgb: bool) -> (wgpu::TextureView, u64) {
    use wgpu::TextureFormat as F;
    let (w, h) = (t.width, t.height);
    let pick = |s: F, u: F| if srgb { s } else { u };
    let desc = |format, levels| wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    };
    if old_textures() {
        TEXTURE_BYTES.fetch_add(t.rgba().len() as u64, std::sync::atomic::Ordering::Relaxed);
        let texture = gpu.device.create_texture_with_data(
            &gpu.queue,
            &desc(pick(F::Rgba8UnormSrgb, F::Rgba8Unorm), 1),
            wgpu::util::TextureDataOrder::LayerMajor,
            t.rgba(),
        );
        return (texture.create_view(&Default::default()), 0);
    }
    let mut up = upload::TexUp::new(gpu, t, srgb);
    let seq = up.step(gpu, t, true).unwrap_or(0);
    (up.texture.create_view(&Default::default()), seq)
}

fn texture_bind_group(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    w: u32,
    h: u32,
    rgba: &[u8],
) -> wgpu::BindGroup {
    let view = upload_texture(gpu, &crate::dat::zone::Texture::new(String::new(), 0, w, h, rgba.to_vec()), true);
    view_bind_group(gpu, layout, sampler, &view)
}

fn view_bind_group(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    material_bind_group(gpu, layout, sampler, view, None)
}

fn material_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// A texture's group with its material maps (material.rs; uploaded once per map, by its TexUp when streamed), or the
/// flat ones (no maps, or a GPU without BC).
fn material_bind_group(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    view: &wgpu::TextureView,
    material: Option<&crate::material::Material>,
) -> wgpu::BindGroup {
    let own = material
        .filter(|_| crate::material::gpu_supported())
        .map(|m| m.gpu.get_or_init(|| upload_material(gpu, m)).clone());
    let (normal, rm) = match &own {
        Some((n, r)) => (n, r),
        None => {
            let f = flat_material(gpu);
            (&f.0, &f.1)
        }
    };
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(normal) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(rm) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(view) },
        ],
    })
}

fn flat_material(gpu: &Gpu) -> &(wgpu::TextureView, wgpu::TextureView) {
    gpu.pipes.flat_material.get_or_init(|| {
        let one = |rg: [u8; 2]| {
            let t = gpu.device.create_texture_with_data(
                &gpu.queue,
                &wgpu::TextureDescriptor {
                    label: Some("flat material"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rg8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &rg,
            );
            t.create_view(&Default::default())
        };
        (one([128, 128]), one([255, 0]))
    })
}

/// The two BC5 chains as they are stored.
fn upload_material(gpu: &Gpu, m: &crate::material::Material) -> (wgpu::TextureView, wgpu::TextureView) {
    let one = |data: &[u8]| {
        let t = gpu.device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("material"),
                size: wgpu::Extent3d { width: m.width, height: m.height, depth_or_array_layers: 1 },
                mip_level_count: m.levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Bc5RgUnorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            data,
        );
        TEXTURE_BYTES.fetch_add(data.len() as u64, std::sync::atomic::Ordering::Relaxed);
        t.create_view(&Default::default())
    };
    (one(&m.normal), one(&m.rough_metal))
}

/// Which shadow depth pass draw_actor_depth draws.
#[derive(Clone, Copy)]
enum Depth {
    /// The characters' map's.
    Sun,
    /// A lamp slot's: its casters (ActorGpu::lamp_mask).
    Lamp(usize),
}

/// A character's GPU side: its textures, and either a vertex buffer re-filled with a CPU-posed mesh
/// (update_actor) or a static skinned mesh posed on the GPU from its bones (new_skinned / pose_actor).
/// Clones share the GPU resources (skinned actors of one model share one copy).
#[derive(Clone)]
pub struct ActorGpu {
    textures: Vec<wgpu::BindGroup>,
    slot: HashMap<String, usize>,
    vertices: Option<(wgpu::Buffer, usize)>,
    draws: Vec<(usize, std::ops::Range<u32>, u8)>,
    instance: wgpu::Buffer,
    /// `wepN` meshes not drawn (bit N; scheduler ops 0x75 / 0xa3, MODLOG "Weapon meshes hidden and shown").
    pub hidden_weps: u16,
    /// The shine overlay this frame (skinned actors).
    pub shine: Option<Shine>,
    /// The refraction pass this frame (skinned actors; drawn by render_refraction, not render).
    pub refract: Option<Refract>,
    skin: Option<Skinned>,
    /// Model colour alpha, 1 = opaque (actor fades); goes into the vertex alpha.
    pub alpha: f32,
    /// render left it for the faded composite (`defer_faded`): render_faded_after draws it.
    faded_pending: std::cell::Cell<bool>,
    /// Retail's no-shadow latch (+0x12c bits 10 / 11): no real shadow either.
    pub shadow_off: bool,
    /// Model colour RGB, 1 = 0x80 (scheduler op 0x29): the material colour of the lit terms.
    pub tint: [f32; 3],
    /// Target flash (client/flash.rs): ambient lerp toward 220 / 255 and fog colour scale.
    pub flash: [f32; 2],
    /// The floor's four point lights (table slot + 1, 0 none): FUN_100c94a0 picks the strongest.
    pub lights: [u8; 4],
    /// The area 4cc it stands in (vtable +0x188, the floor's +0xb0): its environment lights it (0 = the zone's).
    pub area: u32,
    /// Model +0xa8 != 0 (event op 0x59 7 / 8, scheduler op 0xc1): lit by the scenery's lights, not the actors'.
    pub bg_lit: bool,
    /// The blur effect this frame (the model's kind 0x5e chunk while config 0xc8 is on): drawn through the offscreen
    /// target whatever its alpha, with its halo (render/blurfx.rs), and lit by the fixed ambient 0x707070
    /// (FUN_100cb4e0; the floor's point lights are the caller's to drop).
    pub blur: Option<blurfx::BlurDraw>,
    /// Cloth particles written from the CPU (only cloth-shot does: the game's step on the GPU, render/cloth.rs), two
    /// vec4s each in model space: position (w 1 = set) and normal (w 1 = set), in SkinMesh's order; missing ones
    /// draw skinned.
    pub cloth: Vec<[f32; 4]>,
    /// Its cloth's particle state on the GPU (render/cloth.rs), one per actor: a clone starts without.
    cloth_state: cloth::ClothState,
    /// The last mip job of its textures; drawn once the GPU has it.
    mips: u64,
    /// Where pose_actor last placed it (world), for the faded actors' back-to-front order.
    origin: Vec3,
    /// Its box's screen rect this frame (NDC x0, y0, x1, y1; FUN_100c63d0's), so a faded actor's passes cover only
    /// it; none: the whole screen.
    pub screen: Option<[f32; 4]>,
    /// The lamp shadow slots it casts in this frame (bit per slot; render/lampshadow.rs).
    pub lamp_mask: u16,
    /// Stands for what it was posed from this frame: the same from one frame to the next while nothing moved (a lamp
    /// shadow's map is then kept).
    pub pose_key: u64,
    /// Our own character or its mount: drawn into the near shadow map where there is one (render/worldshadow.rs).
    pub near_caster: bool,
    /// The gear shine's sphere-map image (Character::env), and its group with the highlight cube (gear_group).
    env: Option<wgpu::TextureView>,
    env_group: std::sync::Arc<std::sync::OnceLock<wgpu::BindGroup>>,
    /// PS2 Accuracy's disintegrate while it lasts (render/disint.rs).
    dis: Option<disint::State>,
}

impl ActorGpu {
    /// Drawn into the characters' shadow depth maps this frame (its mips in, opaque enough, skinned, no refraction, no
    /// no-shadow latch); `done` the mips finished. The others keep retail's shadow.
    pub fn casts_shadow(&self, done: u64) -> bool {
        self.mips <= done && self.refract.is_none() && self.alpha >= 0.5 && !self.shadow_off && self.skin.is_some()
    }

    /// True once all mip chains queued for this actor's textures have been recorded.
    pub fn mips_ready(&self, done: u64) -> bool {
        self.mips <= done
    }

    /// Its key among the effects' sorted elements: the view depth of its origin, clamped as theirs.
    pub fn sort_key(&self, view: &Mat4) -> f32 {
        (-view.transform_point3(self.origin).z).clamp(0.0, 512.0)
    }
}

/// Budgeted texture upload state for a CPU-skinned `ActorGpu` (SelectScene streaming).
pub struct ActorUpload {
    actor: ActorGpu,
    tex: usize,
    cur: Option<upload::TexUp>,
}

impl ActorUpload {
    pub fn finish(self) -> ActorGpu {
        self.actor
    }
}

/// The gear shine's group 3: the sphere-map image, the highlight cube and their sampler.
fn gear_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    env: &wgpu::TextureView,
    cube: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("gear shine"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 24, resource: wgpu::BindingResource::TextureView(env) },
            wgpu::BindGroupEntry { binding: 25, resource: wgpu::BindingResource::TextureView(cube) },
            wgpu::BindGroupEntry { binding: 26, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

/// A 1 x 1 sRGB texel as a 2D view (`layers` 1) or a cube (6).
fn solid_view(gpu: &Gpu, layers: u32, rgba: [u8; 4]) -> wgpu::TextureView {
    let data: Vec<u8> = (0..layers).flat_map(|_| rgba).collect();
    let tex = gpu.device.create_texture_with_data(
        &gpu.queue,
        &wgpu::TextureDescriptor {
            label: Some("gear shine stand-in"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: layers },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &data,
    );
    let dimension = if layers == 6 { wgpu::TextureViewDimension::Cube } else { wgpu::TextureViewDimension::D2 };
    tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(dimension), ..Default::default() })
}

/// The six faces of the gear highlight's cube from DAT 0's `cubemap spec` image (FUN_10039e50): every face rgb 0 with
/// alpha 0x80 (0x80000000; our alpha doubled as the images', 255), the image in face 5 (-Z). Level 0 only: the stage
/// samples no mips.
pub fn spec_cube_faces(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let face = (w * h * 4) as usize;
    let mut out = Vec::with_capacity(face * 6);
    for _ in 0..5 {
        out.extend((0..w * h).flat_map(|_| [0u8, 0, 0, 255]));
    }
    out.extend_from_slice(&rgba[..face.min(rgba.len())]);
    out.resize(face * 6, 0);
    out
}

/// A material's shine for the shader (FUN_1002dc10): bits 0..1 the pass (0 none, 1 the light's highlight from
/// `cubemap spec`, 2 the sphere map from the actor's `evev` image), bits 2..9 TFACTOR's alpha. The sphere map needs the
/// image; without it a material asking for one falls to the highlight test.
pub fn shine_code(s: &crate::dat::character::Shine, env: bool) -> u32 {
    let kind = if s.sphere && env {
        2
    } else if s.highlight {
        1
    } else {
        return 0;
    };
    kind | (s.tf_alpha() as u32) << 2
}

/// Bind-pose corners with up to two weighted influences, skinned in vs_skinned.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SkinVertex {
    p0: [f32; 3],
    n0: [f32; 3],
    p1: [f32; 3],
    n1: [f32; 3],
    bones: [u32; 2],
    w: [f32; 2],
    uv: [f32; 2],
    /// The material's light factor, and its cloth flag (bit 0) with its shine (bits 1.., [`shine_code`]) as an integer.
    mat: [f32; 2],
    /// A cloth particle's position vec4 in the pose region (0 none; the normal follows); bit 31: a free particle,
    /// placed by the simulation rather than the skin.
    cloth: u32,
}

/// Cloth particles a pose region holds after the bones (two vec4s each).
pub const MAX_CLOTH: usize = 1024;
/// SkinVertex.cloth's free-particle bit.
const CLOTH_FREE: u32 = 1 << 31;

/// A draw group that is no `wepN` mesh.
const NO_WEP: u8 = 0xff;

/// The actor shine overlay (scheduler ops 0x40..0x47): an effect image by (file, node), its U / V scroll and the
/// TFACTOR colour (RGBA, 0..1).
#[derive(Clone, Copy, Debug)]
pub struct Shine {
    pub key: (u32, usize),
    pub u: f32,
    pub v: f32,
    pub tf: [f32; 4],
}

/// The actor refraction pass (scheduler ops 0x48 / 0x49): the level L (+0x744) and the TFACTOR alpha r = ((0x80 -
/// model colour alpha) & 0xff) / 255 (FUN_100d6d30).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refract {
    pub level: f32,
    pub r: f32,
}

impl Refract {
    /// FUN_100d6d30's TFACTOR alpha from the model colour alpha byte: (0x80 - a) & 0xff, over 255 (0 for an opaque model).
    pub fn tf_alpha(colour_alpha: u32) -> f32 {
        (0x80u32.wrapping_sub(colour_alpha) & 0xff) as f32 / 255.0
    }
}

/// Shined actors drawn a frame at most, and the stride of their parameters in the shine uniform buffer.
const SHINE_SLOTS: usize = 64;
const SHINE_STRIDE: u64 = 256;

/// A model's skinned bind-pose corners grouped by texture name, built on the loader thread (Character::skin).
pub struct SkinMesh {
    verts: Vec<SkinVertex>,
    /// Texture, vertices, and N of a `wepN` part (NO_WEP otherwise).
    groups: Vec<(String, std::ops::Range<u32>, u8)>,
    bones: usize,
    /// Cloth particles numbered (SkinVertex.cloth).
    cloth: usize,
    /// Those particles' sheets for the GPU step (render/cloth.rs).
    sim: Option<std::sync::Arc<cloth::ClothModel>>,
}

impl SkinMesh {
    pub fn build(ch: &crate::dat::character::Character) -> Self {
        let bones = ch.skeleton.bones.len().min(MAX_BONES);
        let slot_of = |b: usize| if b < bones { b as u32 } else { bones as u32 };
        let mut verts: Vec<SkinVertex> = Vec::new();
        let mut groups = Vec::new();
        // Cloth particles in part order, after the bones and the identity slot.
        let mut particles = 0usize;
        for part in &ch.parts {
            let sim = part.sim.as_ref().filter(|s| particles + s.particles() <= MAX_CLOTH);
            let base = particles;
            particles += sim.map_or(0, |s| s.particles());
            let cloth_of = |v: u16| {
                sim.map_or(0, |s| {
                    (POSE_HEAD + POSE_PER_BONE * (bones + 1) + 2 * (base + v as usize)) as u32
                        | if s.pinned(v as usize) { 0 } else { CLOTH_FREE }
                })
            };
            let n = part.name.trim_end_matches(['\0', ' ']);
            let wep = n.strip_prefix("wep").and_then(|d| d.parse::<u8>().ok()).filter(|d| *d < 16).unwrap_or(NO_WEP);
            for g in &part.groups {
                let start = verts.len() as u32;
                let code = part.cloth as u32 | shine_code(&g.shine, ch.env.is_some()) << 1;
                for t in &g.triangles {
                    for c in t {
                        let inf = &part.vertices[c.vertex as usize];
                        let i0 = inf[0];
                        let i1 = inf.get(1).copied().unwrap_or_default();
                        let (w1, b1) = if inf.len() > 1 { (i1.weight, slot_of(i1.bone)) } else { (0.0, bones as u32) };
                        verts.push(SkinVertex {
                            p0: i0.pos.to_array(),
                            n0: i0.normal.to_array(),
                            p1: i1.pos.to_array(),
                            n1: i1.normal.to_array(),
                            bones: [slot_of(i0.bone), b1],
                            w: [i0.weight, w1],
                            uv: c.uv,
                            mat: [g.light, code as f32],
                            cloth: cloth_of(c.vertex),
                        });
                    }
                }
                groups.push((g.texture.clone(), start..verts.len() as u32, wep));
            }
        }
        if verts.is_empty() {
            verts.push(SkinVertex::zeroed());
        }
        let sim = cloth::ClothModel::build(&ch.parts, &ch.skeleton).map(std::sync::Arc::new);
        SkinMesh { verts, groups, bones, cloth: particles, sim }
    }
}

/// A model going up: animations registered, bytes of its vertices in, next texture and the one in progress.
struct Build {
    ch: std::sync::Arc<crate::dat::character::Character>,
    mesh: std::sync::Arc<SkinMesh>,
    actor: ActorGpu,
    registered: bool,
    vert_at: u64,
    tex: usize,
    cur: Option<upload::TexUp>,
}

/// The shine uniform's wrap flag (uv.z): 1 while 0040 is Off.
fn shine_wrap() -> f32 {
    if SHINE_WRAP.load(std::sync::atomic::Ordering::Relaxed) { 1.0 } else { 0.0 }
}

impl ZoneRenderer {
    /// The wireframe pipeline for a cull while a mod has it on.
    fn wire(&self, c: usize) -> Option<&wgpu::RenderPipeline> {
        self.scenery_wire.as_ref().filter(|_| self.wireframe).map(|w| &w[c])
    }

    /// A skinned actor's shine group: the shared uniform slots and its vertices.
    /// A disintegrating actor's group reads the model's corners, not its own copy (the group is shared by the model's
    /// actors).
    fn shine_group<'a>(&self, gpu: &Gpu, a: &ActorGpu, skin: &'a Skinned) -> &'a wgpu::BindGroup {
        let vertices = a.dis.as_ref().map_or(&skin.vertices, |d| &d.shared);
        skin.shine.get_or_init(|| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("actor shine"),
                layout: &self.shine_wrap_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &self.shine_buf,
                            offset: 0,
                            size: wgpu::BufferSize::new(32),
                        }),
                    },
                    wgpu::BindGroupEntry { binding: 1, resource: vertices.as_entire_binding() },
                ],
            })
        })
    }
}

#[derive(Clone)]
struct Skinned {
    vertices: wgpu::Buffer,
    /// The shine pass's group 3 over these vertices (read as storage for the wrap), made at the first shine.
    shine: std::sync::Arc<std::sync::OnceLock<wgpu::BindGroup>>,
    bones: usize,
    /// Cloth particles after the bones, and their sheets.
    cloth: usize,
    sim: Option<std::sync::Arc<cloth::ClothModel>>,
    /// Dynamic offset of this frame's pose region, and the pose frame it was written in.
    offset: u32,
    frame: u64,
    /// The region's offset in the frame before, when the actor was posed then (the upscaler's motion vectors).
    prev_offset: Option<u32>,
}

/// The upscaler's copy of last frame's poses, the motion groups over it and over this frame's buffer, and the
/// uniform with the matrices.
struct MotionPrev {
    cap: u64,
    buffer: wgpu::Buffer,
    prev_group: wgpu::BindGroup,
    cur_group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
}

/// Bones a pose region holds; influences on later bones read the identity slot after them.
const MAX_BONES: usize = 255;
/// Pose region in vec4s: model matrix columns, (alpha, flash ambient, flash fog, 0), (area, model colour), the room
/// shear (POSE_ROOM), then (quat, translation, scale) per bone, the identity slot, then two per cloth particle
/// (position, normal).
const POSE_HEAD: usize = 7;
/// The pose's room shear row: indoors (k.x, k.z, floor y, 0) casting the actor along its own room light
/// (ZoneRenderer::set_room_shear), zero otherwise.
const POSE_ROOM: usize = 6;
pub const POSE_PER_BONE: usize = 3;
const POSE_BINDING: u64 = ((POSE_HEAD + POSE_PER_BONE * (MAX_BONES + 1) + 2 * MAX_CLOTH) * 16) as u64;

/// Strip to list, dropping the degenerate triangles that join strips.
pub(crate) fn strip_to_list(strip: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(strip.len() * 3);
    for i in 0..strip.len().saturating_sub(2) {
        let (a, b, c) = (strip[i], strip[i + 1], strip[i + 2]);
        if a == b || b == c || a == c {
            continue;
        }
        if i % 2 == 0 { out.extend([a, b, c]) } else { out.extend([b, a, c]) }
    }
    out
}

/// Zone pipelines for one colour format, made once per device (PipeCache) and shared by every ZoneRenderer.
#[derive(Clone)]
pub struct ZonePipes {
    /// zone.wgsl, kept for the pipelines made on first use (render/disint.rs).
    shader: wgpu::ShaderModule,
    globals_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    pose_layout: wgpu::BindGroupLayout,
    gear_shine_layout: wgpu::BindGroupLayout,
    /// Scenery by Draw::mode (opaque, cut out, blend, blend + cut out) and cull (none, back, front).
    scenery: [[wgpu::RenderPipeline; 3]; 4],
    scenery_furn: [[wgpu::RenderPipeline; 3]; 2],
    scenery_bump: [wgpu::RenderPipeline; 3],
    scenery_wire: Option<[wgpu::RenderPipeline; 3]>,
    actor_pipeline: wgpu::RenderPipeline,
    sky_pipeline: wgpu::RenderPipeline,
    skin_pipeline: wgpu::RenderPipeline,
    /// The upscaler's actor motion pass: its group 3 (last frame's poses, the matrices) and pipeline.
    motion_layout: wgpu::BindGroupLayout,
    motion_pipeline: wgpu::RenderPipeline,
    motion_scenery_pipeline: wgpu::RenderPipeline,
    shine_layout: wgpu::BindGroupLayout,
    shine_wrap_layout: wgpu::BindGroupLayout,
    shine_pipeline: wgpu::RenderPipeline,
    refract_pipeline: wgpu::RenderPipeline,
    /// A faded actor drawn opaque into the offscreen target, and that target blended over the scene (render_faded).
    skin_solid_pipeline: wgpu::RenderPipeline,
    faded_pipeline: wgpu::RenderPipeline,
    /// Zeroes the offscreen target inside a faded actor's scissor rect before it is drawn there.
    faded_clear_pipeline: wgpu::RenderPipeline,
    /// The colour target format the pipelines draw to.
    color_format: wgpu::TextureFormat,
    line_pipeline: wgpu::RenderPipeline,
    world_pipelines: [wgpu::RenderPipeline; 2],
    /// The shadow silhouette pass (render/shadow.rs): its group 3 layout and pipeline.
    sil_layout: wgpu::BindGroupLayout,
    sil_pipeline: wgpu::RenderPipeline,
    /// World sun shadows (render/worldshadow.rs): the scenery's depth, opaque and cut out.
    world_depth: [wgpu::RenderPipeline; 2],
    /// Dynamic shadows' characters' depth (render/worldshadow.rs, render/lampshadow.rs).
    char_depth: wgpu::RenderPipeline,
    char_erase: wgpu::RenderPipeline,
    /// The scenery's frustum culling (render/cull.rs): its group 3 layout, the visibility and compaction passes; None
    /// where it can't run (cull::on_gpu: GLES, or too few storage buffers), which culls on the CPU instead.
    cull: Option<(wgpu::BindGroupLayout, [wgpu::ComputePipeline; 2])>,
}

impl ZonePipes {
    fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("zone"),
            source: wgpu::ShaderSource::Wgsl(ZONE_WGSL.into()),
        });
        let [ws6, ws7, ws8, ws9, ws11, ws14, ws16, ws17] = worldshadow::layout_entries();
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT.union(wgpu::ShaderStages::COMPUTE),
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX.union(wgpu::ShaderStages::COMPUTE),
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Lamp shadows (render/lampshadow.rs): their uniform (the maps are 15).
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // World sun shadows (render/worldshadow.rs): their uniform, the two cascades' maps, the comparison.
                ws6,
                ws7,
                ws8,
                ws9,
                // '#' placements' stage 0 (FUN_1017c9c0: ADDRESSU / ADDRESSV CLAMP): the scenery sampler clamped.
                wgpu::BindGroupLayoutEntry {
                    binding: 10,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // Dynamic shadows' characters' map (render/worldshadow.rs).
                ws11,
                // Indirect Light's probes (render/probes.rs): their uniform and grid.
                wgpu::BindGroupLayoutEntry {
                    binding: 12,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 13,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // Our own character's near shadow map (render/worldshadow.rs).
                ws14,
                // Lamp shadows' maps (render/lampshadow.rs).
                wgpu::BindGroupLayoutEntry {
                    binding: 15,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                // Cloud shadows (render/clouds.rs): the clouds' noise and its sampler.
                ws16,
                ws17,
            ],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture"),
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
                // Material maps (material.rs): the normal map and roughness / metal.
                material_entry(2),
                material_entry(3),
                // Binding 0's view again, for '#' placements' CLAMP sample (zone.wgsl tex0): GLSL ties a texture to
                // one sampler, so the second sampler needs its own binding.
                material_entry(4),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("zone"),
            bind_group_layouts: &[Some(&globals_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let vertex_layouts = [
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32x2, 9 => Uint32],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: INSTANCE_BYTES,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Uint32x4, 10 => Uint32x4, 11 => Float32x4],
            }),
        ];
        let make_pipeline = |fragment: &str, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &vertex_layouts,
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: color_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pose_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("poses"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(POSE_BINDING),
                },
                count: None,
            }],
        });
        // The gear shine's images (zone.wgsl shine_env / shine_cube / shine_samp): group 3 of the skinned passes.
        let gear_shine_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gear shine"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 24,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 25,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::Cube,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 26,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let skin_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("skinned"),
            bind_group_layouts: &[
                Some(&globals_layout),
                Some(&texture_layout),
                Some(&pose_layout),
                Some(&gear_shine_layout),
            ],
            immediate_size: 0,
        });
        let skin_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SkinVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x3, 4 => Uint32x2, 5 => Float32x2, 6 => Float32x2, 7 => Float32x2, 8 => Uint32],
        })];
        let skin_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("skinned actors"),
            layout: Some(&skin_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_skinned"),
                compilation_options: Default::default(),
                buffers: &skin_buffers,
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_skin"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let motion_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("actor motion"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 20,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(POSE_BINDING),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 21,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let motion_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("actor motion"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("actor motion"),
                bind_group_layouts: &[
                    Some(&globals_layout),
                    Some(&texture_layout),
                    Some(&pose_layout),
                    Some(&motion_layout),
                ],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_skinned_motion"),
                compilation_options: Default::default(),
                buffers: &skin_buffers,
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            // The scene's depth from the actor pass: its own surface passes, nearer scenery hides it.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: -16, slope_scale: -0.5, clamp: 0.0 },
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_actor_motion"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: upscale::OBJECT_MOTION_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let motion_scenery_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scenery motion"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("scenery motion"),
                bind_group_layouts: &[Some(&globals_layout), None, None, Some(&motion_layout)],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_scenery_motion"),
                compilation_options: Default::default(),
                buffers: &vertex_layouts,
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: -16, slope_scale: -0.5, clamp: 0.0 },
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_motion"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: upscale::OBJECT_MOTION_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // Scenery: front faces clockwise as D3D's; normal placements cull CCW (back), mirrored ones CW (front).
        // Bit-31 models: SRCALPHA / INVSRCALPHA, depth tested (LESSEQUAL) but not written, ZBIAS 8 *(inf: as a constant
        // depth bias of -8)*.
        // `furn`: furniture's pass (FUN_101844c0) sets neither ZWRITEENABLE nor ZBIAS, so its blended meshes keep
        // the actor pass's depth writes and bias 0 (batch 7 item 23).
        let make_scenery_z = |fragment: &str, blend: bool, cull: Option<wgpu::Face>, wire: bool, furn: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &vertex_layouts,
                },
                primitive: wgpu::PrimitiveState {
                    front_face: wgpu::FrontFace::Cw,
                    cull_mode: cull,
                    polygon_mode: if wire { wgpu::PolygonMode::Line } else { wgpu::PolygonMode::Fill },
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(!blend || furn),
                    depth_compare: Some(if blend && !furn {
                        wgpu::CompareFunction::LessEqual
                    } else {
                        wgpu::CompareFunction::Less
                    }),
                    stencil: Default::default(),
                    bias: if blend && !furn {
                        wgpu::DepthBiasState { constant: -8, slope_scale: 0.0, clamp: 0.0 }
                    } else {
                        Default::default()
                    },
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: color_format,
                        blend: blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let culls = [None, Some(wgpu::Face::Back), Some(wgpu::Face::Front)];
        let make_scenery = |f: &str, b: bool, c: Option<wgpu::Face>, w: bool| make_scenery_z(f, b, c, w, false);
        let scenery = [("fs_opaque", false), ("fs_alpha_test", false), ("fs_blend", true), ("fs_blend_test", true)]
            .map(|(f, b)| culls.map(|c| make_scenery(f, b, c, false)));
        // The same two blended classes for furniture, with depth writes on.
        let scenery_furn = [("fs_blend", true), ("fs_blend_test", true)]
            .map(|(f, b)| culls.map(|c| make_scenery_z(f, b, c, false, true)));
        let scenery_wire = device
            .features()
            .contains(wgpu::Features::POLYGON_MODE_LINE)
            .then(|| culls.map(|c| make_scenery("fs_opaque", false, c, true)));
        // Config 0017's type-3 meshes (FUN_10175ac0 case 3): the colour texture, then the normal map at group 2.
        let bump_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("zone bumped"),
            bind_group_layouts: &[Some(&globals_layout), Some(&texture_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let scenery_bump = culls.map(|cull| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("fs_bump"),
                layout: Some(&bump_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &vertex_layouts,
                },
                primitive: wgpu::PrimitiveState {
                    front_face: wgpu::FrontFace::Cw,
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_bump"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: color_format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
        // Actors blend by their model alpha (fades); opaque ones output alpha 1.
        let actor_pipeline = make_pipeline("fs_actor", Some(wgpu::BlendState::ALPHA_BLENDING));
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sky"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &[Some(color_format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        // The shadow silhouette (FUN_100329e0): flat white into a shadow layer, no depth, no culling.
        let sil_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow silhouette"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(64),
                },
                count: None,
            }],
        });
        let sil_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow silhouette"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("shadow silhouette"),
                bind_group_layouts: &[
                    Some(&globals_layout),
                    Some(&texture_layout),
                    Some(&pose_layout),
                    Some(&sil_layout),
                ],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_skinned_silhouette"),
                compilation_options: Default::default(),
                buffers: &skin_buffers,
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_silhouette"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: shadow::SIL_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // The actors' depth from a lamp or the characters' map's light through the light matrix at group 3, both sides;
        // the lamps' ignores textures as the silhouette's, the characters' map keeps actor_colour's alpha test (`cut`).
        let shadow_depth = |label: &str, entry: &str, cut: Option<&str>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(label),
                    bind_group_layouts: &[
                        Some(&globals_layout),
                        Some(&texture_layout),
                        Some(&pose_layout),
                        Some(&sil_layout),
                    ],
                    immediate_size: 0,
                })),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    buffers: &skin_buffers,
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
                }),
                multisample: Default::default(),
                fragment: cut.map(|cut| wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(cut),
                    compilation_options: Default::default(),
                    targets: &[],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // Dynamic shadows (render/worldshadow.rs, render/lampshadow.rs): the characters' depth from the sun or a lamp, cut
        // out by the actors' alpha test.
        let char_depth = shadow_depth("character shadow depth", "vs_char_shadow", Some("fs_char_cut"));
        // Our own character's near map (render/worldshadow.rs): its square erased from the characters' map.
        let char_erase = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("character shadow erase"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("character shadow erase"),
                bind_group_layouts: &[],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_char_erase"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
        // World sun shadows (render/worldshadow.rs): the scenery's depth through the cascade's matrix at group 3, both
        // sides (single-sided walls and roofs still cast), the opaque without a fragment stage and the cut-outs with
        // their alpha test.
        let world_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("world shadow depth"),
            bind_group_layouts: &[Some(&globals_layout), Some(&texture_layout), None, Some(&sil_layout)],
            immediate_size: 0,
        });
        let world_depth = [None, Some("fs_world_cut")].map(|fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("world shadow depth"),
                layout: Some(&world_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_world_sun"),
                    compilation_options: Default::default(),
                    buffers: &vertex_layouts,
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState { constant: 4, slope_scale: 2.0, clamp: 0.0 },
                }),
                multisample: Default::default(),
                fragment: fragment.map(|entry| wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
        // The shine overlay (FUN_10024e10's second pass): additive (SRCALPHA / ONE), z tested (as drawn) but not written.
        let shine_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shine"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(32),
                },
                count: None,
            }],
        });
        let shine_wrap_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shine with vertices"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(32),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let shine_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("actor shine"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("actor shine"),
                bind_group_layouts: &[
                    Some(&globals_layout),
                    Some(&texture_layout),
                    Some(&pose_layout),
                    Some(&shine_wrap_layout),
                ],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_skinned_shine"),
                compilation_options: Default::default(),
                buffers: &skin_buffers,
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
                module: &shader,
                entry_point: Some("fs_actor_shine"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // The refraction pass (FUN_10025330): the scene copy sampled through D3DTS_TEXTURE0, SRCALPHA / ONE, z tested but
        // not written, cull as the base pass (none).
        let refract_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("actor refraction"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("actor refraction"),
                bind_group_layouts: &[
                    Some(&globals_layout),
                    Some(&texture_layout),
                    Some(&pose_layout),
                    Some(&shine_layout),
                ],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_skinned_refract"),
                compilation_options: Default::default(),
                buffers: &skin_buffers,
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
                module: &shader,
                entry_point: Some("fs_actor_refract"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // A faded actor's offscreen pass (FUN_1002b6e0): ZWRITE on, ALPHABLEND off, alpha test only.
        let skin_solid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("faded actor offscreen"),
            layout: Some(&skin_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_skinned"),
                compilation_options: Default::default(),
                buffers: &skin_buffers,
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_actor_solid"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // FUN_1001d3b0: the offscreen target as one viewport quad, SRCALPHA / INVSRCALPHA, ZENABLE and ZWRITE off.
        let faded_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("faded actor composite"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("faded actor composite"),
                bind_group_layouts: &[
                    Some(&globals_layout),
                    Some(&texture_layout),
                    Some(&pose_layout),
                    Some(&shine_layout),
                ],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_faded"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_faded"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let faded_clear_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("faded actor clear"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("faded actor clear"),
                bind_group_layouts: &[],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_faded"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_faded_clear"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // Layout mode's overlay: line lists over everything (ZENABLE off), alpha blended.
        let lines = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lines"),
            source: wgpu::ShaderSource::Wgsl(include_str!("lines.wgsl").into()),
        });
        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lines"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("lines"),
                bind_group_layouts: &[Some(&globals_layout)],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState {
                module: &lines,
                entry_point: Some("vs_line"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<LineVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::LineList, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &lines,
                entry_point: Some("fs_line"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // The Lua mods' world shapes: the same shader, tested against the scene's depth (not written), alpha blended.
        let world_pipelines =
            [wgpu::PrimitiveTopology::LineList, wgpu::PrimitiveTopology::TriangleList].map(|topology| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("world shapes"),
                    layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("world shapes"),
                        bind_group_layouts: &[Some(&globals_layout)],
                        immediate_size: 0,
                    })),
                    vertex: wgpu::VertexState {
                        module: &lines,
                        entry_point: Some("vs_line"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<LineVertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
                        })],
                    },
                    primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(false),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &lines,
                        entry_point: Some("fs_line"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: color_format,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            });
        // Culling binds the globals (camera, voyage, door parts) at group 0 and its buffers at group 3.
        let cull = cull::on_gpu(device).then(|| {
            let cull_layout = cull::layout(device);
            let cull_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("cull"),
                bind_group_layouts: &[Some(&globals_layout), None, None, Some(&cull_layout)],
                immediate_size: 0,
            });
            let make_cull = |entry: &str| {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&cull_pl),
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: None,
                })
            };
            (cull_layout, [make_cull("cs_cull_vis"), make_cull("cs_cull_compact")])
        });
        Self {
            shader,
            globals_layout,
            texture_layout,
            pose_layout,
            gear_shine_layout,
            scenery,
            scenery_furn,
            scenery_bump,
            scenery_wire,
            actor_pipeline,
            sky_pipeline,
            skin_pipeline,
            motion_layout,
            motion_pipeline,
            motion_scenery_pipeline,
            shine_layout,
            shine_wrap_layout,
            shine_pipeline,
            refract_pipeline,
            skin_solid_pipeline,
            faded_pipeline,
            faded_clear_pipeline,
            world_depth,
            char_depth,
            char_erase,
            color_format,
            line_pipeline,
            world_pipelines,
            sil_layout,
            sil_pipeline,
            cull,
        }
    }
}

/// Point-light table entries (DAT_105ecae8: 256).
pub const LIGHTS: usize = 256;
/// Ours: how far past an instance's bounding sphere a lamp's light is offered to it (set_lamps; the light's range
/// cuts it in the shader).
pub(crate) const LAMP_REACH: f32 = 16.0;

/// A scenery instance: the placement matrix and its four point lights (table slot + 1, 0 = none).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    model: [[f32; 4]; 4],
    lights: [u32; 4],
    /// x: the area slot it is lit by (0 = the zone's); y: the sway step (sway.rs); z: 1 with NORMALIZENORMALS.
    area: [u32; 4],
    /// Level of detail: drawn while near² < d² <= far² from the camera to its origin (cull::Detail::shows); both 0 =
    /// always. A high mesh's band starts at -1. z: the part, w: 1 for a voyage zone's world (drawn through the voyage
    /// matrix).
    band: [f32; 4],
}

/// FUN_101844c0: furniture is lit as scenery with one point light, the zone light keyed 'l_01' (slot +0x394b0; every
/// Mog House scene lists only it); none when the zone has no such light.
fn furniture_lights(keys: &[u32]) -> [u32; 4] {
    [keys.iter().position(|&k| k == u32::from_le_bytes(*b"l_01")).map_or(0, |s| s as u32 + 1), 0, 0, 0]
}

/// The slot leak's replay data (render/leak.rs) for a geometry whose scenery has a 'c' ref, else None.
fn leak_data(
    scene: &ZoneScene,
    refs: &HashMap<u32, [leak::Ref; 4]>,
    inst_placement: &[u32],
    matrices: &[Instance],
    bounds: &[[f32; 8]],
) -> Option<leak::LeakData> {
    let mut leakers: Vec<u32> = refs.iter().filter(|(_, r)| leak::LeakData::has_keep(r)).map(|(p, _)| *p).collect();
    if leakers.is_empty() {
        return None;
    }
    leakers.sort_unstable();
    let mut places: Vec<([leak::Ref; 4], bool, Vec<u32>)> = scene
        .placements
        .iter()
        .enumerate()
        .map(|(i, p)| (refs.get(&(i as u32)).copied().unwrap_or([leak::Ref::Off; 4]), p.deferred, Vec::new()))
        .collect();
    for (i, &p) in inst_placement.iter().enumerate() {
        if refs.contains_key(&p) {
            places[p as usize].2.push(i as u32);
        }
    }
    let insts = matrices.iter().copied().zip(bounds.iter().copied()).collect();
    Some(leak::LeakData { places, insts, leakers })
}

/// Instance stride (actors with a CPU-posed mesh use the same layout, lights 0).
const INSTANCE_BYTES: u64 = std::mem::size_of::<Instance>() as u64;

/// Scenery as the GPU takes it (one vertex, index and instance buffer, draws in file order), built from the
/// scene on the loader thread.
pub struct ZoneGeometry {
    matrices: std::sync::Arc<Vec<Instance>>,
    /// Instances of placements that stand in for a sub-area (MZB +0x50): instance, link, as built.
    links: Vec<(u32, u32, Instance)>,
    /// The point-light table's keys (MZB light lists; slot = index), for the effects that light them.
    pub light_keys: Vec<u32>,
    /// Area 4ccs by slot - 1 (placements' MZB +0x4c), after those passed to build_keyed.
    pub area_keys: Vec<u32>,
    /// Door groups (FUN_1017a950): an id's parts (placements with MZB +0x34 = id, record order, at most 4) as part
    /// slots.
    pub door_parts: HashMap<u32, Vec<u32>>,
    /// Each door part's placement matrix, in part order.
    pub door_bases: HashMap<u32, Vec<glam::Mat4>>,
    draws: Vec<Draw>,
    verts: Vec<GpuVertex>,
    indices: Vec<u16>,
    /// Each instance's mesh box and the draws' runs, for culling (render/cull.rs).
    cull: std::sync::Arc<cull::CullData>,
    /// Each instance's placement (its MZB record; u32::MAX for door parts), and the camera lists by MZB offset
    /// (zone::camera_lists).
    inst_placement: Vec<u32>,
    camera_lists: HashMap<u32, Vec<u32>>,
    /// zone::ZoneScene::list_base: placements before it are in no list's slot.
    list_base: u32,
    /// The point-light slot leak's replay data (render/leak.rs), when a scenery placement has a 'c' ref.
    leak: Option<leak::LeakData>,
    variants: Vec<Option<(u32, bool)>>,
    /// Each instance's world bounding sphere (centre, radius), for the lamps' lights (set_lamps).
    spheres: Vec<[f32; 4]>,
    /// Config 0011: the animated meshes' vertex deltas (GpuVertex flags >> 8, minus 1), their instances and the
    /// zone's curves (render/sway.rs). None for a sub-area, which shares the zone's globals.
    deltas: Vec<[f32; 4]>,
    sway_insts: Vec<u32>,
    sway_curves: crate::dat::zone::SwayCurves,
    /// Config 0017: the normal maps the bumped draws use.
    bumps: Vec<(u32, u32, Vec<u8>)>,
    /// The water faces reflections draw on (render/reflect.rs); empty for a sub-area.
    water: std::sync::Arc<reflect::WaterSurface>,
    /// The collision's water levels (render/reflect.rs); empty for a sub-area.
    levels: std::sync::Arc<Vec<reflect::Level>>,
    /// Where the collision's water meets the land (render/shore.rs); empty for a sub-area.
    shore: std::sync::Arc<shore::Shore>,
}

impl Uniforms {
    /// Model Detail into `lod` y / z, as zone.wgsl lod_shows reads it.
    pub fn set_detail(&mut self, d: cull::Detail) {
        [self.lod[1], self.lod[2]] = d.uniform();
    }
}

impl ZoneGeometry {
    pub fn build(scene: &ZoneScene) -> Self {
        Self::build_with(scene, &scene.light_keys, &[], &[], true)
    }

    /// With the point-light table `keys` (a sub-area's light refs resolve into the zone's table, FUN_1017a5e0).
    /// `areas`: area keys already in slots (the zone's, for a sub-area); new ones follow. `zone_textures`: the zone's
    /// texture names in slot order, which a sub-area's meshes also name (textures are found by name across the loaded
    /// files; Ru'Aun's sub-areas take their stone from the zone's file).
    pub fn build_keyed(scene: &ZoneScene, keys: &[u32], areas: &[u32], zone_textures: &[String]) -> Self {
        Self::build_with(scene, keys, areas, zone_textures, false)
    }

    /// `animate`: the animated meshes keep their deltas (not for a sub-area).
    fn build_with(scene: &ZoneScene, keys: &[u32], areas: &[u32], zone_textures: &[String], animate: bool) -> Self {
        // Slot 0 is the plain white texture; scene textures follow in order; a name only the zone has is
        // ZONE_TEXTURE + its zone slot (ZoneRenderer::set_sub).
        let mut texture_slot: HashMap<&str, usize> =
            zone_textures.iter().enumerate().map(|(i, t)| (t.as_str(), ZONE_TEXTURE + i + 1)).collect();
        texture_slot.extend(scene.textures.iter().enumerate().map(|(i, t)| (t.name.as_str(), i + 1)));
        // A placement's refs become their table slot + 1, except keys starting with 'c', which the main scenery
        // path skips (FUN_10175ac0).
        let light_keys: Vec<u32> = keys.iter().copied().take(LIGHTS).collect();
        let slot_of = |key: u32, part: bool| -> u32 {
            match light_keys.iter().position(|&k| k == key) {
                Some(s) if key != 0 && (part || key as u8 != b'c') => s as u32 + 1,
                _ => 0,
            }
        };
        // One instance block per mesh, holding the matrices of every placement that uses it.
        let mut area_keys = areas.to_vec();
        let mut door_parts: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut door_bases: HashMap<u32, Vec<glam::Mat4>> = HashMap::new();
        let mut next_part = 1u32;
        let mesh_names: std::collections::HashSet<&str> = scene.meshes.iter().map(|m| m.name.as_str()).collect();
        // Per instance: the placement's link, whether mirrored, its distance rule for the culling (cull.rs) and its
        // record.
        // Last: the box the culling tests, its high mesh's (FUN_1017c9c0 tests the frustum before it picks the mesh,
        // FUN_10181bb0 on the placement's box). Retail's box is the high mesh's MMB header box (+0x24..+0x3b); ours
        // is built from the vertices drawn, with the sway deltas.
        type Placed = (Instance, u32, bool, [f32; 2], u32, (Vec3, Vec3));
        let mut by_mesh: HashMap<String, Vec<Placed>> = HashMap::new();
        // Each mesh's box over every model drawn; swaying meshes reach as far as pos + delta.
        let mut mesh_box: HashMap<&str, (Vec3, Vec3)> = HashMap::new();
        for mesh in &scene.meshes {
            // The first of a name is the one placed (by_mesh below).
            mesh_box.entry(mesh.name.as_str()).or_insert_with(|| {
                mesh.models.iter().filter(|m| !m.indices.is_empty()).flat_map(|m| m.vertices.iter()).fold(
                    (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                    |(lo, hi), v| {
                        let (p, q) = (Vec3::from(v.pos), Vec3::from(v.pos) + Vec3::from(v.delta));
                        (lo.min(p).min(q), hi.max(p).max(q))
                    },
                )
            });
        }
        // The scenery placements' refs as the slot leak replays them.
        let mut place_refs: HashMap<u32, [leak::Ref; 4]> = HashMap::new();
        for (pi, p) in scene.placements.iter().enumerate().filter(|(_, p)| p.drawn()) {
            let area = match area_keys.iter().position(|&k| k == p.area) {
                _ if p.area == 0 => 0,
                Some(s) => s as u32 + 1,
                None if area_keys.len() + 1 < AREAS => {
                    area_keys.push(p.area);
                    area_keys.len() as u32
                }
                None => 0,
            };
            // FUN_1017c9c0: high to near², medium to far², low beyond (near = +0x38, far = max(+0x38, +0x3c)); door
            // groups always take high (FUN_10183da0).
            let [l, m, h] = p.lod_names(|n| mesh_names.contains(n));
            // A high mesh with nothing to draw has no box: each instance keeps its own mesh's then.
            let high_box = mesh_box.get(h.as_ref()).copied().filter(|(lo, hi)| lo.x <= hi.x);
            let far = if p.lod[0] <= p.lod[1] { p.lod[1] } else { p.lod[0] };
            // d² > far² is tested first: with a negative first distance of the larger size (its square above far²)
            // the high mesh draws to far² and the medium never.
            let (near, far) = ((p.lod[0] * p.lod[0]).min(far * far), far * far);
            // An unordered compare (a NaN distance) falls through both tests to the high mesh.
            let bands: Vec<(std::borrow::Cow<str>, [f32; 2])> = if p.id != 0 || (l == m && m == h) || far.is_nan() {
                vec![(h, [0.0, 0.0])]
            } else {
                let mut v: Vec<(std::borrow::Cow<str>, [f32; 2])> =
                    vec![(h, [-1.0, near]), (m, [near, far]), (l, [far, f32::MAX])];
                // A mesh in two neighbouring slots draws across both bands.
                let mut k = 1;
                while k < v.len() {
                    if v[k].0 == v[k - 1].0 {
                        v[k - 1].1[1] = v[k].1[1];
                        v.remove(k);
                    } else {
                        k += 1;
                    }
                }
                // A medium band that ends at 0 (both distances 0) never draws: d² > far² takes the low mesh. Left
                // in, its all-zero band would read as "always".
                v.retain(|(_, b)| b[0] < 0.0 || b[1] > 0.0);
                v
            };
            let mut part = 0;
            if p.id != 0 && (next_part as usize) < PARTS {
                let parts = door_parts.entry(p.id).or_default();
                if parts.len() < 4 {
                    part = next_part;
                    parts.push(part);
                    next_part += 1;
                    door_bases.entry(p.id).or_default().push(glam::Mat4::from_cols_array_2d(&p.matrix()));
                }
            }
            // Door parts draw through FUN_1017ce60 (2019), which takes every ref, 'c' keys too.
            let lights = p.lights.map(|k| slot_of(k, part != 0));
            if part == 0 {
                place_refs.insert(
                    pi as u32,
                    p.lights.map(|k| match slot_of(k, false) {
                        0 if k != 0 && k as u8 == b'c' => leak::Ref::Keep,
                        0 => leak::Ref::Off,
                        s => leak::Ref::Set(s),
                    }),
                );
            }
            let reach = cull::reach(p.own_dist, p.id != 0);
            // Door groups draw whatever the camera list (FUN_1017ade0): no record for it.
            let rec = if part != 0 { u32::MAX } else { pi as u32 };
            for (name, b) in bands {
                let inst = Instance {
                    model: p.matrix(),
                    lights,
                    area: [area, 0, p.normalize as u32, 0],
                    band: [b[0], b[1], part as f32, p.world as u32 as f32],
                };
                let own = mesh_box.get(name.as_ref()).copied();
                let boxed = high_box.or(own).unwrap_or((Vec3::ZERO, Vec3::ZERO));
                by_mesh.entry(name.into_owned()).or_default().push((
                    inst,
                    p.link,
                    p.scale[0] * p.scale[2] < 0.0,
                    reach,
                    rec,
                    boxed,
                ));
            }
        }
        let mut matrices: Vec<Instance> = Vec::new();
        let mut inst_placement: Vec<u32> = Vec::new();
        let mut bounds: Vec<[f32; 8]> = Vec::new();
        let mut spheres: Vec<[f32; 4]> = Vec::new();
        let mut links = Vec::new();
        let mut draws = Vec::new();
        let mut all_verts: Vec<GpuVertex> = Vec::new();
        let mut all_indices: Vec<u16> = Vec::new();
        let (mut deltas, mut sway_insts): (Vec<[f32; 4]>, Vec<u32>) = (Vec::new(), Vec::new());
        // FUN_10039f80: a texture's bump map has the same name bytes 8..15.
        let trim = |mut t: Vec<u8>| -> Vec<u8> {
            while t.last().is_some_and(|c| *c == b' ' || *c == 0) {
                t.pop();
            }
            t
        };
        let bump_keys: Vec<Vec<u8>> = scene.bumps.iter().map(|b| trim(b.key.to_vec())).collect();
        let bump_of = |texture: &str| -> Option<usize> {
            let t = trim(texture.as_bytes().iter().skip(8).take(8).copied().collect());
            (!t.is_empty()).then(|| bump_keys.iter().position(|k| *k == t)).flatten()
        };
        let mut bumps: Vec<(u32, u32, Vec<u8>)> = Vec::new();
        // The collision's water levels and the scenery water on them (render/reflect.rs); none for a sub-area.
        let (levels, wet, shore) = match (&scene.collision, animate) {
            (Some(c), true) => (reflect::water_levels(c), reflect::WetGrid::build(c), shore::Shore::of(c)),
            _ => (Vec::new(), Default::default(), Default::default()),
        };
        let mut water_faces: Vec<reflect::Face> = Vec::new();
        // The water's plain tiles, and those at a water height past its level with their faces (reflect::spread).
        let mut water_sheets: Vec<reflect::Sheet> = Vec::new();
        let mut far_sheets: Vec<reflect::Sheet> = Vec::new();
        let mut far_faces: Vec<Vec<reflect::Face>> = Vec::new();
        let mut tex_mean: HashMap<String, [u8; 4]> = HashMap::new();
        let mut bump_used: HashMap<usize, usize> = HashMap::new();
        for mesh in &scene.meshes {
            let Some(mut mats) = by_mesh.remove(mesh.name.as_str()) else { continue };
            // Normal placements first, then the mirrored ones (culled the other way).
            mats.sort_by_key(|m| m.2);
            let start = matrices.len() as u32;
            let split = start + mats.iter().filter(|m| !m.2).count() as u32;
            let mut reaches = Vec::with_capacity(mats.len());
            for (inst, link, _, reach, pi, boxed) in mats {
                if link != 0 {
                    links.push((matrices.len() as u32, link, inst));
                }
                matrices.push(inst);
                inst_placement.push(pi);
                reaches.push((reach, boxed));
            }
            let (instances, mirrored) = (start..split, split..matrices.len() as u32);
            let (lo, hi) = mesh_box[mesh.name.as_str()];
            let sways =
                animate && mesh.animated && mesh.models.iter().any(|m| m.vertices.iter().any(|v| v.delta != [0.0; 3]));
            // FUN_10168eb0: a strip mesh (type 1) whose every model texture has a bump map becomes type 3.
            let bumped: Option<Vec<usize>> = (animate && mesh.mesh_type == 1 && !scene.bumps.is_empty())
                .then(|| mesh.models.iter().map(|m| bump_of(&m.texture)).collect::<Option<Vec<usize>>>())
                .flatten();
            if sways {
                sway_insts.extend(start..matrices.len() as u32);
            }
            let centred = |(lo, hi): (Vec3, Vec3)| {
                if lo.x <= hi.x { ((lo + hi) / 2.0, (hi - lo) / 2.0) } else { (Vec3::ZERO, Vec3::ZERO) }
            };
            let (c, h) = centred((lo, hi));
            bounds.extend(reaches.iter().map(|(r, boxed)| {
                let (c, h) = centred(*boxed);
                [c.x, c.y, c.z, r[0], h.x, h.y, h.z, r[1]]
            }));
            for inst in &matrices[start as usize..] {
                let m = Mat4::from_cols_array_2d(&inst.model);
                let k =
                    m.x_axis.truncate().length().max(m.y_axis.truncate().length()).max(m.z_axis.truncate().length());
                let at = m.transform_point3(c);
                spheres.push([at.x, at.y, at.z, h.length() * k]);
            }
            // FUN_1017a... placement +0xd6 = 2 for a '#' name: FUN_1017c9c0 draws it with stage 0's ADDRESSU / ADDRESSV
            // CLAMP and no alpha test (vertex flag bit 2).
            let clamp_uv = (mesh.name.starts_with('#') as u32) << 2;
            // Scenery water (render/reflect.rs water_mask): each model placed at full detail whose faces lie on the
            // collision's water levels, its upward water faces with its colour. Only placements whose box may hold
            // water (reflect::may_hold_water) are walked.
            for model in mesh.models.iter().filter(|_| animate && (levels.iter().any(|l| l.exact) || !wet.is_empty())) {
                let indices = if model.strip { strip_to_list(&model.indices) } else { model.indices.clone() };
                for inst in matrices[start as usize..]
                    .iter()
                    .filter(|i| i.band[0] <= 0.0 && i.band[2] == 0.0 && i.band[3] == 0.0)
                {
                    let m = Mat4::from_cols_array_2d(&inst.model);
                    let (wlo, whi) = (0..8).fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), k| {
                        let c = Vec3::new(
                            if k & 1 == 0 { lo.x } else { hi.x },
                            if k & 2 == 0 { lo.y } else { hi.y },
                            if k & 4 == 0 { lo.z } else { hi.z },
                        );
                        let w = m.transform_point3(c);
                        (a.min(w), b.max(w))
                    });
                    if !reflect::may_hold_water(&levels, &wet, wlo, whi) {
                        continue;
                    }
                    let tris: Vec<([Vec3; 3], [usize; 3])> = indices
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .filter(|t| t.iter().all(|&k| (k as usize) < model.vertices.len()))
                        .map(|t| {
                            let k = t.map(|k| k as usize);
                            (k.map(|k| m.transform_point3(Vec3::from(model.vertices[k].pos))), k)
                        })
                        .collect();
                    let corners: Vec<[Vec3; 3]> = tris.iter().map(|t| t.0).collect();
                    let mask = reflect::water_mask(&corners, &levels, &wet);
                    let sheet = reflect::Sheet::of(&corners, &model.texture);
                    let far = mask.is_none() && sheet.is_some() && reflect::is_sheet(&corners, &levels);
                    if far {
                        far_sheets.extend(sheet);
                    } else if mask == Some(reflect::WaterMask::Whole) {
                        water_sheets.extend(sheet);
                    }
                    let Some(mask) = mask.or(far.then_some(reflect::WaterMask::Whole)) else { continue };
                    let tex = *tex_mean.entry(model.texture.clone()).or_insert_with(|| {
                        scene
                            .textures
                            .iter()
                            .find(|t| t.name == model.texture)
                            .map_or([128, 128, 128, 255], |t| reflect::mean_rgba(t.rgba()))
                    });
                    // Opaque unless blended (bit 0x8000: drawn after the opaque scenery, no depth written).
                    let kind = if model.blending & 0x8000 != 0 { reflect::SEE_THROUGH } else { reflect::OPAQUE };
                    let faces = if far {
                        far_faces.push(Vec::new());
                        far_faces.last_mut().expect("just pushed")
                    } else {
                        &mut water_faces
                    };
                    for (i, (c, k)) in tris.into_iter().enumerate() {
                        if mask.keeps(i, &m, k.map(|k| model.vertices[k].normal)) {
                            let rgba = k.map(|k| {
                                let [b, g, r, a] = model.vertices[k].color.to_le_bytes();
                                [r, g, b, a]
                            });
                            faces.push(reflect::Face { corners: c, kind, color: reflect::water_color(tex, rgba) });
                        }
                    }
                }
            }
            for (mi, model) in mesh.models.iter().enumerate() {
                let indices = if model.strip { strip_to_list(&model.indices) } else { model.indices.clone() };
                if indices.is_empty() || model.vertices.is_empty() {
                    continue;
                }
                // Type 3: every triangle unrolled to its corners, each with its tangent (FUN_10169d10).
                if let Some(slot) = bumped
                    .as_ref()
                    .map(|b| b[mi])
                    .filter(|_| indices.len() <= 0xffff && deltas.len() + indices.len() < 0xff_ffff)
                {
                    let bi = *bump_used.entry(slot).or_insert_with(|| {
                        let b = &scene.bumps[slot];
                        bumps.push((b.width, b.height, b.rgba.clone()));
                        bumps.len() - 1
                    });
                    let (first_index, base_vertex) = (all_indices.len() as u32, all_verts.len() as i32);
                    let count = (indices.len() / 3 * 3) as u32;
                    for tri in indices[..count as usize].as_chunks::<3>().0 {
                        let corner = |k: usize| model.vertices[tri[k] as usize];
                        for k in 0..3 {
                            let (a, b, c) = (corner(k), corner((k + 1) % 3), corner((k + 2) % 3));
                            let t = corner_tangent(&a, &b, &c);
                            deltas.push([t.x, t.y, t.z, 0.0]);
                            let [bb, g, r, al] = a.color.to_le_bytes();
                            let flags =
                                (model.blending & 0x1000 != 0) as u32 | 2 | clamp_uv | (deltas.len() as u32) << 8;
                            all_indices.push((all_verts.len() as i32 - base_vertex) as u16);
                            all_verts.push(GpuVertex {
                                pos: a.pos,
                                normal: a.normal,
                                color: [r, g, bb, al],
                                uv: a.uv,
                                flags,
                            });
                        }
                    }
                    draws.push(Draw {
                        first_index,
                        index_count: count,
                        base_vertex,
                        instances: instances.clone(),
                        mirrored: mirrored.clone(),
                        cull: model.blending & 0x2000 == 0,
                        texture: texture_slot.get(model.texture.as_str()).copied().unwrap_or(0),
                        mode: mesh.name.starts_with('_') as u8 | ((model.blending & 0x8000 != 0) as u8) << 1,
                        args: [u32::MAX; 2],
                        bump: Some(bi),
                    });
                    continue;
                }
                let verts: Vec<GpuVertex> = model
                    .vertices
                    .iter()
                    .map(|v| {
                        let [b, g, r, a] = v.color.to_le_bytes();
                        let mut flags = (model.blending & 0x1000 != 0) as u32 | clamp_uv;
                        if sways && v.delta != [0.0; 3] && deltas.len() < 0xff_ffff {
                            deltas.push([v.delta[0], v.delta[1], v.delta[2], 0.0]);
                            flags |= (deltas.len() as u32) << 8;
                        }
                        GpuVertex { pos: v.pos, normal: v.normal, color: [r, g, b, a], uv: v.uv, flags }
                    })
                    .collect();
                let count = (indices.len() / 3 * 3) as u32;
                let (first_index, base_vertex) = (all_indices.len() as u32, all_verts.len() as i32);
                all_indices.extend_from_slice(&indices[..count as usize]);
                all_verts.extend(verts);
                draws.push(Draw {
                    first_index,
                    index_count: count,
                    base_vertex,
                    instances: instances.clone(),
                    mirrored: mirrored.clone(),
                    cull: model.blending & 0x2000 == 0,
                    texture: texture_slot.get(model.texture.as_str()).copied().unwrap_or(0),
                    // Same rule as the reference viewer: '_' meshes and blend bit 0x8000 are cut out.
                    mode: mesh.name.starts_with('_') as u8 | ((model.blending & 0x8000 != 0) as u8) << 1,
                    args: [u32::MAX; 2],
                    bump: None,
                });
            }
        }
        for (faces, found) in far_faces.into_iter().zip(reflect::spread(&water_sheets, &far_sheets)) {
            if found {
                water_faces.extend(faces);
            }
        }
        let subs: Vec<Vec<(std::ops::Range<u32>, u32, u32, i32)>> = draws
            .iter()
            .map(|d: &Draw| {
                d.runs().into_iter().map(|(_, r)| (r, d.index_count, d.first_index, d.base_vertex)).collect()
            })
            .collect();
        let cull_bounds = if place_refs.values().any(leak::LeakData::has_keep) { bounds.clone() } else { Vec::new() };
        let (cull, slots) = cull::CullData::build(bounds, &matrices, &subs);
        let leak = leak_data(scene, &place_refs, &inst_placement, &matrices, &cull_bounds);
        for (d, s) in draws.iter_mut().zip(slots) {
            d.args = [s[0], s[1]];
        }
        // A scene with no scenery (the character screen) still needs a non-empty buffer to bind.
        if matrices.is_empty() {
            spheres.push([0.0; 4]);
            matrices.push(Instance {
                model: Mat4::IDENTITY.to_cols_array_2d(),
                lights: [0; 4],
                area: [0; 4],
                band: [0.0; 4],
            });
        }
        if all_verts.is_empty() {
            all_verts.push(GpuVertex::zeroed());
        }
        while !all_indices.len().is_multiple_of(2) || all_indices.is_empty() {
            all_indices.push(0);
        }
        let sway_curves = if sway_insts.is_empty() { Default::default() } else { scene.sway.clone() };
        Self {
            matrices: std::sync::Arc::new(matrices),
            links,
            light_keys,
            area_keys,
            door_parts,
            door_bases,
            draws,
            verts: all_verts,
            indices: all_indices,
            cull: std::sync::Arc::new(cull),
            inst_placement,
            camera_lists: scene.camera_lists.clone(),
            list_base: scene.list_base,
            leak,
            variants: if scene.camera_lists.is_empty() { Vec::new() } else { scene.variant_groups() },
            spheres,
            deltas,
            sway_insts,
            sway_curves,
            bumps,
            water: std::sync::Arc::new(reflect::WaterSurface::from_faces(water_faces)),
            levels: std::sync::Arc::new(levels),
            shore: std::sync::Arc::new(shore),
        }
    }

    fn parts(&self) -> [&[u8]; 3] {
        [bytemuck::cast_slice(&self.verts), bytemuck::cast_slice(&self.indices), bytemuck::cast_slice(&self.matrices)]
    }
}

/// A leaker's resolved slots (render/leak.rs) with the lamps Lighting Enhanced added (slots that were free in
/// `own`), in their order: each where it was if that is still free, else in the first free slot; none past four.
fn with_lamps(resolved: [u32; 4], own: [u32; 4], patch: Option<[u32; 4]>) -> [u32; 4] {
    let mut v = resolved;
    let Some(patch) = patch else { return v };
    for k in (0..4).filter(|&k| own[k] == 0 && patch[k] != 0) {
        if v.contains(&patch[k]) {
            continue;
        }
        if let Some(f) = std::iter::once(k).chain(0..4).find(|&f| v[f] == 0) {
            v[f] = patch[k];
        }
    }
    v
}

/// Each instance's free light places filled with the nearest lamps within LAMP_REACH of its sphere (instance -> slots,
/// only the instances that take any).
fn lamp_slots(own: &[[u32; 4]], spheres: &[[f32; 4]], lamps: &[(Vec3, u32)]) -> HashMap<u32, [u32; 4]> {
    let mut next = HashMap::new();
    for (i, (own, s)) in own.iter().zip(spheres).enumerate() {
        let c = Vec3::new(s[0], s[1], s[2]);
        let mut near: Vec<(f32, u32)> = lamps
            .iter()
            .map(|(p, slot)| (p.distance(c) - s[3], *slot))
            .filter(|(d, slot)| *d < LAMP_REACH && !own.contains(&(slot + 1)))
            .collect();
        if near.is_empty() {
            continue;
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut l = *own;
        let mut more = near.into_iter();
        for k in l.iter_mut().filter(|k| **k == 0) {
            if let Some((_, slot)) = more.next() {
                *k = slot + 1;
            }
        }
        if l != *own {
            next.insert(i as u32, l);
        }
    }
    next
}

/// FUN_10169d10: corner a's tangent from the triangle's corners in their drawn order (a, b, c): d = (Pc - Pb)(ua - ub)
/// - (Pa - Pb)(uc - ub) normalised ((0, 0, 1) when zero), tangent = d x Na.
fn corner_tangent(a: &crate::dat::zone::Vertex, b: &crate::dat::zone::Vertex, c: &crate::dat::zone::Vertex) -> Vec3 {
    let (pa, pb, pc) = (Vec3::from(a.pos), Vec3::from(b.pos), Vec3::from(c.pos));
    let d = (pc - pb) * (a.uv[0] - b.uv[0]) - (pa - pb) * (c.uv[0] - b.uv[0]);
    let d = if d.length_squared() != 0.0 { d.normalize() } else { Vec3::Z };
    d.cross(Vec3::from(a.normal))
}

/// Mip texels a frame (render/mipgen.rs): while a zone goes up, and in the world (new models spread over frames).
pub const MIP_BUDGET: u64 = 4 << 20;
pub const MIP_BUDGET_WORLD: u64 = 1 << 20;

impl ZoneRenderer {
    /// Everything at once (lobby scenes, offscreen shots); their mips run before their first draw.
    pub fn new(gpu: &Gpu, scene: &ZoneScene, color_format: wgpu::TextureFormat) -> Self {
        let geo = ZoneGeometry::build(scene);
        Self::with_geometry(gpu, &geo, &scene.textures, color_format)
    }

    /// Synchronous upload from a prebuilt `ZoneGeometry` (built off the UI thread).
    pub fn with_geometry(
        gpu: &Gpu,
        geo: &ZoneGeometry,
        textures: &[crate::dat::zone::Texture],
        color_format: wgpu::TextureFormat,
    ) -> Self {
        let mut r = Self::empty(gpu, geo, textures.len(), color_format, false);
        for (buf, bytes) in [&r.vertices, &r.indices, &r.instances].into_iter().zip(geo.parts()) {
            gpu.queue.put(buf, 0, bytes);
        }
        for (i, t) in textures.iter().enumerate() {
            r.put_texture(gpu, i + 1, t);
        }
        r.log_textures();
        r
    }

    /// The world's zone: its geometry and textures go up over frames under the copy budget (upload_step) and
    /// its mips under the mip budget; ready() once all of it is on the GPU.
    pub fn streamed(
        gpu: &Gpu,
        geo: std::sync::Arc<ZoneGeometry>,
        textures: Vec<crate::dat::zone::Texture>,
        color_format: wgpu::TextureFormat,
    ) -> Self {
        let mut r = Self::empty(gpu, &geo, textures.len(), color_format, true);
        r.pending = textures.into_iter().enumerate().map(|(i, t)| (i + 1, t, None)).collect();
        r.geo_pending = Some((geo, 0));
        r
    }

    fn empty(
        gpu: &Gpu,
        geo: &ZoneGeometry,
        textures: usize,
        color_format: wgpu::TextureFormat,
        budgeted: bool,
    ) -> Self {
        let device = &gpu.device;
        let p = gpu.pipes.zone(color_format);
        // FUN_1002b6e0's stage 1: MAG / MIN LINEAR, MIPFILTER NONE, ADDRESSU / V CLAMP.
        let gear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("gear shine"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let gear_black = solid_view(gpu, 1, [0, 0, 0, 255]);
        let gear_black_cube = solid_view(gpu, 6, [0, 0, 0, 255]);
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Two vec4s a light: (position, range), (colour x intensity, 0); written by the effects update pass.
        let lights = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("point lights"),
            size: (LIGHTS * 32) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let areas = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("area lighting"),
            size: (AREAS * std::mem::size_of::<AreaGpu>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let parts_gpu = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("door parts"),
            size: (PARTS * std::mem::size_of::<PartGpu>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let deltas = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sway deltas"),
            size: (geo.deltas.len().max(1) * 16) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !geo.deltas.is_empty() {
            gpu.queue.put(&deltas, 0, bytemuck::cast_slice(&geo.deltas));
        }
        let lamp_off = lampshadow::uniform(device);
        let clamp_sampler = clamp_sampler(device);
        let world_off = worldshadow::Off::new(gpu);
        let probes = probes::Probes::new(gpu);
        let probes_off = probes::Probes::new(gpu);
        let globals = globals_group(
            device,
            &p.globals_layout,
            [&uniforms, &lights, &areas, &parts_gpu, &deltas],
            None,
            (None, &lamp_off),
            &world_off,
            &clamp_sampler,
            &probes,
            None,
        );
        let sampler = mip_sampler(device);
        // Slot 0 is plain white for models whose texture lives elsewhere; the others fill in as they go up.
        let white = texture_bind_group(gpu, &p.texture_layout, &sampler, 1, 1, &[255, 255, 255, 255]);
        // Slot 0 of actors: magenta, so a missing texture is obvious.
        let magenta = texture_bind_group(gpu, &p.texture_layout, &sampler, 1, 1, &[255, 0, 255, 255]);
        let shine_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("actor shine"),
            size: SHINE_SLOTS as u64 * SHINE_STRIDE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let refract_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("actor refraction"),
            size: SHINE_SLOTS as u64 * SHINE_STRIDE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let refract_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("actor refraction"),
            layout: &p.shine_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &refract_buf,
                    offset: 0,
                    size: wgpu::BufferSize::new(32),
                }),
            }],
        });
        let faded_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("faded actors"),
            size: SHINE_SLOTS as u64 * SHINE_STRIDE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let faded_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("faded actors"),
            layout: &p.shine_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &faded_buf,
                    offset: 0,
                    size: wgpu::BufferSize::new(32),
                }),
            }],
        });
        let [v, i, m] = geo.parts().map(|b| b.len() as u64);
        let buffer = |label, size: u64, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size.max(4),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        // The culling reads the instances as storage.
        // COPY_SRC: the CPU culling copies the visible ones out.
        let instances = buffer(
            "instances",
            m,
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        );
        let cull = cull::Cull::new(gpu, p.cull.as_ref().map(|c| &c.0), &geo.cull, &instances);
        let cpu_cull = cull.is_none().then(|| cull::CpuCull::from_arc(gpu, geo.cull.clone(), &geo.matrices)).flatten();
        let sway = sway::Sway::new(gpu, &geo.sway_insts, &geo.sway_curves, &instances);
        // Config 0017: the normal maps; streamed under the upload budget when `budgeted`.
        if !geo.bumps.is_empty() {
            log::info!(
                "bump mapping: {} normal maps on {} draws",
                geo.bumps.len(),
                geo.draws.iter().filter(|d| d.bump.is_some()).count()
            );
        }
        let mut bump_pending = std::collections::VecDeque::new();
        let bump_groups: Vec<wgpu::BindGroup> = if budgeted {
            for (i, (w, h, rgba)) in geo.bumps.iter().enumerate() {
                bump_pending.push_back((
                    i,
                    crate::dat::zone::Texture::new(String::new(), 0, *w, *h, rgba.clone()),
                    None,
                ));
            }
            vec![white.clone(); geo.bumps.len()]
        } else {
            geo.bumps
                .iter()
                .map(|(w, h, rgba)| {
                    let view = upload_texture(
                        gpu,
                        &crate::dat::zone::Texture::new(String::new(), 0, *w, *h, rgba.clone()),
                        false,
                    );
                    view_bind_group(gpu, &p.texture_layout, &sampler, &view)
                })
                .collect()
        };
        if sway.is_some() {
            log::info!(
                "environment animation: {} instances, {} vertex deltas, curves per tag {:?}",
                geo.sway_insts.len(),
                geo.deltas.len(),
                geo.sway_curves.by_tag.iter().map(Vec::len).collect::<Vec<_>>()
            );
        }
        Self {
            sway,
            bump_groups,
            bump_mode: true,
            smooth_lights: false,
            material_maps: false,
            ps2_accuracy: false,
            disint: Default::default(),
            zone_shader: p.shader.clone(),
            material_strength: 1.0,
            light_boost: [0.0; 4],
            scenery_bump: p.scenery_bump,
            scenery: p.scenery,
            scenery_furn: p.scenery_furn,
            scenery_wire: p.scenery_wire,
            wireframe: false,
            actor_pipeline: p.actor_pipeline,
            sky_pipeline: p.sky_pipeline,
            line_pipeline: p.line_pipeline,
            line_buf: None,
            lines: Vec::new(),
            world_pipelines: p.world_pipelines,
            world_bufs: [None, None],
            world_shapes: [Vec::new(), Vec::new()],
            texture_layout: p.texture_layout,
            sampler,
            uniforms,
            globals: globals.clone(),
            textures: vec![white; textures + 1],
            magenta,
            instances,
            cull,
            cpu_cull,
            cull_gpu: p.cull,
            inst_lights: geo.matrices.iter().map(|m| m.lights).collect(),
            spheres: geo.spheres.clone(),
            lamp_patch: HashMap::new(),
            lamps_wanted: None,
            lamps_last: Vec::new(),
            inst_placement: geo.inst_placement.clone(),
            camera_lists: geo.camera_lists.clone(),
            list_base: geo.list_base,
            leak: geo.leak.clone().map(leak::LeakState::new),
            camera_list: (0, None),
            variants: geo.variants.clone(),
            lights,
            light_keys: geo.light_keys.clone(),
            vertices: buffer("scenery vertices", v, wgpu::BufferUsages::VERTEX),
            indices: buffer("scenery indices", i, wgpu::BufferUsages::INDEX),
            draws: geo.draws.clone(),
            skin_pipeline: p.skin_pipeline,
            motion_target: None,
            motion_layout: p.motion_layout.clone(),
            motion_pipeline: p.motion_pipeline.clone(),
            motion_scenery_pipeline: p.motion_scenery_pipeline.clone(),
            motion_prev: None,
            parts_busy: f32::MIN,
            motion_last: std::cell::Cell::new((0.0, Mat4::IDENTITY)),
            motion_copied: std::cell::Cell::new(u64::MAX),
            shine_pipeline: p.shine_pipeline,
            shine_buf,
            shine_wrap_layout: p.shine_wrap_layout.clone(),
            refract_pipeline: p.refract_pipeline,
            globals_layout: p.globals_layout.clone(),
            sil_layout: p.sil_layout,
            sil_pipeline: p.sil_pipeline,
            shadows: None,
            world_depth: p.world_depth,
            char_depth: p.char_depth,
            char_erase: p.char_erase,
            char_shadows: false,
            near_focus: None,
            globals_plain: globals.clone(),
            world_shadow: None,
            world_off,
            probes,
            probes_off,
            shadow_src: Some((geo.cull.clone(), geo.matrices.clone())),
            shadow_cull: Default::default(),
            list_mask: None,
            ssao: None,
            grass: None,
            water: geo.water.clone(),
            levels: geo.levels.clone(),
            shore: geo.shore.clone(),
            reflections: None,
            water_rain: [0.0; 2],
            lamp_shadow: None,
            halo_sources: Vec::new(),
            lamp_off,
            clamp_sampler,
            shadow_level: 1.0,
            night: false,
            night_shadows: 0,
            room_light: None,
            room_casters: HashMap::new(),
            daylight: 1.0,
            refract_buf,
            refract_group,
            refract_copy: None,
            skin_solid_pipeline: p.skin_solid_pipeline,
            faded_pipeline: p.faded_pipeline,
            faded_clear_pipeline: p.faded_clear_pipeline,
            faded_buf,
            faded_group,
            faded_rt: None,
            blurfx: blurfx::BlurFx::new(device, p.color_format, SHINE_SLOTS),
            color_format: p.color_format,
            shine_tex: HashMap::new(),
            pose_layout: p.pose_layout,
            gear_default: gear_group(device, &p.gear_shine_layout, &gear_sampler, &gear_black, &gear_black_cube),
            gear_shine_layout: p.gear_shine_layout,
            gear_sampler,
            gear_black,
            gear_cube: None,
            gear_cube_tried: false,
            poses: Vec::new(),
            pose_gpu: None,
            pose_frame: 0,
            poses_up: false,
            anim: anim::GpuAnim::new(gpu),
            cloth: cloth::ClothGpu::new(gpu),
            models: HashMap::new(),
            builds: Vec::new(),
            budgeted,
            defer_faded: false,
            snaps: None,
            faded_slot: Default::default(),
            pending: std::collections::VecDeque::new(),
            bump_pending,
            geo_pending: None,
            mips_seq: 0,
            tex_bytes: (TEXTURE_BYTES.load(std::sync::atomic::Ordering::Relaxed), 0, 0),
            encode_gamma: !color_format.is_srgb(),
            clouds: None,
            view_height: 0,
            cloud_sky: Default::default(),
            fog_color: [0.55, 0.65, 0.8],
            clear_color: true,
            lighting: None,
            char_sun: std::cell::Cell::new(None),
            char_pivot: std::cell::Cell::new(None),
            points: points::Points::new(gpu),
            occl: occlusion::Occlusion::new(gpu),
            sub: None,
            furniture: Vec::new(),
            furn_base: None,
            furn_inst: Vec::new(),
            model_actors: HashMap::new(),
            links: geo.links.clone(),
            hidden: 0,
            link999_off: false,
            zone_keys: geo.light_keys.len(),
            area_keys: geo.area_keys.clone(),
            zone_areas: geo.area_keys.len(),
            area_lights: Vec::new(),
            areas,
            deltas_gpu: deltas,
            portrait_globals: Vec::new(),
            mirror_globals: Vec::new(),
            door_parts: geo.door_parts.clone(),
            door_bases: geo.door_bases.clone(),
            parts: vec![PartGpu::default(); PARTS],
            parts_gpu,
            now: 0.0,
            voyage: Mat4::IDENTITY,
            mod_clear: None,
            mod_ambient: None,
            clip: [0.0, 1.0],
            detail: cull::Detail::RETAIL,
            retail_reach: 0.0,
            actor_clip: 0.0,
        }
    }

    /// Scheduler op 0x0d (rotate) / 0x0c (translate) on door part `slot`: from its value now to `to` over `ticks`
    /// (FUN_100439c0 / FUN_10043bb0; angles wrapped to [-3.1415, 3.1415] as FUN_100acdb0 stores them).
    #[allow(clippy::approx_constant, reason = "FUN_100acdb0's truncated pi values, kept as written")]
    pub fn move_part(&mut self, gpu: &Gpu, slot: u32, rotate: bool, to: [f32; 3], ticks: f32) {
        let Some(p) = self.parts.get_mut(slot as usize) else { return };
        let now = self.now;
        let wrap = |a: f32| if (-3.1415..=3.1415).contains(&a) { a } else { a - (a / 6.283).round() * 6.283 };
        let to = if rotate { to.map(wrap) } else { to };
        let (from, dst, time) = if rotate {
            (&mut p.rot_from, &mut p.rot_to, &mut p.rot_time)
        } else {
            (&mut p.pos_from, &mut p.pos_to, &mut p.pos_time)
        };
        let cur = PartGpu::at(*from, *dst, *time, now);
        *from = [cur[0], cur[1], cur[2], 0.0];
        *dst = [to[0], to[1], to[2], 0.0];
        *time = [now, ticks.max(0.0), 0.0, 0.0];
        self.parts_busy = self.parts_busy.max(now + ticks.max(0.0));
        let at = slot as u64 * std::mem::size_of::<PartGpu>() as u64;
        gpu.queue.put(&self.parts_gpu, at, bytemuck::bytes_of(&*p));
    }

    /// Door part `slot`'s translation now (the door actor's +0x624 for its part 0).
    pub fn part_pos(&self, slot: u32) -> Option<[f32; 3]> {
        let p = self.parts.get(slot as usize)?;
        Some(PartGpu::at(p.pos_from, p.pos_to, p.pos_time, self.now))
    }

    /// Door `door`'s parts in the world as drawn now (FUN_100acef0: base * T(t) * Rx * Ry * Rz, as vs_main).
    pub fn door_frames(&self, door: u32) -> Option<Vec<Mat4>> {
        let (slots, bases) = (self.door_parts.get(&door)?, self.door_bases.get(&door)?);
        let frames = slots.iter().zip(bases).filter_map(|(&s, base)| {
            let p = self.parts.get(s as usize)?;
            let a = PartGpu::at(p.rot_from, p.rot_to, p.rot_time, self.now);
            let t = PartGpu::at(p.pos_from, p.pos_to, p.pos_time, self.now);
            Some(
                *base
                    * Mat4::from_translation(t.into())
                    * Mat4::from_rotation_x(a[0])
                    * Mat4::from_rotation_y(a[1])
                    * Mat4::from_rotation_z(a[2]),
            )
        });
        Some(frames.collect())
    }

    /// Area 4ccs by slot - 1 (zone's, then the shown sub-area's).
    pub fn area_keys(&self) -> &[u32] {
        &self.area_keys
    }

    /// This frame's lighting per area slot - 1 (None: no environment, lit as the zone).
    pub fn set_area_lights(&mut self, lights: Vec<Option<crate::dat::weather::Lighting>>) {
        self.area_lights = lights;
    }

    /// FUN_10179390: the camera list the eye's probe found (MZB offset, 0 none; Ground::camera_list). While one is in
    /// force the zone's scenery draws only its placements (FUN_1017b510; door groups and a sub-area's scenery always).
    /// `far` (ours, Draw Distance past Retail): beyond that distance, where retail draws nothing, the unlisted
    /// placements draw too, but of a variant group (ZoneScene::variant_groups) only its simplest mesh, and none when
    /// the list holds another of its variants: two variants at one spot fight for depth.
    pub fn set_camera_list(&mut self, gpu: &Gpu, list: u32, far: Option<f32>) {
        let same = |a: Option<f32>, b: Option<f32>| match (a, b) {
            (Some(a), Some(b)) => (a - b).abs() <= a.max(b) * 0.01,
            (a, b) => a.is_none() && b.is_none(),
        };
        if list == self.camera_list.0 && same(far, self.camera_list.1) {
            return;
        }
        self.camera_list = (list, far);
        // FUN_1017b510: a list holds only its own MZB's slot; a voyage's world (placements before list_base) is
        // drawn whole.
        let base = self.list_base;
        if let Some(l) = &mut self.leak {
            let whole: Option<Vec<u32>> =
                self.camera_lists.get(&list).map(|l| (0..base).chain(l.iter().copied()).collect());
            l.set_list(whole.as_deref());
        }
        let mask = match self.camera_lists.get(&list) {
            Some(l) => {
                let listed: std::collections::HashSet<u32> = l.iter().copied().collect();
                let variant = |p: u32| self.variants.get(p as usize).copied().flatten();
                let groups: std::collections::HashSet<u32> =
                    l.iter().filter_map(|&p| variant(p)).map(|v| v.0).collect();
                let allowed: Vec<bool> =
                    self.inst_placement.iter().map(|p| *p == u32::MAX || *p < base || listed.contains(p)).collect();
                let beyond: Vec<bool> = match far {
                    Some(_) => self
                        .inst_placement
                        .iter()
                        .map(|&p| {
                            p >= base
                                && !listed.contains(&p)
                                && variant(p).is_none_or(|(g, simplest)| simplest && !groups.contains(&g))
                        })
                        .collect(),
                    None => Vec::new(),
                };
                Some((allowed, beyond, far.unwrap_or(0.0)))
            }
            None => None,
        };
        let view = mask.as_ref().map(|(a, b, r)| (a.as_slice(), b.as_slice(), *r));
        if let Some(c) = self.cull.as_mut() {
            c.set_mask(gpu, view);
        }
        if let Some(c) = &self.cpu_cull {
            c.set_mask(view);
        }
        // The world shadows' culling takes the same list (made later, it takes it then); shown_key redraws them.
        if let Some(Some(c)) = self.shadow_cull.get() {
            c.set_mask(view);
        }
        self.list_mask = mask;
    }

    /// Ours (the Lamp Lights setting, client/lamps.rs): the lamps' lights (position, table slot) go into the free light
    /// slots of the zone instances near them, nearest first; an empty list puts the instances' back. Waits for a
    /// streamed zone's geometry.
    pub fn set_lamps(&mut self, gpu: &Gpu, lamps: &[(Vec3, u32)]) {
        self.lamps_wanted = Some(lamps.to_vec());
        if self.geo_pending.is_none() {
            self.apply_lamps(gpu);
        }
    }

    fn apply_lamps(&mut self, gpu: &Gpu) {
        let Some(lamps) = self.lamps_wanted.take() else { return };
        let next = lamp_slots(&self.inst_lights, &self.spheres, &lamps);
        let full = self
            .inst_lights
            .iter()
            .zip(&self.spheres)
            .filter(|(own, s)| {
                !own.contains(&0)
                    && lamps.iter().any(|(p, _)| p.distance(Vec3::new(s[0], s[1], s[2])) - s[3] < LAMP_REACH)
            })
            .count();
        // A sub-area's instances (its buffer) take them the same way.
        if let Some(sub) = &mut self.sub {
            let snext = lamp_slots(&sub.inst_lights, &sub.spheres, &lamps);
            let put = |i: u32, l: &[u32; 4]| {
                gpu.queue.put(&sub.instances, i as u64 * INSTANCE_BYTES + 64, bytemuck::cast_slice(l));
                if let Some(c) = &sub.cpu_cull {
                    c.patch(i as u64 * INSTANCE_BYTES + 64, bytemuck::cast_slice(l));
                }
            };
            for (&i, l) in snext.iter().filter(|(i, l)| sub.lamp_patch.get(i) != Some(*l)) {
                put(i, l);
            }
            for &i in sub.lamp_patch.keys().filter(|i| !snext.contains_key(i)) {
                if let Some(own) = sub.inst_lights.get(i as usize) {
                    put(i, own);
                }
            }
            log::info!("lamps: {} sub-area instances lit by lamps", snext.len());
            sub.lamp_patch = snext;
        }
        log::info!(
            "lamps: {} lamp lights on {} instances; {full} near a lamp have no free slot",
            lamps.len(),
            next.len()
        );
        self.lamps_last = lamps;
        let put = |i: u32, l: &[u32; 4]| {
            gpu.queue.put(&self.instances, i as u64 * INSTANCE_BYTES + 64, bytemuck::cast_slice(l));
            if let Some(c) = &self.cpu_cull {
                c.patch(i as u64 * INSTANCE_BYTES + 64, bytemuck::cast_slice(l));
            }
        };
        for (&i, l) in &next {
            if self.lamp_patch.get(&i) != Some(l)
                && !self.links.iter().any(|(k, link, _)| *k == i && *link == self.hidden)
            {
                put(i, l);
            }
        }
        for &i in self.lamp_patch.keys().filter(|i| !next.contains_key(i)) {
            if let Some(own) = self.inst_lights.get(i as usize) {
                put(i, own);
            }
        }
        self.lamp_patch = next;
        // The slot leak writes its instances again over the new patch.
        if let Some(l) = &mut self.leak {
            l.written.clear();
        }
    }

    /// The point-light slot leak (render/leak.rs) for this frame's view: the instances of placements with 'c' refs
    /// take the slots their draw order leaves them, over the lamps' patch where that is off. Waits for a streamed
    /// zone's geometry.
    pub fn update_leak(&mut self, gpu: &Gpu, camera: &Camera, aspect: f32) {
        if self.geo_pending.is_some() {
            return;
        }
        let Some(l) = &self.leak else { return };
        let view = leak::View {
            view_proj: camera.view_proj(aspect),
            eye: camera.eye,
            far: self.clip[0],
            k: self.clip[1],
            voyage: self.voyage,
            detail: self.detail,
        };
        let hidden = |i: u32| self.links.iter().any(|(k, link, _)| *k == i && *link == self.hidden);
        let next = l.resolve(&view, hidden);
        let mut writes = Vec::new();
        for (&i, slots) in &next {
            let own = self.inst_lights.get(i as usize).copied().unwrap_or([0; 4]);
            let v = with_lamps(*slots, own, self.lamp_patch.get(&i).copied());
            if l.written.get(&i) != Some(&v) && !hidden(i) {
                writes.push((i, v));
            }
        }
        for (i, v) in &writes {
            gpu.queue.put(&self.instances, *i as u64 * INSTANCE_BYTES + 64, bytemuck::cast_slice(v));
            if let Some(c) = &self.cpu_cull {
                c.patch(*i as u64 * INSTANCE_BYTES + 64, bytemuck::cast_slice(v));
            }
        }
        if let Some(l) = &mut self.leak {
            l.written.extend(writes);
        }
    }

    /// A sub-area's scenery replaces the loaded one (FUN_101787c0 state 2); `light_keys` is the zone's table with
    /// the sub-area's keys after it. The stand-ins for `link` hide once it is on the GPU (FUN_1017a630).
    pub fn set_sub(
        &mut self,
        gpu: &Gpu,
        link: u32,
        geo: &ZoneGeometry,
        textures: Vec<crate::dat::zone::Texture>,
        light_keys: Vec<u32>,
    ) {
        // Furniture textures sit after the zone's; no Mog House has a sub-area.
        self.clear_furniture();
        self.clear_sub();
        let device = &gpu.device;
        let buffer = |label, bytes: &[u8], usage| {
            let b = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (bytes.len() as u64).max(4),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.queue.put(&b, 0, bytes);
            b
        };
        let [v, i, m] = geo.parts();
        let tex_base = self.textures.len();
        let white = self.textures[0].clone();
        self.textures.extend(std::iter::repeat_n(white, textures.len()));
        self.pending.extend(textures.into_iter().enumerate().map(|(k, t)| (tex_base + k, t, None)));
        let texture = |t: usize| match t {
            0 => 0,
            t if t > ZONE_TEXTURE => t - ZONE_TEXTURE,
            t => tex_base + t - 1,
        };
        let draws = geo
            .draws
            .iter()
            .map(|d| Draw {
                texture: texture(d.texture),
                instances: d.instances.clone(),
                mirrored: d.mirrored.clone(),
                ..*d
            })
            .collect();
        let instances = buffer(
            "sub-area instances",
            m,
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        );
        let cull = cull::Cull::new(gpu, self.cull_gpu.as_ref().map(|c| &c.0), &geo.cull, &instances);
        let cpu_cull = cull.is_none().then(|| cull::CpuCull::from_arc(gpu, geo.cull.clone(), &geo.matrices)).flatten();
        self.sub = Some(SubGeometry {
            vertices: buffer("sub-area vertices", v, wgpu::BufferUsages::VERTEX),
            indices: buffer("sub-area indices", i, wgpu::BufferUsages::INDEX),
            instances,
            cull,
            cpu_cull,
            shadow_src: Some((geo.cull.clone(), geo.matrices.clone())),
            shadow_cull: Default::default(),
            draws,
            tex_base,
            link,
            shown: false,
            inst_lights: geo.matrices.iter().map(|m| m.lights).collect(),
            spheres: geo.spheres.clone(),
            lamp_patch: HashMap::new(),
        });
        self.light_keys = light_keys;
        // The lamps in force reach the new interior's instances too.
        if self.lamps_wanted.is_none() && !self.lamps_last.is_empty() {
            self.lamps_wanted = Some(self.lamps_last.clone());
        }
        if self.geo_pending.is_none() {
            self.apply_lamps(gpu);
        }
        self.area_keys = geo.area_keys.clone();
        // Offscreen renderers take everything at once.
        if !self.budgeted {
            for (slot, t, _) in std::mem::take(&mut self.pending) {
                self.put_texture(gpu, slot, &t);
            }
            self.hide_links(gpu, link);
            if let Some(s) = &mut self.sub {
                s.shown = true;
            }
        }
    }

    /// Mog House furniture replaces the set before it: each model file is its geometry with its textures
    /// (names repeat across files), drawn once all of the set's textures are up.
    pub fn set_furniture(
        &mut self,
        gpu: &Gpu,
        files: Vec<(std::sync::Arc<ZoneGeometry>, Vec<crate::dat::zone::Texture>)>,
    ) {
        self.clear_furniture();
        let device = &gpu.device;
        let buffer = |label, bytes: &[u8], usage| {
            let b = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (bytes.len() as u64).max(4),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.queue.put(&b, 0, bytes);
            b
        };
        self.furn_base = Some(self.textures.len());
        let lights = furniture_lights(&self.light_keys);
        for (geo, textures) in files {
            let [v, i, _] = geo.parts();
            let inst: Vec<Instance> = geo.matrices.iter().map(|m| Instance { lights, ..*m }).collect();
            let tex_base = self.textures.len();
            let white = self.textures[0].clone();
            self.textures.extend(std::iter::repeat_n(white, textures.len()));
            self.pending.extend(textures.into_iter().enumerate().map(|(k, t)| (tex_base + k, t, None)));
            let texture = |t: usize| match t {
                0 => 0,
                t if t > ZONE_TEXTURE => t - ZONE_TEXTURE,
                t => tex_base + t - 1,
            };
            let draws = geo
                .draws
                .iter()
                .map(|d| Draw {
                    texture: texture(d.texture),
                    instances: d.instances.clone(),
                    mirrored: d.mirrored.clone(),
                    ..*d
                })
                .collect();
            self.furniture.push(SubGeometry {
                vertices: buffer("furniture vertices", v, wgpu::BufferUsages::VERTEX),
                indices: buffer("furniture indices", i, wgpu::BufferUsages::INDEX),
                instances: buffer("furniture instances", bytemuck::cast_slice(&inst), wgpu::BufferUsages::VERTEX),
                // A few pieces that layout mode moves: drawn unculled.
                cull: None,
                cpu_cull: None,
                shadow_src: None,
                shadow_cull: Default::default(),
                draws,
                tex_base,
                link: 0,
                shown: false,
                inst_lights: Vec::new(),
                spheres: Vec::new(),
                lamp_patch: HashMap::new(),
            });
            self.furn_inst.push(inst);
        }
        if !self.budgeted {
            let base = self.furn_base.unwrap_or(0);
            let (now, keep): (Vec<_>, Vec<_>) =
                std::mem::take(&mut self.pending).into_iter().partition(|p| p.0 >= base);
            self.pending = keep.into();
            for (slot, t, _) in now {
                self.put_texture(gpu, slot, &t);
            }
            for f in &mut self.furniture {
                f.shown = true;
            }
        }
    }

    /// The overlay lines (pairs of ends); written only when they change.
    pub fn set_lines(&mut self, gpu: &Gpu, mut lines: Vec<LineVertex>) {
        if !self.encode_gamma {
            for v in &mut lines {
                for c in &mut v.color[..3] {
                    *c = c.powf(2.2);
                }
            }
        }
        if lines == self.lines {
            return;
        }
        if !lines.is_empty() {
            if self.line_buf.as_ref().is_none_or(|b| b.1 < lines.len()) {
                let cap = lines.len().next_power_of_two().max(256);
                let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("lines"),
                    size: (cap * std::mem::size_of::<LineVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.line_buf = Some((buf, cap));
            }
            if let Some((buf, _)) = &self.line_buf {
                gpu.queue.put(buf, 0, bytemuck::cast_slice(&lines));
            }
        }
        self.lines = lines;
    }

    /// The Lua mods' world shapes: line pairs and triangles (gamma-space colours); written only when they change.
    pub fn set_world_shapes(&mut self, gpu: &Gpu, mut shapes: [Vec<LineVertex>; 2]) {
        if !self.encode_gamma {
            for v in shapes.iter_mut().flatten() {
                for c in &mut v.color[..3] {
                    *c = c.powf(2.2);
                }
            }
        }
        for (k, list) in shapes.into_iter().enumerate() {
            if list == self.world_shapes[k] {
                continue;
            }
            if !list.is_empty() {
                if self.world_bufs[k].as_ref().is_none_or(|b| b.1 < list.len()) {
                    let cap = list.len().next_power_of_two().max(256);
                    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("world shapes"),
                        size: (cap * std::mem::size_of::<LineVertex>()) as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    self.world_bufs[k] = Some((buf, cap));
                }
                if let Some((buf, _)) = &self.world_bufs[k] {
                    gpu.queue.put(buf, 0, bytemuck::cast_slice(&list));
                }
            }
            self.world_shapes[k] = list;
        }
    }

    /// The Lua mods' world shapes over the finished scene, behind what stands in front of them.
    pub fn render_world_shapes(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) {
        if self.world_shapes.iter().all(|s| s.is_empty()) {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("world shapes"),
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
        });
        pass.set_bind_group(0, &self.globals, &[]);
        // Triangles first, so outlines draw over their fills.
        for k in [1, 0] {
            if let (Some((buf, _)), false) = (self.world_bufs[k].as_ref(), self.world_shapes[k].is_empty()) {
                pass.set_pipeline(&self.world_pipelines[k]);
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..self.world_shapes[k].len() as u32, 0..1);
            }
        }
    }

    /// The overlay over the finished scene (after effects); uses this frame's globals from render().
    pub fn render_lines(&self, encoder: &mut wgpu::CommandEncoder, color: &wgpu::TextureView) {
        let Some((buf, _)) = self.line_buf.as_ref().filter(|_| !self.lines.is_empty()) else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lines"),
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
        pass.set_pipeline(&self.line_pipeline);
        pass.set_bind_group(0, &self.globals, &[]);
        pass.set_vertex_buffer(0, buf.slice(..));
        pass.draw(0..self.lines.len() as u32, 0..1);
    }

    pub fn clear_furniture(&mut self) {
        if let Some(base) = self.furn_base.take() {
            self.textures.truncate(base);
            self.pending.retain(|p| p.0 < base);
            self.furniture.clear();
            self.furn_inst.clear();
        }
    }

    /// A piece moved in place (layout mode): the instance of furniture file `file` drawn with `old` takes `new`.
    pub fn move_furniture(&mut self, gpu: &Gpu, file: usize, old: Mat4, new: Mat4) {
        let (Some(f), Some(list)) = (self.furniture.get(file), self.furn_inst.get_mut(file)) else { return };
        let old = old.to_cols_array_2d();
        let Some(i) = list.iter().position(|x| x.model == old) else { return };
        list[i].model = new.to_cols_array_2d();
        gpu.queue.put(&f.instances, i as u64 * INSTANCE_BYTES, bytemuck::bytes_of(&list[i]));
    }

    /// A ship's model goes up at `matrix`, lit as furniture (the zone's 'l_01' only), area 0, drawn at any distance.
    pub fn set_model_actor(
        &mut self,
        gpu: &Gpu,
        id: u32,
        geo: &ZoneGeometry,
        textures: Vec<crate::dat::zone::Texture>,
        matrix: Mat4,
    ) {
        let device = &gpu.device;
        let buffer = |label, bytes: &[u8], usage| {
            let b = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (bytes.len() as u64).max(4),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.queue.put(&b, 0, bytes);
            b
        };
        let [v, i, _] = geo.parts();
        let inst = Instance {
            model: matrix.to_cols_array_2d(),
            lights: furniture_lights(&self.light_keys),
            area: [0; 4],
            band: [0.0; 4],
        };
        let white = self.textures[0].clone();
        let n = textures.len();
        self.model_actors.insert(
            id,
            ModelGeo {
                vertices: buffer("ship vertices", v, wgpu::BufferUsages::VERTEX),
                indices: buffer("ship indices", i, wgpu::BufferUsages::INDEX),
                instances: buffer("ship instance", bytemuck::bytes_of(&inst), wgpu::BufferUsages::VERTEX),
                draws: geo.draws.iter().map(|d| Draw { instances: 0..1, mirrored: 1..1, ..d.clone() }).collect(),
                inst,
                textures: vec![white; n + 1],
                pending: textures.into_iter().enumerate().map(|(k, t)| (k + 1, t, None)).collect(),
                mips: 0,
                up: false,
                shown: false,
            },
        );
    }

    /// A ship moved or turned, shown or hidden.
    pub fn move_model_actor(&mut self, gpu: &Gpu, id: u32, matrix: Mat4, shown: bool) {
        let Some(m) = self.model_actors.get_mut(&id) else { return };
        m.shown = shown;
        let model = matrix.to_cols_array_2d();
        if m.inst.model != model {
            m.inst.model = model;
            gpu.queue.put(&m.instances, 0, bytemuck::bytes_of(&m.inst));
        }
    }

    pub fn remove_model_actor(&mut self, id: u32) {
        self.model_actors.remove(&id);
    }

    /// The sub-area goes (FUN_10178ac0). Its stand-ins stay hidden: unloading does not run FUN_1017a630 again.
    pub fn clear_sub(&mut self) {
        if let Some(s) = self.sub.take() {
            self.textures.truncate(s.tex_base);
            self.pending.retain(|p| p.0 < s.tex_base);
            self.light_keys.truncate(self.zone_keys);
            self.area_keys.truncate(self.zone_areas);
        }
    }

    /// FUN_1017a590: the link-999 placements (a nation house's ceiling) shown or not.
    pub fn show_link999(&mut self, gpu: &Gpu, shown: bool) {
        if shown != self.link999_off {
            return;
        }
        for (i, _, inst) in self.links.iter().filter(|x| x.1 == 999) {
            let v = if shown { *inst } else { Instance::zeroed() };
            gpu.queue.put(&self.instances, *i as u64 * INSTANCE_BYTES, bytemuck::bytes_of(&v));
            if let Some(c) = &self.cpu_cull {
                c.patch(*i as u64 * INSTANCE_BYTES, bytemuck::bytes_of(&v));
            }
        }
        self.link999_off = !shown;
    }

    /// FUN_1017a630: zone instances whose link is `link` draw nothing, the others as built.
    fn hide_links(&mut self, gpu: &Gpu, link: u32) {
        if link == self.hidden {
            return;
        }
        for (i, l, inst) in &self.links {
            if *l == link || *l == self.hidden {
                let lights = self.lamp_patch.get(i).copied().unwrap_or(inst.lights);
                let v = if *l == link { Instance::zeroed() } else { Instance { lights, ..*inst } };
                gpu.queue.put(&self.instances, *i as u64 * INSTANCE_BYTES, bytemuck::bytes_of(&v));
                if let Some(c) = &self.cpu_cull {
                    c.patch(*i as u64 * INSTANCE_BYTES, bytemuck::bytes_of(&v));
                }
            }
        }
        self.hidden = link;
        // The slot leak writes its instances again over the restored ones.
        if let Some(l) = &mut self.leak {
            l.written.clear();
        }
    }

    fn put_texture(&mut self, gpu: &Gpu, slot: usize, t: &crate::dat::zone::Texture) {
        let (view, seq) = upload_texture_seq(gpu, t, true);
        self.set_texture(gpu, slot, t, &view, seq);
    }

    fn set_texture(
        &mut self,
        gpu: &Gpu,
        slot: usize,
        t: &crate::dat::zone::Texture,
        view: &wgpu::TextureView,
        seq: u64,
    ) {
        self.textures[slot] =
            material_bind_group(gpu, &self.texture_layout, &self.sampler, view, t.material.as_deref());
        self.mips_seq = self.mips_seq.max(seq);
        self.tex_bytes.1 += (t.width * t.height * 4) as u64;
        self.tex_bytes.2 += 1;
    }

    fn log_textures(&self) {
        let (before, rgba, n) = self.tex_bytes;
        if n > 0 {
            let now = TEXTURE_BYTES.load(std::sync::atomic::Ordering::Relaxed);
            log::info!(
                "zone textures: {n} on the GPU with mips ({:.1} MB; plain RGBA without mips was {:.1} MB)",
                now.saturating_sub(before) as f32 / 1e6,
                rgba as f32 / 1e6
            );
        }
    }

    /// One frame's copies (Gpu::begin_uploads set the room): a streamed zone's geometry and textures, then the
    /// models actors are waiting for, each piece by piece.
    pub fn upload_step(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder) {
        self.anim.upload_keys(gpu, encoder, false);
        if let Some((geo, mut at)) = self.geo_pending.take() {
            let parts = geo.parts();
            let bufs = [&self.vertices, &self.indices, &self.instances];
            let mut start = 0u64;
            for (k, part) in parts.iter().enumerate() {
                let len = part.len() as u64;
                // `at >= start`: a part the budget stopped inside leaves `at` short of the next part's start.
                if at >= start && at < start + len {
                    let mut local = at - start;
                    upload::buffer_step(gpu, bufs[k], part, &mut local);
                    at = start + local;
                }
                start += len;
            }
            crate::client::perf::note(|| format!("zone geometry {at} / {start} bytes"));
            if at < start {
                self.geo_pending = Some((geo, at));
            } else {
                self.apply_lamps(gpu);
            }
        }
        let had = !self.pending.is_empty();
        while gpu.upload_room() > 0
            && let Some((_, t, up)) = self.pending.front_mut()
        {
            let up = up.get_or_insert_with(|| upload::TexUp::new(gpu, t, true));
            let Some(seq) = up.step(gpu, t, false) else { break };
            let view = up.texture.create_view(&Default::default());
            let (slot, t, _) = self.pending.pop_front().unwrap();
            self.set_texture(gpu, slot, &t, &view, seq);
        }
        if had {
            crate::client::perf::note(|| format!("zone textures, {} left", self.pending.len()));
            if self.pending.is_empty() {
                self.log_textures();
            }
        }
        while gpu.upload_room() > 0
            && let Some((_, t, up)) = self.bump_pending.front_mut()
        {
            let up = up.get_or_insert_with(|| upload::TexUp::new(gpu, t, false));
            let Some(seq) = up.step(gpu, t, false) else { break };
            let view = up.texture.create_view(&Default::default());
            let (slot, _, _) = self.bump_pending.pop_front().unwrap();
            self.bump_groups[slot] = view_bind_group(gpu, &self.texture_layout, &self.sampler, &view);
            self.mips_seq = self.mips_seq.max(seq);
        }
        let sub_up = self
            .sub
            .as_ref()
            .filter(|s| {
                !s.shown
                    && self.geo_pending.is_none()
                    && !self.pending.iter().any(|p| p.0 >= s.tex_base)
                    && gpu.mips_done() >= self.mips_seq
            })
            .map(|s| s.link);
        if let Some(link) = sub_up {
            self.hide_links(gpu, link);
            if let Some(s) = &mut self.sub {
                s.shown = true;
            }
        }
        for m in self.model_actors.values_mut() {
            while gpu.upload_room() > 0
                && let Some((_, t, up)) = m.pending.front_mut()
            {
                let up = up.get_or_insert_with(|| upload::TexUp::new(gpu, t, true));
                let Some(seq) = up.step(gpu, t, false) else { break };
                let view = up.texture.create_view(&Default::default());
                let (slot, t, _) = m.pending.pop_front().unwrap();
                m.textures[slot] =
                    material_bind_group(gpu, &self.texture_layout, &self.sampler, &view, t.material.as_deref());
                m.mips = m.mips.max(seq);
            }
            m.up = m.pending.is_empty() && gpu.mips_done() >= m.mips;
        }
        if let Some(base) = self.furn_base
            && self.furniture.iter().any(|f| !f.shown)
            && self.geo_pending.is_none()
            && !self.pending.iter().any(|p| p.0 >= base)
            && gpu.mips_done() >= self.mips_seq
        {
            for f in &mut self.furniture {
                f.shown = true;
            }
        }
        let mut i = 0;
        while i < self.builds.len() && gpu.upload_room() > 0 {
            if self.build_step(gpu, i) {
                let (key, b) = self.builds.remove(i);
                self.models.insert(key, (b.ch, b.actor));
            } else {
                i += 1;
            }
        }
    }

    /// All of a streamed zone is on the GPU with its mips.
    pub fn ready(&self, gpu: &Gpu) -> bool {
        self.geo_pending.is_none()
            && self.pending.is_empty()
            && self.bump_pending.is_empty()
            && gpu.mips_done() >= self.mips_seq
    }

    /// Streams `ch`'s textures into `actor` under the frame's upload budget; returns true once all textures are queued.
    fn step_actor_textures(
        texture_layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        gpu: &Gpu,
        ch: &crate::dat::character::Character,
        actor: &mut ActorGpu,
        tex: &mut usize,
        cur: &mut Option<upload::TexUp>,
    ) -> bool {
        while *tex < ch.textures.len() && gpu.upload_room() > 0 {
            let t = &ch.textures[*tex];
            let up = cur.get_or_insert_with(|| upload::TexUp::new(gpu, t, true));
            let Some(seq) = up.step(gpu, t, false) else { return false };
            let view = up.texture.create_view(&Default::default());
            if actor.env.is_none() && ch.env.as_ref() == Some(&t.name) {
                actor.env = Some(view.clone());
            }
            actor.textures[*tex + 1] = material_bind_group(gpu, texture_layout, sampler, &view, t.material.as_deref());
            actor.mips = actor.mips.max(seq);
            *cur = None;
            *tex += 1;
        }
        *tex == ch.textures.len()
    }

    /// A model's next pieces: its animations (copied by the posing pass), its skinned vertices, its textures.
    fn build_step(&mut self, gpu: &Gpu, i: usize) -> bool {
        let b = &mut self.builds[i].1;
        if !b.registered {
            self.anim.register(&b.ch);
            b.registered = true;
        }
        let b = &mut self.builds[i].1;
        let skin = b.actor.skin.as_ref().unwrap();
        if !upload::buffer_step(gpu, &skin.vertices, bytemuck::cast_slice(&b.mesh.verts), &mut b.vert_at) {
            return false;
        }
        let tex_done = Self::step_actor_textures(
            &self.texture_layout,
            &self.sampler,
            gpu,
            &b.ch,
            &mut b.actor,
            &mut b.tex,
            &mut b.cur,
        );
        tex_done && self.anim.ready(&b.ch)
    }

    /// An actor skinned on the GPU: its bind-pose corners (SkinMesh) and textures go up once per model.
    pub fn new_skinned(&self, gpu: &Gpu, ch: &crate::dat::character::Character) -> ActorGpu {
        let mut a = self.new_actor(gpu, ch);
        let mesh = ch.skin.clone().unwrap_or_else(|| std::sync::Arc::new(SkinMesh::build(ch)));
        a.draws = mesh
            .groups
            .iter()
            .map(|(tex, r, wep)| (a.slot.get(tex.as_str()).copied().unwrap_or(0), r.clone(), *wep))
            .collect();
        let vertices = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skinned actor"),
            contents: bytemuck::cast_slice(&mesh.verts),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE,
        });
        a.skin = Some(Skinned {
            vertices,
            shine: Default::default(),
            bones: mesh.bones,
            cloth: mesh.cloth,
            sim: mesh.sim.clone(),
            offset: 0,
            frame: u64::MAX,
            prev_offset: None,
        });
        a
    }

    fn actor_shell(
        &self,
        gpu: &Gpu,
        ch: &crate::dat::character::Character,
        skin: Option<Skinned>,
        draws: Vec<(usize, std::ops::Range<u32>, u8)>,
        hidden_weps: u16,
    ) -> ActorGpu {
        let mut slot = HashMap::new();
        for (i, t) in ch.textures.iter().enumerate() {
            slot.entry(t.name.clone()).or_insert(i + 1);
        }
        let instance = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("actor instance"),
            size: INSTANCE_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        ActorGpu {
            faded_pending: Default::default(),
            textures: vec![self.magenta.clone(); ch.textures.len() + 1],
            slot,
            vertices: None,
            draws,
            instance,
            hidden_weps,
            shine: None,
            refract: None,
            skin,
            alpha: 1.0,
            shadow_off: false,
            tint: [1.0; 3],
            flash: [0.0, 1.0],
            lights: [0; 4],
            area: 0,
            bg_lit: false,
            blur: None,
            cloth: Vec::new(),
            cloth_state: Default::default(),
            mips: 0,
            origin: Vec3::ZERO,
            screen: None,
            lamp_mask: 0,
            pose_key: 0,
            near_caster: false,
            env: None,
            dis: None,
            env_group: Default::default(),
        }
    }

    /// A skinned actor of a model. A new model goes up over the next frames under the copy budget; None until
    /// then (the actor is not drawn).
    pub fn skinned_actor(
        &mut self,
        gpu: &Gpu,
        ch: &std::sync::Arc<crate::dat::character::Character>,
    ) -> Option<ActorGpu> {
        let key = std::sync::Arc::as_ptr(ch) as usize;
        if let Some(m) = self.models.get(&key) {
            return Some(m.1.clone());
        }
        if !self.builds.iter().any(|(k, _)| *k == key) {
            let mesh = ch.skin.clone().unwrap_or_else(|| std::sync::Arc::new(SkinMesh::build(ch)));
            let mut slot = HashMap::new();
            for (i, t) in ch.textures.iter().enumerate() {
                slot.entry(t.name.clone()).or_insert(i + 1);
            }
            let draws = mesh
                .groups
                .iter()
                .map(|(tex, r, wep)| (slot.get(tex.as_str()).copied().unwrap_or(0), r.clone(), *wep))
                .collect();
            let size = (std::mem::size_of_val(mesh.verts.as_slice()) as u64).max(4);
            let vertices = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("skinned actor"),
                size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let actor = self.actor_shell(
                gpu,
                ch,
                Some(Skinned {
                    vertices,
                    shine: Default::default(),
                    bones: mesh.bones,
                    cloth: mesh.cloth,
                    sim: mesh.sim.clone(),
                    offset: 0,
                    frame: u64::MAX,
                    prev_offset: None,
                }),
                draws,
                ch.init_hidden_mask(),
            );
            self.builds
                .push((key, Build { ch: ch.clone(), mesh, actor, registered: false, vert_at: 0, tex: 0, cur: None }));
        }
        None
    }

    /// Starts a budgeted texture upload for a CPU-skinned `ActorGpu` (SelectScene streaming).
    pub fn begin_actor(&self, gpu: &Gpu, ch: &crate::dat::character::Character) -> ActorUpload {
        ActorUpload { actor: self.actor_shell(gpu, ch, None, Vec::new(), 0), tex: 0, cur: None }
    }

    /// Advances a budgeted CPU-skinned `ActorUpload` under the frame's upload budget; true when all textures are queued.
    pub fn step_actor(&self, gpu: &Gpu, ch: &crate::dat::character::Character, up: &mut ActorUpload) -> bool {
        Self::step_actor_textures(&self.texture_layout, &self.sampler, gpu, ch, &mut up.actor, &mut up.tex, &mut up.cur)
    }

    /// Starts this frame's poses; skinned actors not posed again are not drawn.
    pub fn begin_poses(&mut self) {
        self.poses.clear();
        self.pose_frame += 1;
        self.poses_up = false;
        self.anim.begin();
        self.cloth.begin();
    }

    /// Queues a skinned actor posed on the GPU from its motion queues' layers (render/anim.rs), and its placement.
    pub fn pose_actor_gpu(
        &mut self,
        actor: &mut ActorGpu,
        ch: &std::sync::Arc<crate::dat::character::Character>,
        layers: &[anim::JobLayer],
        over: [f32; 2],
        model: Mat4,
        look: Option<anim::HeadLook>,
        grips: &[(u16, u16)],
    ) {
        if actor.skin.is_none() {
            return;
        }
        self.pose_actor(actor, &[], model);
        actor.pose_key = pose_key(ch, layers, over, model, look, grips, actor.hidden_weps);
        if let Some(skin) = &actor.skin {
            let out = skin.offset / 16 + POSE_HEAD as u32;
            // A pose still waiting for a motion file is never the same twice.
            if !self.anim.job(ch, layers, over, out, look, grips) {
                actor.pose_key = actor.pose_key.wrapping_mul(31).wrapping_add(self.pose_frame);
            }
        }
    }

    /// Queues a skinned actor's bones (world transforms from character::pose) and placement.
    pub fn pose_actor(&mut self, actor: &mut ActorGpu, bones: &[crate::dat::character::BoneXf], model: Mat4) {
        let alpha = actor.alpha.clamp(0.0, 1.0);
        let tint = actor.tint;
        let flash = actor.flash;
        let area = match self.area_keys.iter().position(|&k| k == actor.area) {
            Some(s) if actor.area != 0 => (s + 1) as f32,
            _ => 0.0,
        } + if actor.bg_lit { 65536.0 } else { 0.0 }
            + if actor.blur.is_some() { 131072.0 } else { 0.0 };
        actor.origin = model.w_axis.truncate();
        let Some(skin) = actor.skin.as_mut() else { return };
        while !self.poses.len().is_multiple_of(16) {
            self.poses.push([0.0; 4]);
        }
        skin.prev_offset = (skin.frame.wrapping_add(1) == self.pose_frame).then_some(skin.offset);
        skin.offset = (self.poses.len() * 16) as u32;
        skin.frame = self.pose_frame;
        self.poses.extend(model.to_cols_array_2d());
        self.poses.push([alpha, flash[0], flash[1], f32::from_bits(u32::from_le_bytes(actor.lights))]);
        self.poses.push([area, tint[0], tint[1], tint[2]]);
        self.poses.push([0.0; 4]);
        for i in 0..skin.bones {
            let b = bones.get(i).copied().unwrap_or(crate::dat::character::BoneXf::IDENTITY);
            self.poses.push(b.q.to_array());
            self.poses.push(b.t.extend(0.0).to_array());
            self.poses.push(b.s.extend(0.0).to_array());
        }
        self.poses.push([0.0, 0.0, 0.0, 1.0]);
        self.poses.push([0.0; 4]);
        self.poses.push([1.0, 1.0, 1.0, 0.0]);
        // Unset particles (w 0) draw skinned.
        let n = skin.cloth * 2;
        self.poses.extend(actor.cloth.iter().copied().chain(std::iter::repeat([0.0; 4])).take(n));
    }

    /// The actor's cloth this frame (render/cloth.rs): its tick, and with `drawn` (its model matrix and its move since
    /// the last step) the particles into the pose region it was posed in this frame.
    /// True when the tick was taken (render/cloth.rs `ClothGpu::job`).
    pub fn cloth(&mut self, actor: &mut ActorGpu, tick: cloth::Tick, drawn: Option<(Mat4, Vec3)>) -> bool {
        let Some(skin) = actor.skin.as_ref() else { return false };
        let Some(sim) = skin.sim.clone() else { return false };
        // Simulated cloth moves on its own: never twice the same pose.
        actor.pose_key = actor.pose_key.wrapping_mul(31).wrapping_add(self.pose_frame);
        let region = (skin.frame == self.pose_frame).then_some((skin.offset / 16, skin.bones as u32));
        self.cloth.job(&mut actor.cloth_state, &sim, tick, region, drawn)
    }

    /// Asks for an attach point (bone, offset) of an actor posed this frame, relative to its root in world axes,
    /// read back later by key (points::Points::take).
    pub fn query_point(&mut self, actor: &ActorGpu, key: u64, bone: u16, off: Vec3) {
        if let Some(skin) = actor.skin.as_ref().filter(|s| s.frame == self.pose_frame) {
            self.points.query(key, skin.offset / 16, bone, off);
        }
    }

    /// Writes the frame's poses in one upload (the buffer grows as needed), then runs the GPU posing.
    pub fn upload_poses(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder) {
        self.poses_up = true;
        if self.poses.is_empty() {
            return;
        }
        let need = (self.poses.len() * 16) as u64 + POSE_BINDING;
        if self.pose_gpu.as_ref().is_none_or(|(_, _, cap)| *cap < need) {
            let cap = need.next_power_of_two().max(1 << 16);
            crate::client::perf::note(|| format!("pose buffer {cap} bytes"));
            let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("poses"),
                size: cap,
                // COPY_SRC: the upscaler's motion pass keeps a copy as the next frame's previous poses.
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("poses"),
                layout: &self.pose_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &buf,
                        offset: 0,
                        size: wgpu::BufferSize::new(POSE_BINDING),
                    }),
                }],
            });
            self.pose_gpu = Some((buf, group, cap));
        }
        self.motion_buffers(gpu);
        if let Some((buf, _, _)) = &self.pose_gpu {
            gpu.queue.put(buf, 0, bytemuck::cast_slice(&self.poses));
            self.anim.dispatch(gpu, encoder, buf, !self.budgeted);
            self.cloth.dispatch(gpu, encoder, buf, !self.budgeted);
            self.points.run(gpu, encoder, buf);
            self.disint.dispatch(gpu, encoder, buf, POSE_BINDING);
        }
    }

    /// PS2 Accuracy's disintegrate for an actor posed this frame: this frame's spheres on it (render/disint.rs).
    /// With the setting off, an actor that was breaking up gets its body back.
    pub fn disint_actor(
        &mut self,
        gpu: &Gpu,
        id: u32,
        actor: &mut ActorGpu,
        ch: &crate::dat::character::Character,
        spheres: &[[f32; 4]],
    ) {
        if actor.dis.is_none() && spheres.is_empty() {
            return;
        }
        let Some(skin) = actor.skin.as_mut() else { return };
        if !self.ps2_accuracy {
            if let Some(st) = actor.dis.take() {
                skin.vertices = st.shared;
                actor.pose_key = actor.pose_key.wrapping_mul(31).wrapping_add(self.pose_frame);
            }
            return;
        }
        if skin.frame != self.pose_frame {
            return;
        }
        // Its mesh changes under the same pose: lamp shadow maps keyed on the pose are made again.
        actor.pose_key = actor.pose_key.wrapping_mul(31).wrapping_add(self.pose_frame);
        let skin_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SkinVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x3, 4 => Uint32x2, 5 => Float32x2, 6 => Float32x2, 7 => Float32x2, 8 => Uint32],
        })];
        let z = disint::Zone {
            shader: &self.zone_shader,
            globals: &self.globals_layout,
            texture: &self.texture_layout,
            pose: &self.pose_layout,
            gear: &self.gear_shine_layout,
            color: self.color_format,
            skin_buffers: &skin_buffers,
        };
        self.disint.actor(
            gpu,
            id,
            &z,
            POSE_BINDING,
            &mut actor.dis,
            &mut skin.vertices,
            skin.offset,
            || ch.skin.clone().unwrap_or_else(|| std::sync::Arc::new(SkinMesh::build(ch))),
            spheres,
        );
    }

    /// PS2 Accuracy's disintegrate: triangles each actor lost, read back a frame or two late.
    pub fn disint_hits(&mut self) -> Vec<disint::Hit> {
        self.disint.take_hits()
    }

    /// The motion pass's buffers while the upscaler wants it, sized as the pose buffer (a new one holds no
    /// previous frame yet).
    fn motion_buffers(&mut self, gpu: &Gpu) {
        let (Some(_), Some((pose, _, cap))) = (&self.motion_target, &self.pose_gpu) else {
            if self.motion_target.is_none() {
                self.motion_prev = None;
            }
            return;
        };
        if self.motion_prev.as_ref().is_some_and(|m| m.cap == *cap) {
            return;
        }
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("previous poses"),
            size: *cap,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("actor motion"),
            size: 208,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = |b: &wgpu::Buffer| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("actor motion"),
                layout: &self.motion_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 20,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: b,
                            offset: 0,
                            size: wgpu::BufferSize::new(POSE_BINDING),
                        }),
                    },
                    wgpu::BindGroupEntry { binding: 21, resource: uniform.as_entire_binding() },
                ],
            })
        };
        let (prev_group, cur_group) = (group(&buffer), group(pose));
        self.motion_prev = Some(MotionPrev { cap: *cap, buffer, prev_group, cur_group, uniform });
        self.motion_copied.set(u64::MAX);
    }

    /// The upscaler's actor motion: each solid skinned actor drawn over the scene depth into the object motion
    /// target, then this frame's poses copied for the next frame's.
    #[allow(clippy::too_many_arguments)]
    fn draw_motion(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        actors: &[&ActorGpu],
        done: u64,
        zone: (&wgpu::Buffer, Option<Culled>),
        (vp, eye): (Mat4, Vec3),
    ) {
        let Some(t) = &self.motion_target else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("actor motion"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &t.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        // The grass's sway needs no actor posed.
        if let Some(g) = &self.grass {
            pass.set_bind_group(0, &self.globals, &[]);
            g.draw_motion(gpu, &mut pass, t, self.now, (vp, eye));
        }
        let (Some((pose, group, _)), Some(m)) = (&self.pose_gpu, &self.motion_prev) else { return };
        let prev_ok = self.motion_copied.get().wrapping_add(1) == self.pose_frame;
        let (last_now, last_voyage) = if prev_ok { self.motion_last.get() } else { (self.now, self.voyage) };
        self.motion_last.set((self.now, self.voyage));
        let mut u = Vec::with_capacity(52);
        u.extend_from_slice(&t.vp.to_cols_array());
        u.extend_from_slice(&t.prev_vp.to_cols_array());
        u.extend_from_slice(&[t.size[0] as f32, t.size[1] as f32, last_now, 0.0]);
        u.extend_from_slice(&last_voyage.to_cols_array());
        gpu.queue.put(&m.uniform, 0, bytemuck::cast_slice(&u));
        // Moving scenery, only while a part moves (or moved last frame) or the voyage matrix changes.
        if last_now <= self.parts_busy || last_voyage != self.voyage {
            let (inst, culled) = zone;
            pass.set_pipeline(&self.motion_scenery_pipeline);
            pass.set_bind_group(0, &self.globals, &[]);
            pass.set_bind_group(3, &m.cur_group, &[0]);
            pass.set_vertex_buffer(1, inst.slice(..));
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
            for d in self.draws.iter().filter(|d| d.mode <= 1) {
                let runs = d.runs();
                for (k, (_, range)) in runs.into_iter().enumerate() {
                    if range.is_empty() {
                        continue;
                    }
                    match culled {
                        Some(Culled::Gpu(c, a, shown)) if shown[c.run_of(d.args[k])] => {
                            pass.draw_indexed_indirect(a, d.args[k] as u64 * 20)
                        }
                        Some(Culled::Cpu(c, placed)) => {
                            let run = placed[c.run_of(d.args[k])].clone();
                            if !run.is_empty() {
                                pass.draw_indexed(d.first_index..d.first_index + d.index_count, d.base_vertex, run);
                            }
                        }
                        Some(_) => {}
                        None => pass.draw_indexed(d.first_index..d.first_index + d.index_count, d.base_vertex, range),
                    }
                }
            }
        }
        pass.set_pipeline(&self.motion_pipeline);
        pass.set_bind_group(0, &self.globals, &[]);
        // Blur actors write depth in their offscreen pass, after this one: left out as the faded ones.
        for a in actors.iter().filter(|a| a.mips <= done && a.refract.is_none() && a.alpha >= 1.0 && a.blur.is_none()) {
            let Some(skin) = a.skin.as_ref().filter(|s| s.frame == self.pose_frame) else { continue };
            let (g3, off) = match skin.prev_offset {
                Some(o) if prev_ok => (&m.prev_group, o),
                _ => (&m.cur_group, skin.offset),
            };
            pass.set_bind_group(2, group, &[skin.offset]);
            pass.set_bind_group(3, g3, &[off]);
            pass.set_vertex_buffer(0, skin.vertices.slice(..));
            for (tex, range, wep) in &a.draws {
                if *wep != NO_WEP && a.hidden_weps & (1 << wep) != 0 {
                    continue;
                }
                pass.set_bind_group(1, &a.textures[*tex], &[]);
                pass.draw(range.clone(), 0..1);
            }
        }
        drop(pass);
        encoder.copy_buffer_to_buffer(pose, 0, &m.buffer, 0, m.cap);
        self.motion_copied.set(self.pose_frame);
    }

    pub fn new_actor(&self, gpu: &Gpu, ch: &crate::dat::character::Character) -> ActorGpu {
        // Slot 0: magenta, so a missing texture is obvious.
        let mut textures =
            vec![texture_bind_group(gpu, &self.texture_layout, &self.sampler, 1, 1, &[255, 0, 255, 255])];
        let mut slot = HashMap::new();
        let mut mips = 0;
        let mut env = None;
        for t in &ch.textures {
            slot.entry(t.name.clone()).or_insert(textures.len());
            let (view, seq) = upload_texture_seq(gpu, t, true);
            if env.is_none() && ch.env.as_ref() == Some(&t.name) {
                env = Some(view.clone());
            }
            mips = mips.max(seq);
            textures.push(material_bind_group(gpu, &self.texture_layout, &self.sampler, &view, t.material.as_deref()));
        }
        let instance = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("actor instance"),
            size: INSTANCE_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        ActorGpu {
            faded_pending: Default::default(),
            textures,
            slot,
            vertices: None,
            draws: Vec::new(),
            instance,
            hidden_weps: 0,
            shine: None,
            refract: None,
            skin: None,
            alpha: 1.0,
            shadow_off: false,
            tint: [1.0; 3],
            flash: [0.0, 1.0],
            lights: [0; 4],
            area: 0,
            bg_lit: false,
            blur: None,
            cloth: Vec::new(),
            cloth_state: Default::default(),
            mips,
            origin: Vec3::ZERO,
            screen: None,
            lamp_mask: 0,
            pose_key: 0,
            near_caster: false,
            env,
            env_group: Default::default(),
            dis: None,
        }
    }

    /// The scene effects' frame (render/scenefx.rs) for `camera` at `aspect` under this lighting, its shade with the
    /// windowed boost and a mod's ambient as the actors are lit.
    pub fn fx_frame(&self, camera: &Camera, aspect: f32) -> scenefx::Frame {
        let mut f = scenefx::Frame::new(camera, aspect, self.lighting.as_ref());
        if let Some(l) = &self.lighting {
            let ambient = self.mod_ambient.map_or(l.actor_ambient, Vec3::from);
            f.shade = bloom::shade(ambient, self.light_boost);
        }
        f
    }

    /// True the first time it is asked: the caller looks for the gear highlight's cube then (set_spec_cube), and a
    /// DAT 0 without one is not searched again every frame.
    pub fn want_spec_cube(&mut self) -> bool {
        !std::mem::replace(&mut self.gear_cube_tried, true)
    }

    /// DAT 0's `cubemap spec` image as the gear highlight's cube (spec_cube_faces); once per renderer.
    pub fn set_spec_cube(&mut self, gpu: &Gpu, t: &crate::dat::zone::Texture) {
        let tex = gpu.device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("cubemap spec"),
                size: wgpu::Extent3d { width: t.width, height: t.height, depth_or_array_layers: 6 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &spec_cube_faces(&t.pixels(), t.width, t.height),
        );
        let cube = tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::Cube),
            ..Default::default()
        });
        self.gear_default =
            gear_group(&gpu.device, &self.gear_shine_layout, &self.gear_sampler, &self.gear_black, &cube);
        self.gear_cube = Some(cube);
    }

    /// An actor's gear shine group: its `evev` image with the cube, made at its first draw once the cube is up;
    /// without an image (or before the cube), the shared one.
    fn gear_group<'a>(&'a self, gpu: &Gpu, a: &'a ActorGpu) -> &'a wgpu::BindGroup {
        match (&a.env, &self.gear_cube) {
            (Some(env), Some(cube)) => a
                .env_group
                .get_or_init(|| gear_group(&gpu.device, &self.gear_shine_layout, &self.gear_sampler, env, cube)),
            _ => &self.gear_default,
        }
    }

    /// A shine image goes up once (effect file, IMG node).
    pub fn has_shine(&self, key: (u32, usize)) -> bool {
        self.shine_tex.contains_key(&key)
    }

    pub fn add_shine(&mut self, gpu: &Gpu, key: (u32, usize), t: &crate::dat::zone::Texture) {
        let view = upload_texture(gpu, t, true);
        self.shine_tex.insert(key, view_bind_group(gpu, &self.texture_layout, &self.sampler, &view));
    }

    /// This frame's environment animation (config 0011): 60 Hz ticks, steps 1 / 16 / 32, the weather tag's index
    /// in dat::zone::SWAY_TAGS (None: the "suny" curves).
    /// The sky's clouds this frame (render/clouds.rs, client World::clouds); their pass is made the first time they
    /// show and kept.
    pub fn set_clouds(&mut self, gpu: &Gpu, sky: clouds::Sky) {
        self.cloud_sky = sky;
        if sky.shows() && self.clouds.is_none() {
            self.clouds = Some(clouds::Clouds::new(gpu, self.color_format));
            // The cloud shadows read their noise.
            self.bind_globals(gpu);
        }
    }

    /// Whether this frame's clouds show (render drew them and wrote their uniform: clouds::uniform with
    /// CloudFrame::of's dome and no fixed light, over a cleared target), so retail's sky elements go under them
    /// (snap_sky before the effects draw, draw_sky_veil at its sky break).
    pub fn sky_veil_on(&self) -> bool {
        self.clouds.is_some()
            && self.clear_color
            && self.cloud_sky.shows()
            && self.lighting.as_ref().is_some_and(|l| l.sky.is_some() && !l.fixed)
    }

    /// The scene in `tex` (the target the effects draw into) kept as it is before retail's sky elements are drawn
    /// over it (clouds::Clouds::snap); false when it can't be (then draw_sky_veil draws nothing).
    pub fn snap_sky(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, tex: &wgpu::Texture) -> bool {
        let on = self.sky_veil_on();
        let format = self.color_format;
        self.clouds.as_mut().is_some_and(|c| c.snap(gpu, encoder, on.then_some(tex), format))
    }

    /// Retail's sky elements drawn since snap_sky put under the clouds, pixel by pixel (clouds::Clouds::veil), into
    /// `color` (the view of snap_sky's texture). The effects draw calls it at its sky break (effects::SKY_BREAK).
    pub fn draw_sky_veil(&self, encoder: &mut wgpu::CommandEncoder, color: &wgpu::TextureView) {
        if let Some(c) = self.clouds.as_ref().filter(|_| self.sky_veil_on()) {
            c.veil(encoder, color);
        }
    }

    /// How much of the sun and of the moon the clouds hide (clouds::Sky::veil): zone-shot's still frames
    /// (clouds::Sky::veil_now), which don't step it.
    pub fn set_cloud_veil(&mut self, veil: [f32; 2]) {
        self.cloud_sky.veil = veil;
    }

    /// The clouds' state this frame.
    pub fn cloud_sky(&self) -> &clouds::Sky {
        &self.cloud_sky
    }

    /// The clouds' frame seen through `vp` from `eye` (clouds::CloudFrame::of), None indoors or over no cleared sky.
    fn cloud_frame(&self, vp: Mat4, eye: Vec3) -> Option<clouds::CloudFrame> {
        let l = self.lighting.as_ref()?;
        clouds::CloudFrame::of(vp, eye, self.encode_gamma, l).filter(|_| self.clear_color)
    }

    pub fn set_sway(&mut self, ticks: f32, steps: u32, tag: Option<usize>) {
        if let Some(s) = &mut self.sway {
            s.next = (ticks, steps, tag.unwrap_or(1) as u32);
        }
    }

    /// Uploads this frame's posed mesh and placement.
    pub fn update_actor(&self, gpu: &Gpu, actor: &mut ActorGpu, mesh: &character::PosedMesh, model: Mat4) {
        let mut verts: Vec<GpuVertex> = Vec::new();
        actor.draws.clear();
        // 0x80 = 1.0 as for scenery vertex colours.
        let a = (actor.alpha.clamp(0.0, 1.0) * 128.0).round() as u8;
        for (tex, mat, tris) in &mesh.batches {
            let start = verts.len() as u32;
            // As vs_skinned: red the light factor (0x80 = 1.0), green the cloth flag.
            let color = [(mat[0] * 128.0).round().clamp(0.0, 255.0) as u8, if mat[1] > 0.5 { 255 } else { 0 }, 128, a];
            verts.extend(tris.iter().map(|v| GpuVertex {
                pos: [v[0], v[1], v[2]],
                normal: [v[3], v[4], v[5]],
                color,
                uv: [v[6], v[7]],
                flags: 0,
            }));
            actor.draws.push((actor.slot.get(tex.as_str()).copied().unwrap_or(0), start..verts.len() as u32, NO_WEP));
        }
        let bytes: &[u8] = bytemuck::cast_slice(&verts);
        if actor.vertices.as_ref().is_none_or(|(_, cap)| *cap < bytes.len()) {
            let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("actor vertices"),
                size: bytes.len().max(64) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            actor.vertices = Some((buf, bytes.len().max(64)));
        }
        if let Some((buf, _)) = &actor.vertices {
            gpu.queue.put(buf, 0, bytes);
        }
        gpu.queue.put(&actor.instance, 0, bytemuck::bytes_of(&model.to_cols_array_2d()));
    }

    pub fn draw_count(&self) -> usize {
        self.draws.len()
    }

    /// Bump mapping off's two lights in environment `l` for the shader (worldshadow::two_lights).
    fn two_lights(&self, l: &crate::dat::weather::Lighting) -> [[f32; 4]; 4] {
        worldshadow::two_lights(l.two, self.world_shadow.is_some() && !l.fixed)
    }

    /// The scene's uniforms seen from `camera` (this frame's lighting, fog and areas) and its clear colour.
    fn frame_uniforms(&self, camera: &Camera, aspect: f32) -> (Uniforms, [f32; 3]) {
        let vp = camera.view_proj(aspect);
        let v4 = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let mut u = Uniforms {
            view_proj: vp.to_cols_array_2d(),
            light: [0.3, -1.0, 0.2, 0.5],
            fog_color: [self.fog_color[0], self.fog_color[1], self.fog_color[2], 1.0],
            fog: [150.0, 600.0, self.encode_gamma as u32 as f32, 0.0],
            eye: [camera.eye.x, camera.eye.y, camera.eye.z, 1.0],
            inv_view_proj: vp.inverse().to_cols_array_2d(),
            sun: [0.0; 4],
            sun_color: [0.0; 4],
            ambient: [0.0; 4],
            actor_sun: [0.0; 4],
            actor_color: [0.0; 4],
            actor_ambient: [0.0; 4],
            sky_info: [0.0; 4],
            clear: [0.0; 4],
            sky_colors: [[0.0; 4]; 8],
            sky_stops: [[0.0; 4]; 2],
            area_info: [0.0; 4],
            voyage: self.voyage.to_cols_array_2d(),
            two: [[0.0; 4]; 4],
            modes: [
                self.bump_mode as u32 as f32,
                self.smooth_lights as u32 as f32,
                self.material_maps as u32 as f32,
                self.material_strength,
            ],
            boost: self.light_boost,
            lod: [lod_bias(), 1.0, 0.0, 0.0],
            view: camera.view().to_cols_array_2d(),
            ps2: [self.ps2_accuracy as u32 as f32, 0.0, 0.0, 0.0],
        };
        u.set_detail(self.detail);
        let mut clear = self.fog_color;
        if let Some(l) = &self.lighting {
            u.sun = v4(l.dir, 1.0);
            u.sun_color = v4(l.diffuse, 1.0);
            u.two = self.two_lights(l);
            u.ambient = v4(l.ambient, 1.0);
            u.actor_sun = v4(l.actor_dir, 1.0);
            u.actor_color = v4(l.actor_diffuse, 1.0);
            u.actor_ambient = v4(l.actor_ambient, 1.0);
            u.fog_color = v4(l.fog, 1.0);
            u.fog[0] = l.fog_start;
            u.fog[1] = l.fog_end;
            u.clear = v4(l.clear, 1.0);
            if let Some((colors, stops)) = &l.sky {
                u.sky_info[0] = 1.0;
                for i in 0..8 {
                    u.sky_colors[i] = v4(colors[i], 1.0);
                    u.sky_stops[i / 4][i % 4] = stops[i];
                }
            }
            // Clear colours are gamma-space bytes; the target may be sRGB.
            let lin = |c: f32| if self.encode_gamma { c } else { c.powf(2.2) };
            clear = [lin(l.clear.x), lin(l.clear.y), lin(l.clear.z)];
        }
        if let Some(c) = self.mod_clear {
            let lin = |c: f32| if self.encode_gamma { c } else { c.powf(2.2) };
            clear = c.map(lin);
            u.clear = [c[0], c[1], c[2], 1.0];
        }
        if let Some(a) = self.mod_ambient {
            (u.ambient, u.actor_ambient) = ([a[0], a[1], a[2], 1.0], [a[0], a[1], a[2], 1.0]);
        }
        // FUN_10183da0: instances with an area are lit by its environment; flagged models by 'ev10' while a sub-area
        // is in (+0x50, FUN_101787c0).
        u.area_info[1] = self.now;
        (u.area_info[2], u.area_info[3]) = (self.clip[0], self.clip[1]);
        let ev10 = u32::from_le_bytes(*b"ev10");
        if self.sub.as_ref().is_some_and(|s| s.shown)
            && let Some(s) = self.area_keys.iter().position(|&k| k == ev10)
        {
            u.area_info[0] = (s + 1) as f32;
        }
        (u, clear)
    }

    pub fn render(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        camera: &Camera,
        aspect: f32,
        actors: &[&ActorGpu],
    ) {
        if !self.budgeted {
            gpu.run_mips(encoder, u64::MAX);
        }
        let done = gpu.mips_done();
        let vp = camera.view_proj(aspect);
        let v4 = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let (u, clear) = self.frame_uniforms(camera, aspect);
        let mut areas = [AreaGpu::zeroed(); AREAS];
        for (slot, l) in self.area_lights.iter().enumerate().take(AREAS - 1) {
            if let Some(l) = l {
                areas[slot + 1] = AreaGpu {
                    sun: v4(l.dir, 1.0),
                    sun_color: v4(l.diffuse, 1.0),
                    ambient: v4(l.ambient, 1.0),
                    fog_color: v4(l.fog, 1.0),
                    fog: [l.fog_start, l.fog_end, 0.0, 0.0],
                    actor_sun: v4(l.actor_dir, 1.0),
                    actor_color: v4(l.actor_diffuse, 1.0),
                    actor_ambient: v4(l.actor_ambient, 1.0),
                    two: self.two_lights(l),
                };
                if let Some(a) = self.mod_ambient {
                    (areas[slot + 1].ambient, areas[slot + 1].actor_ambient) =
                        ([a[0], a[1], a[2], 1.0], [a[0], a[1], a[2], 1.0]);
                }
            }
        }
        gpu.queue.put(&self.areas, 0, bytemuck::cast_slice(&areas));
        gpu.queue.put(&self.uniforms, 0, bytemuck::bytes_of(&u));
        if let Some(s) = &self.sway {
            s.run(gpu, encoder);
        }
        // The scenery this camera sees (render/cull.rs), from the uniforms just written.
        if let Some((_, pipes)) = &self.cull_gpu {
            if let Some(c) = &self.cull {
                c.run(encoder, &self.globals, pipes);
            }
            if let Some(c) = self.sub.as_ref().filter(|s| s.shown).and_then(|s| s.cull.as_ref()) {
                c.run(encoder, &self.globals, pipes);
            }
        }
        // Without it (GLES), the CPU's (render/cull.rs CpuCull) through the same uniforms.
        let view = cull::View {
            view_proj: Mat4::from_cols_array_2d(&u.view_proj),
            eye: camera.eye,
            voyage: Mat4::from_cols_array_2d(&u.voyage),
            clip: self.clip,
            detail: self.detail,
        };
        let vp_now = Mat4::from_cols_array_2d(&u.view_proj);
        let mut cpu = |c: &cull::CpuCull, src: &wgpu::Buffer| {
            c.run(encoder, src, &view, &c.runs_shown(vp_now, camera.eye, self.clip, self.detail))
        };
        let placed = self.cpu_cull.as_ref().map(|c| cpu(c, &self.instances)).unwrap_or_default();
        let sub_placed = match self.sub.as_ref().filter(|s| s.shown) {
            Some(SubGeometry { cpu_cull: Some(c), instances, .. }) => cpu(c, instances),
            _ => Vec::new(),
        };
        // Dynamic shadows (render/worldshadow.rs): the stale cascades drawn again, the characters' map, the shaders'
        // strength.
        // A screen pixel's size at one unit from the eye, for the characters' map's taps (Params::with_pixel).
        if let Some(ws) = &self.world_shadow {
            ws.set_pixel(2.0 * (camera.fov_y * 0.5).tan() / depth.texture().height().max(1) as f32);
        }
        self.world_shadow_pass(gpu, encoder, camera, actors, done);
        // Lamp shadows (render/lampshadow.rs): each slot's characters into its map, when they or its view moved (the
        // globals without the maps, as the sun's).
        if let Some(l) = &self.lamp_shadow {
            l.draw(gpu, encoder, |pass, k| {
                let Some((_, group, _)) = &self.pose_gpu else { return };
                pass.set_pipeline(&self.char_depth);
                pass.set_bind_group(0, &self.globals_plain, &[]);
                self.draw_actor_depth(pass, actors, group, done, Depth::Lamp(k));
            });
        }
        // The sky's clouds (render/clouds.rs), over the dome where it shows once the opaque scenery is drawn.
        let cloud_frame = self.cloud_frame(vp, camera.eye);
        let clouds = self.clouds.as_ref().filter(|c| c.prepare(gpu, cloud_frame.as_ref(), &self.cloud_sky));
        let [r, g, b] = clear;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("zone"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if self.clear_color {
                        wgpu::LoadOp::Clear(wgpu::Color { r: r as f64, g: g as f64, b: b as f64, a: 1.0 })
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.globals, &[]);
        if self.lighting.is_some() && self.clear_color {
            pass.set_pipeline(&self.sky_pipeline);
            pass.set_bind_group(1, &self.textures[0], &[]);
            pass.draw(0..3, 0..1);
        }
        // The zone's scenery draws from its culled instances when it is culled, only runs that may show.
        let shown =
            self.cull.as_ref().map(|c| c.runs_shown(vp, camera.eye, self.clip, self.detail)).unwrap_or_default();
        let (zone_inst, zone_args) = match (&self.cull, &self.cpu_cull) {
            (Some(c), _) => (&c.out, Some(Culled::Gpu(c, &c.args, shown.as_slice()))),
            (None, Some(c)) => (&c.out, Some(Culled::Cpu(c, placed.as_slice()))),
            (None, None) => (&self.instances, None),
        };
        let sub_shown = self
            .sub
            .as_ref()
            .and_then(|s| s.cull.as_ref())
            .map(|c| c.runs_shown(vp, camera.eye, self.clip, self.detail))
            .unwrap_or_default();
        pass.set_vertex_buffer(1, zone_inst.slice(..));
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        // Mode 4 is no scenery: the point after the blended scenery, before the actors.
        for mode in 0..5u8 {
            // The ambient occlusion goes on the opaque and cut-out scenery (mode 2); then the pass resumes.
            let ssao_now = mode == 2 && self.ssao.is_some();
            // The upscaler's snapshots: after the opaque scenery (and its occlusion), and after the blended.
            let snap_now = (mode == 2 || mode == 4) && self.snaps.is_some();
            // Grass: on the opaque scenery, after its occlusion (which is the ground's, not the blades').
            let grass_now = self.grass.as_ref().filter(|_| mode == 2);
            if ssao_now || snap_now || grass_now.is_some() {
                drop(pass);
                if let Some(a) = self.ssao.as_ref().filter(|_| ssao_now) {
                    a.draw(gpu, encoder, color, depth, vp, camera.eye);
                }
                if let Some(g) = grass_now {
                    let target = [Some(wgpu::RenderPassColorAttachment {
                        view: color,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })];
                    let mut pass = encoder.begin_render_pass(&grass::pass_over(&target, depth));
                    pass.set_bind_group(0, &self.globals, &[]);
                    pass.set_bind_group(1, &self.textures[0], &[]);
                    g.draw(&mut pass, vp, camera.eye);
                }
                if let Some((scene, s)) = self.snaps.as_ref().filter(|_| snap_now) {
                    upscale::snap(encoder, scene, &s[if mode == 2 { 0 } else { 1 }]);
                }
                pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("zone (after shadows)"),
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
                });
                pass.set_bind_group(0, &self.globals, &[]);
                pass.set_vertex_buffer(1, zone_inst.slice(..));
                pass.set_vertex_buffer(0, self.vertices.slice(..));
                pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
            }
            if mode == 4 {
                break;
            }
            if let Some(c) = clouds.filter(|_| mode == 2) {
                c.draw(&mut pass);
                pass.set_bind_group(0, &self.globals, &[]);
            }
            let mut bound = usize::MAX;
            let mut pipe = usize::MAX;
            for d in self.draws.iter().filter(|d| d.mode == mode) {
                self.draw_scenery(&mut pass, d, mode, &mut bound, &mut pipe, zone_args);
            }
            if let Some(s) = self.sub.as_ref().filter(|s| s.shown) {
                let (inst, args) = match (&s.cull, &s.cpu_cull) {
                    (Some(c), _) => (&c.out, Some(Culled::Gpu(c, &c.args, sub_shown.as_slice()))),
                    (None, Some(c)) => (&c.out, Some(Culled::Cpu(c, sub_placed.as_slice()))),
                    (None, None) => (&s.instances, None),
                };
                pass.set_vertex_buffer(1, inst.slice(..));
                pass.set_vertex_buffer(0, s.vertices.slice(..));
                pass.set_index_buffer(s.indices.slice(..), wgpu::IndexFormat::Uint16);
                for d in s.draws.iter().filter(|d| d.mode == mode) {
                    self.draw_scenery(&mut pass, d, mode, &mut bound, &mut pipe, args);
                }
                pass.set_vertex_buffer(1, zone_inst.slice(..));
                pass.set_vertex_buffer(0, self.vertices.slice(..));
                pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
            }
            for f in self.furniture.iter().filter(|f| f.shown) {
                pass.set_vertex_buffer(1, f.instances.slice(..));
                pass.set_vertex_buffer(0, f.vertices.slice(..));
                pass.set_index_buffer(f.indices.slice(..), wgpu::IndexFormat::Uint16);
                for d in f.draws.iter().filter(|d| d.mode == mode) {
                    // FUN_101844c0 leaves depth writes on for the blended meshes (batch 7 item 23), so modes 2 / 3
                    // take the furniture pipelines; `pipe` is invalidated either way by the different set.
                    self.draw_scenery_pipes(&mut pass, d, mode, &mut bound, &mut pipe, None, mode >= 2, false);
                }
            }
            if self.furniture.iter().any(|f| f.shown) {
                pass.set_vertex_buffer(1, zone_inst.slice(..));
                pass.set_vertex_buffer(0, self.vertices.slice(..));
                pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
            }
            let ships: Vec<&ModelGeo> = self.model_actors.values().filter(|m| m.up && m.shown).collect();
            for m in &ships {
                pass.set_vertex_buffer(1, m.instances.slice(..));
                pass.set_vertex_buffer(0, m.vertices.slice(..));
                pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint16);
                for d in m.draws.iter().filter(|d| d.mode == mode) {
                    for (c, range) in d.runs() {
                        if range.is_empty() {
                            continue;
                        }
                        pass.set_bind_group(1, &m.textures[d.texture.min(m.textures.len() - 1)], &[]);
                        // A ship's model is drawn through FUN_101844c0 too, so its blended meshes keep depth writes.
                        let want = if mode >= 2 { 16 + c } else { c };
                        if pipe != want {
                            let normal = if mode >= 2 {
                                &self.scenery_furn[mode as usize - 2][c]
                            } else {
                                &self.scenery[mode as usize][c]
                            };
                            pass.set_pipeline(self.wire(c).unwrap_or(normal));
                            pipe = want;
                        }
                        pass.draw_indexed(d.first_index..d.first_index + d.index_count, d.base_vertex, range);
                    }
                }
            }
            if !ships.is_empty() {
                pass.set_vertex_buffer(1, zone_inst.slice(..));
                pass.set_vertex_buffer(0, self.vertices.slice(..));
                pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
            }
        }
        // Faded actors go through the offscreen target after this pass when prepare_faded made one (FUN_1002b6e0 with
        // FUN_1001d240): at most SHINE_SLOTS of them, the rest blend triangle by triangle here.
        let faded: Vec<usize> = match (&self.faded_rt, &self.pose_gpu) {
            (Some(_), Some(_)) => actors
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    a.mips <= done
                        && a.refract.is_none()
                        && (a.alpha < 1.0 || a.blur.is_some())
                        && a.skin.as_ref().is_some_and(|s| s.frame == self.pose_frame)
                })
                .map(|(i, _)| i)
                .take(SHINE_SLOTS)
                .collect(),
            _ => Vec::new(),
        };
        let solid = |i: usize| !faded.contains(&i);
        for (i, a) in actors.iter().enumerate() {
            a.faded_pending.set(self.defer_faded && faded.contains(&i));
        }
        let mut slot = 0u64;
        if let Some((poses, group, _)) = &self.pose_gpu {
            pass.set_pipeline(&self.skin_pipeline);
            for (_, a) in actors.iter().enumerate().filter(|(i, a)| a.mips <= done && a.refract.is_none() && solid(*i))
            {
                let Some(skin) = a.skin.as_ref().filter(|s| s.frame == self.pose_frame) else { continue };
                // PS2 Accuracy's disintegrate: a breaking body one depth step nearer (render/disint.rs); not under a
                // shine overlay, whose pass must meet the body's depth.
                let near = a.dis.as_ref().filter(|_| a.shine.is_none()).and(self.disint.draw_pipes()).map(|p| p.1);
                if let Some(p) = near {
                    pass.set_pipeline(p);
                }
                pass.set_bind_group(2, group, &[skin.offset]);
                pass.set_bind_group(3, self.gear_group(gpu, a), &[]);
                pass.set_vertex_buffer(0, skin.vertices.slice(..));
                for (tex, range, wep) in &a.draws {
                    if *wep != NO_WEP && a.hidden_weps & (1 << wep) != 0 {
                        continue;
                    }
                    pass.set_bind_group(1, &a.textures[*tex], &[]);
                    pass.draw(range.clone(), 0..1);
                }
                if near.is_some() {
                    pass.set_pipeline(&self.skin_pipeline);
                }
            }
            // Its pieces in the air, from the model's corners and the taken triangles.
            if let Some((piece, _, layout, clock)) = self.disint.draw_pipes() {
                let now = self.disint.now();
                let mut clocked = false;
                for (_, a) in
                    actors.iter().enumerate().filter(|(i, a)| a.mips <= done && a.refract.is_none() && solid(*i))
                {
                    let (Some(st), Some(skin)) = (
                        a.dis.as_ref().filter(|d| d.pieces(now)),
                        a.skin.as_ref().filter(|s| s.frame == self.pose_frame),
                    ) else {
                        continue;
                    };
                    if !clocked {
                        gpu.queue.put(clock, 0, bytemuck::cast_slice(&[now, 0.0, 0.0, 0.0]));
                        clocked = true;
                    }
                    let g = self.disint.piece_group(gpu, layout, poses, POSE_BINDING, st, clock);
                    pass.set_pipeline(piece);
                    pass.set_bind_group(2, &g, &[skin.offset]);
                    pass.set_bind_group(3, self.gear_group(gpu, a), &[]);
                    pass.set_vertex_buffer(0, st.shared.slice(..));
                    for (tex, range, wep) in &a.draws {
                        if *wep != NO_WEP && a.hidden_weps & (1 << wep) != 0 {
                            continue;
                        }
                        pass.set_bind_group(1, &a.textures[*tex], &[]);
                        pass.draw(range.clone(), 0..1);
                    }
                }
            }
            // The shine overlay: every batch of the actor again, its image mapped by the world normal.
            for (_, a) in actors.iter().enumerate().filter(|(i, a)| a.mips <= done && a.refract.is_none() && solid(*i))
            {
                let (Some(s), Some(skin)) = (a.shine, a.skin.as_ref().filter(|s| s.frame == self.pose_frame)) else {
                    continue;
                };
                let Some(tex) = self.shine_tex.get(&s.key) else { continue };
                if slot >= SHINE_SLOTS as u64 {
                    break;
                }
                gpu.queue.put(
                    &self.shine_buf,
                    slot * SHINE_STRIDE,
                    bytemuck::cast_slice(&[s.u, s.v, shine_wrap(), 0.0, s.tf[0], s.tf[1], s.tf[2], s.tf[3]]),
                );
                pass.set_pipeline(&self.shine_pipeline);
                pass.set_bind_group(3, self.shine_group(gpu, a, skin), &[(slot * SHINE_STRIDE) as u32]);
                pass.set_bind_group(2, group, &[skin.offset]);
                pass.set_bind_group(1, tex, &[]);
                pass.set_vertex_buffer(0, skin.vertices.slice(..));
                for (_, range, wep) in &a.draws {
                    if *wep != NO_WEP && a.hidden_weps & (1 << wep) != 0 {
                        continue;
                    }
                    pass.draw(range.clone(), 0..1);
                }
                slot += 1;
            }
        }
        pass.set_pipeline(&self.actor_pipeline);
        for a in actors.iter().filter(|a| a.mips <= done) {
            let Some((buf, _)) = &a.vertices else { continue };
            pass.set_vertex_buffer(0, buf.slice(..));
            pass.set_vertex_buffer(1, a.instance.slice(..));
            for (tex, range, _) in &a.draws {
                pass.set_bind_group(1, &a.textures[*tex], &[]);
                pass.draw(range.clone(), 0..1);
            }
        }
        drop(pass);
        self.draw_motion(gpu, encoder, depth, actors, done, (zone_inst, zone_args), (vp, camera.eye));
        if self.defer_faded {
            self.faded_slot.set(slot);
            return;
        }
        let mut list: Vec<&ActorGpu> = faded.iter().map(|&i| actors[i]).collect();
        list.sort_by(|a, b| b.origin.distance(camera.eye).total_cmp(&a.origin.distance(camera.eye)));
        self.render_faded(gpu, encoder, color, depth, &list, slot);
    }

    /// The faded actors render left out (`defer_faded`), farthest first, with their sort keys (view depth, as the
    /// effect elements'): the caller composites each where it falls among the effects (render_faded_one), so what is
    /// behind it shows through and what is in front stays in front. `actors`: any list holding them.
    pub fn faded_pending<'a>(&self, camera: &Camera, actors: &[&'a ActorGpu]) -> Vec<(f32, &'a ActorGpu)> {
        let view = camera.view();
        let mut list: Vec<(f32, &ActorGpu)> =
            actors.iter().copied().filter(|a| a.faded_pending.replace(false)).map(|a| (a.sort_key(&view), a)).collect();
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        list
    }

    /// One of faded_pending's actors (`k`: its place in that list).
    pub fn render_faded_one(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        a: &ActorGpu,
        k: usize,
    ) {
        let mut slot = self.faded_slot.get();
        self.faded_one(gpu, encoder, color, depth, a, k, &mut slot);
        self.faded_slot.set(slot);
    }

    /// One actor posed this frame drawn alone into `color` / `depth` (cleared to `clear`, premultiplied) from `camera`,
    /// lit as the scene: a Lua HUD portrait. `slot` picks its uniforms, one per portrait a frame. False when it is not
    /// posed this frame or its textures are not all up.
    pub fn render_portrait(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        slot: usize,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        camera: &Camera,
        aspect: f32,
        clear: [f32; 4],
        a: &ActorGpu,
    ) -> bool {
        let (Some((_, poses, _)), Some(skin)) =
            (&self.pose_gpu, a.skin.as_ref().filter(|s| s.frame == self.pose_frame))
        else {
            return false;
        };
        if a.mips > gpu.mips_done() || a.refract.is_some() {
            return false;
        }
        while self.portrait_globals.len() <= slot {
            let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("portrait uniforms"),
                size: std::mem::size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            // Portraits are lit as the zone is, without its world shadows.
            let group = globals_group(
                &gpu.device,
                &self.globals_layout,
                [&buf, &self.lights, &self.areas, &self.parts_gpu, &self.deltas_gpu],
                None,
                (None, &self.lamp_off),
                &self.world_off,
                &self.clamp_sampler,
                &self.probes_off,
                None,
            );
            self.portrait_globals.push((buf, group));
        }
        let (u, _) = self.frame_uniforms(camera, aspect);
        let (buf, globals) = &self.portrait_globals[slot];
        let clear = wgpu::Color { r: clear[0] as f64, g: clear[1] as f64, b: clear[2] as f64, a: clear[3] as f64 };
        gpu.queue.put(buf, 0, bytemuck::bytes_of(&u));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("portrait"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.skin_pipeline);
        pass.set_bind_group(0, globals, &[]);
        pass.set_bind_group(2, poses, &[skin.offset]);
        pass.set_bind_group(3, self.gear_group(gpu, a), &[]);
        pass.set_vertex_buffer(0, skin.vertices.slice(..));
        for (tex, range, wep) in &a.draws {
            if *wep != NO_WEP && a.hidden_weps & (1 << wep) != 0 {
                continue;
            }
            pass.set_bind_group(1, &a.textures[*tex], &[]);
            pass.draw(range.clone(), 0..1);
        }
        true
    }

    /// The faded actors, farthest first (retail's translucent list DAT_1047bc94, back to front): each drawn opaque with
    /// z written into the offscreen target cleared to 0 (FUN_1001d240), its shine too, then that target blended over
    /// the scene as one viewport quad at the actor's alpha (FUN_1001d3b0), so the model does not show through itself.
    /// `shine_slot`: the first free slot of the shine buffer.
    fn render_faded(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        list: &[&ActorGpu],
        mut shine_slot: u64,
    ) {
        for (k, a) in list.iter().enumerate() {
            self.faded_one(gpu, encoder, color, depth, a, k, &mut shine_slot);
        }
    }

    /// One faded actor: drawn opaque into the helper target inside its rect, then blended over `color` at its alpha.
    /// `k` picks its uniforms (one per actor a frame).
    #[allow(clippy::too_many_arguments)]
    fn faded_one(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        a: &ActorGpu,
        k: usize,
        shine_slot: &mut u64,
    ) {
        let (Some((rt_tex, rt, rt_group)), Some((_, group, _))) = (&self.faded_rt, &self.pose_gpu) else { return };
        let size = rt_tex.size();
        {
            let Some(skin) = a.skin.as_ref() else { return };
            // Ours: both passes only inside the actor's rect; the composite reads nothing outside it, so the target is
            // zeroed there alone (retail clears and blends the whole viewport per actor).
            let Some([sx, sy, sw, sh]) = faded_rect(a.screen, size.width, size.height) else { return };
            let off = k as u64 * SHINE_STRIDE;
            gpu.queue.put(
                &self.faded_buf,
                off,
                bytemuck::cast_slice(&[0.0f32, 0.0, a.alpha.clamp(0.0, 1.0), 0.0, 0.0, 0.0, 0.0, 0.0]),
            );
            let shown = |wep: u8| wep == NO_WEP || a.hidden_weps & (1 << wep) == 0;
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("faded actor offscreen"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: rt,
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
                });
                pass.set_scissor_rect(sx, sy, sw, sh);
                pass.set_pipeline(&self.faded_clear_pipeline);
                pass.draw(0..3, 0..1);
                pass.set_bind_group(0, &self.globals, &[]);
                pass.set_bind_group(2, group, &[skin.offset]);
                pass.set_vertex_buffer(0, skin.vertices.slice(..));
                pass.set_pipeline(&self.skin_solid_pipeline);
                pass.set_bind_group(3, self.gear_group(gpu, a), &[]);
                for (tex, range, wep) in &a.draws {
                    if shown(*wep) {
                        pass.set_bind_group(1, &a.textures[*tex], &[]);
                        pass.draw(range.clone(), 0..1);
                    }
                }
                if let Some(s) = a.shine
                    && let Some(tex) = self.shine_tex.get(&s.key)
                    && *shine_slot < SHINE_SLOTS as u64
                {
                    gpu.queue.put(
                        &self.shine_buf,
                        *shine_slot * SHINE_STRIDE,
                        bytemuck::cast_slice(&[s.u, s.v, shine_wrap(), 0.0, s.tf[0], s.tf[1], s.tf[2], s.tf[3]]),
                    );
                    pass.set_pipeline(&self.shine_pipeline);
                    pass.set_bind_group(3, self.shine_group(gpu, a, skin), &[(*shine_slot * SHINE_STRIDE) as u32]);
                    pass.set_bind_group(1, tex, &[]);
                    for (_, range, wep) in &a.draws {
                        if shown(*wep) {
                            pass.draw(range.clone(), 0..1);
                        }
                    }
                    *shine_slot += 1;
                }
            }
            // FUN_1002b6e0 between the two: the blur effect's copy and halo (FUN_10038a80, FUN_10038e10).
            if let Some(b) = &a.blur {
                let wh = [size.width, size.height];
                self.blurfx.draw(
                    gpu,
                    encoder,
                    color,
                    rt,
                    [sx, sy, sw, sh],
                    wh,
                    b,
                    k,
                    self.encode_gamma,
                    self.ps2_accuracy,
                );
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("faded actor composite"),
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
            });
            pass.set_scissor_rect(sx, sy, sw, sh);
            pass.set_pipeline(&self.faded_pipeline);
            pass.set_bind_group(0, &self.globals, &[]);
            pass.set_bind_group(1, rt_group, &[]);
            pass.set_bind_group(2, group, &[skin.offset]);
            pass.set_bind_group(3, &self.faded_group, &[off as u32]);
            pass.draw(0..3, 0..1);
        }
    }

    /// The skinned actors into a shadow depth pass (`which`: the sun's or a lamp's; its pipeline and groups 0 and 3 set).
    fn draw_actor_depth(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        actors: &[&ActorGpu],
        group: &wgpu::BindGroup,
        done: u64,
        which: Depth,
    ) {
        let pick = |a: &ActorGpu| match which {
            Depth::Sun => true,
            Depth::Lamp(k) => a.lamp_mask & (1 << k) != 0,
        };
        for a in actors.iter().filter(|a| a.casts_shadow(done) && pick(a)) {
            let Some(skin) = a.skin.as_ref().filter(|s| s.frame == self.pose_frame) else { continue };
            pass.set_bind_group(2, group, &[skin.offset]);
            pass.set_vertex_buffer(0, skin.vertices.slice(..));
            for (tex, range, wep) in &a.draws {
                if *wep != NO_WEP && a.hidden_weps & (1 << wep) != 0 {
                    continue;
                }
                pass.set_bind_group(1, &a.textures[*tex], &[]);
                pass.draw(range.clone(), 0..1);
            }
        }
    }

    /// The Dynamic shadows' characters' map this frame around `target` (the camera's): its matrix, strength and
    /// whether a room's fixed light casts it. None while they are off, the characters cast none (char_shadows) or
    /// there are no poses, or without a light to cast them (char_light).
    pub fn char_shadow_light(&self, target: Vec3) -> Option<(Mat4, f32, bool)> {
        let ws = self.world_shadow.as_ref().filter(|_| self.char_shadows && self.pose_gpu.is_some())?;
        let (d, st, room) = self.char_light()?;
        let centre = worldshadow::pivot(self.char_pivot.get(), target);
        self.char_pivot.set(Some(centre));
        Some((worldshadow::char_matrix(d, centre, ws.char_size), st, room))
    }

    /// The light the characters' map is cast by this frame: the direction it travels, its strength, and whether it is
    /// a room's fixed light. Outdoors the sun or moon, the cascades' direction (worldshadow::direction) so both shadows
    /// fall alike, held until the sun has turned worldshadow::CHAR_TURN from it (the map's texels then stay put between
    /// steps: a thin caster's texels, turned on and off as the sun crept across them, flickered its shade), at every
    /// strength: no hand-back to retail's shadows at dawn, dusk or under a dim moon, where the
    /// characters' shadow fades with the light as the scenery's does (worldshadow::strength, twilight).
    /// Indoors (a fixed light, dark in every Mog House) the room's light always casts at the flat indoor strength,
    /// from where retail's silhouette falls from (step_room_light: the room's lamp), else its data direction under
    /// retail's silhouette rule (worldshadow::sun_direction).
    fn char_light(&self) -> Option<(Vec3, f32, bool)> {
        let l = self.lighting.as_ref()?;
        if l.fixed {
            let d = match self.room_light {
                Some(r) => r.light.travel(),
                None => worldshadow::sun_direction(l.dir)?,
            };
            return Some((d, worldshadow::INDOOR_STRENGTH, true));
        }
        let d = worldshadow::direction(l.dir)?;
        let d = worldshadow::held_sun(self.char_sun.get(), d);
        self.char_sun.set(Some(d));
        Some((d, self.shadow_strength(l.diffuse), false))
    }

    /// The Dynamic shadows' strength this frame for the zone's light of colour `diffuse`: by its colour and the clock
    /// (worldshadow::strength), the moon's at Night Shadows Moonlit a part of it.
    fn shadow_strength(&self, diffuse: Vec3) -> f32 {
        worldshadow::strength(diffuse, self.shadow_level) * worldshadow::night_share(self.night_shadows, self.night)
    }

    /// Whether the zone's sun shadow map is drawn: the cloud shadows come in only from then (clouds::Want::shadows),
    /// easing in rather than appearing with the first map.
    pub fn sun_map_drawn(&self) -> bool {
        self.world_shadow.as_ref().is_some_and(worldshadow::WorldShadow::drawn)
    }

    /// The cloud shadows this frame (clouds::Sky::shadow) at the Dynamic shadows' strength `st`, seen from `eye`: by
    /// day, outdoors, where the sky clouds draw (a dome over a cleared target, as cloud_frame).
    fn cloud_shadow(&self, st: f32, eye: Vec3) -> Option<[[f32; 4]; 3]> {
        let l = self.lighting.as_ref().filter(|l| !l.fixed && l.sky.is_some() && self.clear_color && !self.night)?;
        self.cloud_sky.shadow(-l.two[0], eye, st / worldshadow::STRENGTH)
    }

    /// Whether the lamps fill the Dynamic shadows this frame: Night Shadows Moonlit by night, outdoors (a room's fixed
    /// light casts only the characters', at the flat indoor strength).
    fn lamp_fill(&self) -> bool {
        self.night && self.night_shadows > 0 && self.lighting.as_ref().is_some_and(|l| !l.fixed)
    }

    /// Our own character's near map this frame (its matrix and half side): where the characters' map is drawn, at a
    /// level that has one, while the character casts. `actors` the map's casters, `done` the mips finished.
    fn near_map(&self, ws: &worldshadow::WorldShadow, actors: &[&ActorGpu], done: u64) -> Option<(Mat4, f32)> {
        let (_, size) = ws.near.as_ref()?;
        let (centre, radius) = self.near_focus?;
        let half = worldshadow::near_half(radius)?;
        let posed = |a: &&ActorGpu| a.skin.as_ref().is_some_and(|s| s.frame == self.pose_frame);
        actors.iter().any(|a| a.near_caster && a.casts_shadow(done) && posed(a)).then_some(())?;
        Some((worldshadow::near_matrix(self.char_light()?.0, centre, half, *size), half))
    }

    /// Whether area `area` (a 4cc, 0 the zone's) lights what stands in it with a light of its own this frame (a
    /// shop's fixed light in a town): the Dynamic shadows, cast by the zone's light, leave it alone (zone.wgsl sun_lit).
    pub fn area_lit(&self, area: u32) -> bool {
        area != 0
            && self
                .area_keys
                .iter()
                .position(|k| *k == area)
                .and_then(|i| self.area_lights.get(i))
                .is_some_and(Option::is_some)
    }

    /// The map whose actors take no retail shadow this frame around `target` (the client asks worldshadow::covers):
    /// the Dynamic shadows' characters' map; None draws retail's for all.
    pub fn shadow_cover(&self, target: Vec3) -> Option<Mat4> {
        self.char_shadow_light(target).map(|c| c.0)
    }

    /// Why the Dynamic characters' shadows are off this frame, or how `actor` stands in their map (diagnostics, log
    /// target "sunshadow"): the light's state, then the actor's (mips pending, too faded, not posed).
    pub fn char_shadow_state(&self, gpu: &Gpu, target: Vec3, actor: Option<&ActorGpu>) -> String {
        let light = match (&self.world_shadow, self.char_shadow_light(target)) {
            (None, _) => "off".to_string(),
            (_, Some((_, st, room))) => format!("dynamic{} (strength {st:.2})", if room { ", room light" } else { "" }),
            (_, None) => "dynamic, characters off (no poses, no light direction or config 0x3a)".to_string(),
        };
        let Some(a) = actor else { return format!("{light}; no actor") };
        let done = gpu.mips_done();
        let posed = a.skin.as_ref().is_some_and(|s| s.frame == self.pose_frame);
        format!(
            "{light}; actor mips {} (done {done}), alpha {:.2}, posed {posed}, refract {}, latched off {}",
            a.mips,
            a.alpha,
            a.refract.is_some(),
            a.shadow_off
        )
    }

    /// Dynamic shadows (ours) at `level` (config `shadows`: 0 Retail, 1 Low, 2 Medium, 3 High); made at the first use
    /// or a level change, dropped with their culling at Retail. render draws the scenery's only with an outdoor sun or
    /// moon, the characters' indoors too.
    pub fn prepare_world_shadow(&mut self, gpu: &Gpu, level: u32) {
        let level = level.min(3);
        if self.world_shadow.as_ref().map_or(0, |w| w.level) == level {
            return;
        }
        self.world_shadow = (level > 0).then(|| worldshadow::WorldShadow::new(gpu, &self.sil_layout, level));
        if level == 0 {
            self.shadow_cull = Default::default();
            if let Some(s) = &mut self.sub {
                s.shadow_cull = Default::default();
            }
        }
        self.bind_globals(gpu);
    }

    /// Indoors (a fixed light), `ticks` (1/60 s) on for the light the characters' map falls from: as retail's
    /// silhouette for our character at `at` on a floor taking `floor` (worldshadow::RoomCaster), eased; `ticks` None
    /// settles it there. Outdoors it is let go.
    pub fn step_room_light(&mut self, lights: &[lampshadow::Light], floor: [u8; 4], at: Vec3, ticks: Option<f32>) {
        let Some(l) = self.lighting.filter(|l| l.fixed) else {
            self.room_light = None;
            return;
        };
        self.room_light = Some(worldshadow::RoomCaster::step(self.room_light, lights, floor, at, l.actor_dir, ticks));
    }

    /// Indoors, `ticks` (1/60 s) on for each other character's own room light, as step_room_light's for ours: `casters`
    /// (actor id, the floor's lights, where it stands) this frame; those gone are dropped, new ones settle on their
    /// light (retail's silhouette keeps a light state per caster). Outdoors all are let go.
    pub fn step_room_casters(
        &mut self,
        lights: &[lampshadow::Light],
        casters: &[(u32, [u8; 4], Vec3)],
        ticks: Option<f32>,
    ) {
        let Some(l) = self.lighting.filter(|l| l.fixed) else {
            self.room_casters.clear();
            return;
        };
        self.room_casters.retain(|id, _| casters.iter().any(|c| c.0 == *id));
        for &(id, floor, at) in casters {
            let c = self.room_casters.get(&id).copied();
            self.room_casters.insert(id, worldshadow::RoomCaster::step(c, lights, floor, at, l.actor_dir, ticks));
        }
    }

    /// Indoors, actor `id`'s shadow cast along its own room light (step_room_casters) into the characters' map, which
    /// falls along ours: the shear (worldshadow::room_shear, about its floor at `floor_y`, where it stands: a rider's
    /// model sits up on the saddle) written into its pose this frame, before upload_poses, for the map's depth
    /// (zone.wgsl vs_char_shadow) and its own surface's lookups (lit_actor). Zero, as everywhere else, outdoors,
    /// without its own light, or posed in another frame.
    pub fn set_room_shear(&mut self, id: u32, actor: &ActorGpu, floor_y: f32) {
        debug_assert!(!self.poses_up, "set_room_shear after upload_poses");
        let Some(skin) = actor.skin.as_ref().filter(|s| s.frame == self.pose_frame) else { return };
        let s = self.room_shear(id, floor_y);
        if let Some(row) = self.poses.get_mut(skin.offset as usize / 16 + POSE_ROOM) {
            *row = s;
        }
    }

    /// set_room_shear's shear for actor `id` standing on floor y `floor_y`.
    fn room_shear(&self, id: u32, floor_y: f32) -> [f32; 4] {
        let map = self.char_light().filter(|l| l.2).map(|l| l.0);
        match (map, self.room_casters.get(&id)) {
            (Some(map), Some(c)) => worldshadow::room_shear(map, c.light.travel(), floor_y),
            _ => [0.0; 4],
        }
    }

    /// Whether the lamp shadows fall this frame: not in a fixed light's room, where the characters' map is the one
    /// shadow, cast from the room's lamp (step_room_light) as retail's silhouette is; a lamp's own shadow beside it
    /// doubled it.
    pub fn lamp_shadows_fall(&self) -> bool {
        !self.lighting.is_some_and(|l| l.fixed)
    }

    /// Lamp shadows (ours) at `level` (config `shadows`, as prepare_world_shadow): made at the first use or a level
    /// change, dropped at Retail. The client gives them the lights and casters each frame (lampshadow::Atlas::update).
    pub fn prepare_lamp_shadows(&mut self, gpu: &Gpu, level: u32) {
        let n = lampshadow::slots(level);
        if self.lamp_shadow.as_ref().map_or(0, |l| l.slots()) == n {
            return;
        }
        self.lamp_shadow = (n > 0).then(|| lampshadow::LampShadows::new(gpu, &self.sil_layout, level));
        self.bind_globals(gpu);
    }

    /// The globals' bindings again, after the shadows' maps were made or dropped.
    fn bind_globals(&mut self, gpu: &Gpu) {
        self.globals = globals_group(
            &gpu.device,
            &self.globals_layout,
            [&self.uniforms, &self.lights, &self.areas, &self.parts_gpu, &self.deltas_gpu],
            self.world_shadow.as_ref(),
            (self.lamp_shadow.as_ref(), &self.lamp_off),
            &self.world_off,
            &self.clamp_sampler,
            &self.probes,
            self.clouds.as_ref().map(clouds::Clouds::noise),
        );
    }

    /// Indirect Light (ours, render/probes.rs): on around `feet`, from the collision triangles `tris` gives (made
    /// again when `key`, the ground's, changes); off without feet and in a fixed light's room (its ambient is the
    /// room's, every probe in it would be shut in). `wait` bakes in place (the shot tools).
    pub fn update_probes(
        &mut self,
        gpu: &Gpu,
        on: bool,
        feet: Option<Vec3>,
        key: usize,
        tris: impl FnOnce() -> Vec<[Vec3; 3]>,
        wait: bool,
    ) {
        let room = self.lighting.is_some_and(|l| l.fixed);
        match feet.filter(|_| on && !room) {
            Some(f) => self.probes.update(gpu, f, self.daylight, key, tris, wait),
            None => self.probes.off(gpu),
        }
    }

    /// The world shadows' strength this frame and how many cascades render drew again (diagnostics, the benchmark);
    /// None while they are off.
    pub fn world_shadow_stats(&self) -> Option<(f32, usize)> {
        self.world_shadow.as_ref().map(|w| w.stats())
    }

    /// What the scenery shows that the world shadows' maps depend on: the sub-area and whether it shows, the hidden
    /// link, the link-999 placements, the camera list, Model Detail, and how many textures are still to go up.
    fn shown_key(&self) -> u64 {
        let sub = self.sub.as_ref().map_or(0, |s| (s.tex_base as u64) << 2 | (s.shown as u64) << 1 | 1);
        let list = (self.camera_list.0 as u64 ^ (self.camera_list.1.map_or(0, f32::to_bits) as u64) << 32)
            .wrapping_mul(0x9e37_79b9_7f4a_7c15);
        // Folded in as the list is: no bit of its own to collide with the link's or the pending count's.
        let detail = (self.detail.casters().high as u64 + 1).wrapping_mul(0xd6e8_feb8_6659_fd93);
        sub ^ (self.hidden as u64) << 32
            ^ (self.link999_off as u64) << 63
            ^ list
            ^ (self.pending.len() as u64) << 40
            ^ detail
    }

    /// The Dynamic shadows' frame (render/worldshadow.rs): the characters' map drawn (char_shadow_light, indoors too);
    /// the scenery's off without an outdoor light strong enough (night's change, dusk, a fixed indoor light), otherwise
    /// each stale cascade drawn again from the scenery the light's box holds (culled on the CPU through the cascade's
    /// matrix: a cached map is drawn rarely), a voyage's moving world every frame.
    fn world_shadow_pass(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        camera: &Camera,
        actors: &[&ActorGpu],
        done: u64,
    ) {
        let Some(ws) = &self.world_shadow else { return };
        ws.set_fill(self.lamp_fill());
        // The characters, every frame, cut out as drawn; the depth pass binds the globals without the maps (this one
        // can't be bound while drawn into).
        let chars = self.char_shadow_light(camera.target).zip(self.pose_gpu.as_ref());
        ws.set_chars(gpu, chars.map(|(c, _)| c));
        ws.set_near(gpu, None);
        // Indoors the shaders' facing test goes by the room light's direction, the map's.
        let room = self.char_light().filter(|l| l.2 && chars.is_some()).map(|l| l.0);
        // At strength 0 (the change at 6:00 and 18:00, a light too dark to cast) the maps would be thrown away.
        if let Some(((m, _, _), (_, group, _))) = chars.filter(|c| c.0.1 > 0.0) {
            // Not those standing in an area with a light of its own (a shop by a sunlit street): it casts nothing of
            // the zone's sun, and the client gives them retail's shadow (area_lit).
            let actors: Vec<&ActorGpu> = actors.iter().copied().filter(|a| !self.area_lit(a.area)).collect();
            let near = self.near_map(ws, &actors, done);
            ws.set_near(gpu, near);
            // Our own go into their near map; of the characters' map they keep what reaches past it (drawn first and
            // the near map's square erased, worldshadow::near_square).
            let (own, others): (Vec<&ActorGpu>, Vec<&ActorGpu>) =
                actors.into_iter().partition(|a| near.is_some() && a.near_caster);
            let erase = near.and_then(|(n, _)| worldshadow::near_square(m, n, ws.char_size));
            let mut depth = |view, offset, sets: [&[&ActorGpu]; 2], erase: Option<[u32; 4]>| {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("character shadow depth"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                for (k, actors) in sets.into_iter().enumerate() {
                    if let Some([x, y, w, h]) = erase.filter(|_| k == 1) {
                        pass.set_pipeline(&self.char_erase);
                        pass.set_scissor_rect(x, y, w, h);
                        pass.draw(0..3, 0..1);
                        pass.set_scissor_rect(0, 0, ws.char_size, ws.char_size);
                    }
                    pass.set_bind_group(0, &self.globals_plain, &[]);
                    pass.set_bind_group(3, &ws.matrix_group, &[offset]);
                    pass.set_pipeline(&self.char_depth);
                    self.draw_actor_depth(&mut pass, actors, group, done, Depth::Sun);
                }
            };
            depth(&ws.chars, worldshadow::WorldShadow::char_offset(), [&own, &others], erase);
            if let Some((view, _)) = ws.near.as_ref().filter(|_| near.is_some()) {
                depth(view, worldshadow::WorldShadow::near_offset(), [&own, &[]], None);
            }
        }
        let light = self.lighting.as_ref().filter(|l| !l.fixed).and_then(|l| {
            let st = self.shadow_strength(l.diffuse);
            (st > 0.0).then_some((worldshadow::direction(l.dir)?, st))
        });
        // Not before the zone's geometry, textures and mips are all up: a map drawn from placeholders would stay.
        let Some((d, st)) = light else {
            ws.set_cloud(None);
            ws.set(gpu, 0.0, room.unwrap_or(Vec3::Y));
            return;
        };
        let pixel = camera.fov_y / if self.view_height > 0 { self.view_height as f32 } else { 540.0 };
        ws.set_cloud(self.cloud_shadow(st, camera.eye).map(|[c, s, mut v]| {
            v[0] = pixel;
            [c, s, v]
        }));
        let dir = self.lighting.map_or(d, |l| l.dir);
        // Not drawn while geometry, textures or mips are still going up (a map drawn from placeholders would stay):
        // before the first map the shadows wait; a sub-area uploading keeps the maps already drawn, which its
        // finished textures (shown_key) then draw again.
        if !self.ready(gpu) {
            ws.set(gpu, if ws.drawn() { st } else { 0.0 }, dir);
            return;
        }
        let force = self.voyage != Mat4::IDENTITY || std::env::var_os("FFXI_WS_REDRAW").is_some();
        // Door and lift parts moving (move_part): drawn each frame they move, and once more as they stop.
        let moving = self.now <= self.parts_busy;
        for (k, j, vp) in ws.stale(gpu, d, camera.target, camera.eye, force, self.shown_key(), moving) {
            let view = cull::View {
                view_proj: vp,
                eye: camera.eye,
                voyage: self.voyage,
                clip: self.clip,
                detail: self.detail.casters(),
            };
            fn culled<'a>(
                gpu: &Gpu,
                src: &Option<(std::sync::Arc<cull::CullData>, std::sync::Arc<Vec<Instance>>)>,
                lock: &'a std::sync::OnceLock<Option<cull::CpuCull>>,
                instances: &wgpu::Buffer,
                encoder: &mut wgpu::CommandEncoder,
                view: &cull::View,
                mask: Option<&(Vec<bool>, Vec<bool>, f32)>,
            ) -> Option<(&'a cull::CpuCull, Vec<std::ops::Range<u32>>)> {
                let c = lock
                    .get_or_init(|| {
                        let (data, insts) = src.as_ref()?;
                        let c = cull::CpuCull::from_arc(gpu, data.clone(), insts)?;
                        c.set_mask(mask.map(|(a, b, r)| (a.as_slice(), b.as_slice(), *r)));
                        Some(c)
                    })
                    .as_ref()?;
                let placed =
                    c.run(encoder, instances, view, &c.runs_shown(view.view_proj, view.eye, view.clip, view.detail));
                Some((c, placed))
            }
            let zone = culled(
                gpu,
                &self.shadow_src,
                &self.shadow_cull,
                &self.instances,
                encoder,
                &view,
                self.list_mask.as_ref(),
            );
            let sub = self
                .sub
                .as_ref()
                .filter(|s| s.shown)
                .map(|s| (s, culled(gpu, &s.shadow_src, &s.shadow_cull, &s.instances, encoder, &view, None)));
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("world shadow depth"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &ws.layers[k][j],
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.globals_plain, &[]);
            pass.set_bind_group(1, &self.textures[0], &[]);
            pass.set_bind_group(3, &ws.matrix_group, &[worldshadow::WorldShadow::slot(k, j)]);
            let geos = [
                Some((&self.vertices, &self.indices, &self.instances, &self.draws, zone)),
                sub.map(|(s, c)| (&s.vertices, &s.indices, &s.instances, &s.draws, c)),
            ];
            for (vertices, indices, instances, draws, culled) in geos.into_iter().flatten() {
                pass.set_vertex_buffer(1, culled.as_ref().map_or(instances, |(c, _)| &c.out).slice(..));
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
                let mut pipe = usize::MAX;
                // The opaque and the cut-outs cast; plain blended meshes (water, glass, ground layers) don't.
                for d in draws.iter().filter(|d| d.mode != 2) {
                    let cut = (d.mode != 0) as usize;
                    for (a, (_, range)) in d.runs().into_iter().enumerate() {
                        let range = match &culled {
                            Some((c, placed)) => placed[c.run_of(d.args[a])].clone(),
                            None => range,
                        };
                        if range.is_empty() {
                            continue;
                        }
                        if pipe != cut {
                            pass.set_pipeline(&self.world_depth[cut]);
                            pipe = cut;
                        }
                        if cut == 1 {
                            pass.set_bind_group(1, &self.textures[d.texture], &[]);
                        }
                        pass.draw_indexed(d.first_index..d.first_index + d.index_count, d.base_vertex, range);
                    }
                }
            }
        }
        ws.set(gpu, st, dir);
    }

    /// Ambient occlusion (ours) on or off at the scene's `size`; made at the first use.
    pub fn prepare_ssao(&mut self, gpu: &Gpu, on: bool, size: [u32; 2]) {
        if !on {
            self.ssao = None;
            return;
        }
        let format = self.color_format;
        self.ssao.get_or_insert_with(|| ssao::Ssao::new(gpu, format)).resize(gpu, size);
    }

    /// Grass (ours) as the config wants it around the camera in scene `scene`, or off; `source` is what a worker reads
    /// the scene's ground and the plants from. `wait`: until all in reach is there (the shot tools).
    pub fn prepare_grass(
        &mut self,
        gpu: &Gpu,
        look: &grass::Look,
        scene: u16,
        eye: Vec3,
        wait: bool,
        source: impl FnOnce() -> grass::Source,
    ) {
        let Some(level) = grass::level(look.setting, look.range).map(|l| l.within(self.clip[0])) else {
            self.grass = None;
            return;
        };
        if self.grass.as_ref().is_none_or(|g| !g.matches(scene)) {
            let pipe = gpu.pipes.grass(self.color_format);
            self.grass = Some(grass::Grass::new(gpu, pipe, scene, level, source()));
        }
        if let Some(g) = &mut self.grass {
            g.set_level(level);
            // The lamps Lighting Enhanced lit, as the ground's instances have them (apply_lamps).
            g.set_lamps(&self.lamps_last);
            g.set_shares(look.shares);
            g.update(gpu, eye, look.shape, wait);
        }
    }

    /// The grass's squares and tufts held, and the tufts drawn (diagnostics).
    pub fn grass_stats(&self, camera: &Camera, aspect: f32) -> Option<(usize, usize, u32)> {
        self.grass.as_ref().map(|g| g.stats(camera.view_proj(aspect), camera.eye))
    }

    /// Water reflections and Enhanced Graphics' Water (ours, render/reflect.rs), each on or off; the pass is made at
    /// the first use in a zone with water. `on`: reflections; `water`: Water's level (0 Retail, 1 Enhanced: the
    /// surface's own look, with or without the reflections).
    pub fn prepare_reflections(&mut self, gpu: &Gpu, on: bool, water: u32) {
        let surface = water >= 1;
        if !(on || surface) || (self.water.is_empty() && self.levels.is_empty()) {
            self.reflections = None;
            return;
        }
        let r = self.reflections.get_or_insert_with(|| {
            reflect::Reflections::new(
                gpu,
                self.color_format,
                self.water.clone(),
                self.levels.clone(),
                self.shore.clone(),
            )
        });
        r.reflect = on;
        r.surface = surface;
        r.high = water >= 2;
    }

    /// Builds the shore field before the next frame (render/shore.rs; the shot tools draw a single one).
    pub fn build_shore(&self) {
        self.shore.build_now();
    }

    /// Water reflections over `color` (the scene, after the actors; `color_tex` its texture when it can be copied).
    #[allow(clippy::too_many_arguments)]
    pub fn render_reflections(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        color_tex: Option<&wgpu::Texture>,
        depth: &wgpu::TextureView,
        camera: &Camera,
        aspect: f32,
        actors: &[&ActorGpu],
    ) {
        let Some(mut r) = self.reflections.take() else { return };
        // Water's High: the scenery mirrored in the nearest water level, into the first layer, faded in and out.
        let (scene, fade) = r.scene_plane(camera.eye, self.now / 60.0);
        // The sky clouds in the water (render/clouds.rs): from the mirrored camera when the scene is mirrored (its
        // layer draws them), else the frame's own (the water's rays use only the sky). The mirrored camera without
        // reflect::scene_mirror's oblique near plane: that changes only the depth, and tilts the far plane the clouds
        // find each pixel's ray through behind the eye for part of the view.
        let (cvp, ceye) = scene.map_or((camera.view_proj(aspect), camera.eye), |h| {
            (camera.proj(aspect) * camera.view() * reflect::mirror(h), reflect::mirror(h).transform_point3(camera.eye))
        });
        let frame = self.cloud_frame(cvp, ceye);
        let water_clouds = self.clouds.as_ref().and_then(|c| c.prepare_water(gpu, frame.as_ref(), &self.cloud_sky));
        let sky_clouds = water_clouds.is_some();
        r.set_clouds(water_clouds);
        let mirrored = if r.reflect || scene.is_some() {
            self.mirror_actors(gpu, encoder, &mut r, color_tex, camera, aspect, actors, scene, sky_clouds)
        } else {
            None
        };
        let (u, _) = self.frame_uniforms(camera, aspect);
        let (sun, sun_color, ambient) = self.water_light();
        let params = reflect::Params {
            view_proj: u.view_proj,
            proj: camera.proj(aspect).to_cols_array_2d(),
            view_inv: camera.view().inverse().to_cols_array_2d(),
            eye: u.eye,
            forward: (camera.target - camera.eye).normalize_or_zero().extend(0.0).to_array(),
            info: [u.sky_info[0], self.encode_gamma as u32 as f32, self.now / 60.0, 0.0],
            clear: u.clear,
            fog_color: u.fog_color,
            fog: [u.fog[0], u.fog[1], NEAR, FAR],
            sky_colors: u.sky_colors,
            sky_stops: u.sky_stops,
            mirror_heights: [reflect::NO_PLANE; 4],
            levels: [[0.0; 4]; reflect::MAX_LEVELS],
            counts: [0.0; 4],
            water: [r.surface as u32 as f32, r.reflect as u32 as f32, self.water_rain[0], self.water_rain[1]],
            sun,
            sun_color,
            ambient,
            motion: [0.0; 4],
            shore: [0.0; 4],
            horizon: [0.0; 4],
            scene: [(scene.is_some() && mirrored.is_some()) as u32 as f32, fade, 0.0, 0.0],
        };
        r.draw(gpu, encoder, color, color_tex, depth, params, self.encode_gamma, mirrored);
        self.reflections = Some(r);
    }

    /// The light on Water's surface (render/reflect.rs Params): the way to the sun or moon with how strongly it
    /// glints (none below the horizon, in a room's fixed light, or at the 6:00 / 18:00 change, worldshadow::twilight),
    /// the light's colour, and the ambient light's (foam is lit by both). The sky clouds over the sun or moon
    /// (clouds::Sky::veil: eased, slow) dim its glint as they dim it.
    fn water_light(&self) -> ([f32; 4], [f32; 4], [f32; 4]) {
        let Some(l) = self.lighting.as_ref() else { return ([0.0, -1.0, 0.0, 0.0], [0.0; 4], [1.0; 4]) };
        let glint = match l.dir.try_normalize() {
            Some(d) if !l.fixed && d.y > 0.0 => {
                let lum = l.diffuse.dot(Vec3::new(0.299, 0.587, 0.114));
                // The moon's while the sun is under the horizon (clouds::CloudFrame::of).
                // Only where the clouds are drawn (a cleared sky: render's cloud_frame).
                let veil = if self.clear_color { self.cloud_sky.veil[(l.two[0].y <= 0.0) as usize] } else { 0.0 };
                (lum / 0.3).clamp(0.0, 1.0) * self.shadow_level.clamp(0.0, 1.0) * (1.0 - veil)
            }
            _ => 0.0,
        };
        let to_light = l.dir.try_normalize().map_or(Vec3::NEG_Y, |d| -d);
        (to_light.extend(glint).to_array(), l.diffuse.extend(1.0).to_array(), l.ambient.extend(1.0).to_array())
    }

    /// The effect water for this frame's effects draw (after render_reflections; render/reflect.rs FxWater), handed
    /// to `eg.water`. None with both Reflections and Water off, or no water level in the zone (with Water alone the
    /// sheets still draw first, render/reflect.rs water_first).
    pub fn fx_water(
        &mut self,
        gpu: &Gpu,
        eg: &effects::EffectsGpu,
        depth: &wgpu::TextureView,
    ) -> Option<reflect::FxWater> {
        self.reflections.as_mut()?.fx_water(gpu, eg.tex_layout(), eg.outs(), depth)
    }

    /// Characters mirrored in the reflecting plane under their feet (ours, render/reflect.rs): those within
    /// reflect::MIRROR_REACH of the eye over a plane (`PlaneGrid::under`, one cell lookup each), at most
    /// reflect::MIRROR_PLANES planes a frame taken nearest character first, each plane's drawn again through its
    /// mirrored camera into its own half-size layer, which only surfaces at that height read. Fading characters and
    /// shine overlays are left out (a solid reflection of a fading character would show more than the character).
    /// Linear apart from sorting the few characters in reach; nothing is drawn when none stands over a plane. The
    /// layers' heights when any holds this frame's.
    ///
    /// `scene` (Water's High, reflect::scene_plane): the first layer is that level's, and holds the whole scene
    /// mirrored in it (`mirror_scene`) with its characters over it; without Reflections (`r.reflect`) the other
    /// planes' characters are left out. `sky_clouds`: the sky clouds go over its sky (clouds::Clouds::draw_water,
    /// prepared from the mirrored camera).
    #[allow(clippy::too_many_arguments)]
    fn mirror_actors(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        r: &mut reflect::Reflections,
        color_tex: Option<&wgpu::Texture>,
        camera: &Camera,
        aspect: f32,
        actors: &[&ActorGpu],
        scene: Option<f32>,
        sky_clouds: bool,
    ) -> Option<[f32; 4]> {
        let t = color_tex?;
        let done = gpu.mips_done();
        let reach = reflect::MIRROR_REACH * reflect::MIRROR_REACH;
        let mut near: Vec<(f32, &ActorGpu)> = actors
            .iter()
            .copied()
            .filter(|a| {
                self.pose_gpu.is_some()
                    && a.mips <= done
                    && a.refract.is_none()
                    && a.alpha >= 1.0
                    && a.skin.as_ref().is_some_and(|s| s.frame == self.pose_frame)
            })
            .map(|a| (a.origin.distance_squared(camera.eye), a))
            .filter(|(d, _)| *d < reach)
            .collect();
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut planes: Vec<(f32, Vec<&ActorGpu>)> = scene.map(|h| (h, Vec::new())).into_iter().collect();
        for (_, a) in near {
            let Some(h) = r.planes.under(a.origin) else { continue };
            // On the mirrored scene's level: a drawn face lies within LEVEL_TOL of its level's height.
            if let Some(p) = planes.first_mut().filter(|p| scene == Some(p.0) && (p.0 - h).abs() <= reflect::LEVEL_TOL)
            {
                p.1.push(a);
            } else if let Some(p) = planes.iter_mut().find(|p| (p.0 - h).abs() < 0.1) {
                p.1.push(a);
            } else if r.reflect && planes.len() < reflect::MIRROR_PLANES {
                planes.push((h, vec![a]));
            }
        }
        if planes.is_empty() {
            return None;
        }
        while self.mirror_globals.len() < planes.len() {
            let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mirror uniforms"),
                size: std::mem::size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            // Mirrored actors are lit as the zone is, without its world shadows (as portraits).
            let group = globals_group(
                &gpu.device,
                &self.globals_layout,
                [&buf, &self.lights, &self.areas, &self.parts_gpu, &self.deltas_gpu],
                None,
                (None, &self.lamp_off),
                &self.world_off,
                &self.clamp_sampler,
                &self.probes_off,
                None,
            );
            self.mirror_globals.push((buf, group));
        }
        let (mut u, clear) = self.frame_uniforms(camera, aspect);
        let vp = Mat4::from_cols_array_2d(&u.view_proj);
        let plain = u;
        // The whole scene: from the mirrored eye, nothing under the water.
        let whole_view = scene.map(|h| reflect::scene_mirror(camera.view(), camera.proj(aspect), camera.eye, h));
        for (k, (h, _)) in planes.iter().enumerate() {
            u = plain;
            if let (Some((svp, eye)), Some(h_scene)) = (whole_view.filter(|_| k == 0), scene) {
                u.view_proj = svp.to_cols_array_2d();
                u.inv_view_proj = svp.inverse().to_cols_array_2d();
                u.eye = [eye.x, eye.y, eye.z, 1.0];
                u.view = (camera.view() * reflect::mirror(h_scene)).to_cols_array_2d();
                // Through a mirror: zone.wgsl turns the bumps' frame round.
                u.lod[3] = 1.0;
            } else {
                u.view_proj = (vp * reflect::mirror(*h)).to_cols_array_2d();
                u.view = (camera.view() * reflect::mirror(*h)).to_cols_array_2d();
            }
            gpu.queue.put(&self.mirror_globals[k].0, 0, bytemuck::bytes_of(&u));
        }
        let (colours, depth) = r.layer(gpu, [t.width(), t.height()], self.color_format);
        let (colours, depth) = (colours.to_vec(), depth.clone());
        let mut heights = [reflect::NO_PLANE; 4];
        for (k, (h, list)) in planes.iter().enumerate() {
            heights[k] = *h;
            let whole = whole_view.filter(|_| k == 0);
            let culled = whole.map(|(svp, eye)| self.mirror_scene_cull(encoder, k, svp, eye));
            let [cr, cg, cb] = clear;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if whole.is_some() { "mirrored scene" } else { "mirrored actors" }),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &colours[k],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(if whole.is_some() {
                            wgpu::Color { r: cr as f64, g: cg as f64, b: cb as f64, a: 1.0 }
                        } else {
                            wgpu::Color::TRANSPARENT
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.mirror_globals[k].1, &[]);
            if let Some(c) = &culled {
                self.draw_mirror_scene(&mut pass, c);
                // The sky clouds over its sky where the scenery left it (a far-plane depth test).
                if let Some(cl) = self.clouds.as_ref().filter(|_| sky_clouds && self.lighting.is_some()) {
                    cl.draw_water(&mut pass);
                    pass.set_bind_group(0, &self.mirror_globals[k].1, &[]);
                }
            }
            let Some((_, pose_group, _)) = &self.pose_gpu else { continue };
            pass.set_pipeline(&self.skin_pipeline);
            for a in list {
                let Some(skin) = a.skin.as_ref() else { continue };
                pass.set_bind_group(2, pose_group, &[skin.offset]);
                pass.set_bind_group(3, self.gear_group(gpu, a), &[]);
                pass.set_vertex_buffer(0, skin.vertices.slice(..));
                for (tex, range, wep) in &a.draws {
                    if *wep != NO_WEP && a.hidden_weps & (1 << wep) != 0 {
                        continue;
                    }
                    pass.set_bind_group(1, &a.textures[*tex], &[]);
                    pass.draw(range.clone(), 0..1);
                }
            }
        }
        Some(heights)
    }

    /// The scenery's culling for the whole scene mirrored (Water's High) through `vp` from `eye`, with mirror layer
    /// `k`'s globals: on the GPU, its passes again into the zone's culled instances (the zone pass has drawn from
    /// them already; the next frame culls again first), or on the CPU.
    fn mirror_scene_cull(&self, encoder: &mut wgpu::CommandEncoder, k: usize, vp: Mat4, eye: Vec3) -> MirrorCull {
        let group = &self.mirror_globals[k].1;
        let sub = self.sub.as_ref().filter(|s| s.shown);
        if let Some((_, pipes)) = &self.cull_gpu {
            if let Some(c) = &self.cull {
                c.run(encoder, group, pipes);
            }
            if let Some(c) = sub.and_then(|s| s.cull.as_ref()) {
                c.run(encoder, group, pipes);
            }
        }
        let view = cull::View { view_proj: vp, eye, voyage: self.voyage, clip: self.clip, detail: self.detail };
        let mut cpu = |c: &cull::CpuCull, src: &wgpu::Buffer| {
            c.run(encoder, src, &view, &c.runs_shown(vp, eye, self.clip, self.detail))
        };
        MirrorCull {
            zone_shown: self.cull.as_ref().map(|c| c.runs_shown(vp, eye, self.clip, self.detail)).unwrap_or_default(),
            zone_placed: self.cpu_cull.as_ref().map(|c| cpu(c, &self.instances)).unwrap_or_default(),
            sub_shown: sub
                .and_then(|s| s.cull.as_ref())
                .map(|c| c.runs_shown(vp, eye, self.clip, self.detail))
                .unwrap_or_default(),
            sub_placed: match sub {
                Some(SubGeometry { cpu_cull: Some(c), instances, .. }) => cpu(c, instances),
                _ => Vec::new(),
            },
        }
    }

    /// The whole scene mirrored (Water's High) into a mirror layer's pass, its globals bound: the sky, then the
    /// zone's scenery and a shown sub-area's, mode by mode, both sides of each face (`draw_scenery_pipes` flip). No grass,
    /// furniture, ships or ambient occlusion (the reflection is half size and bent by the ripples).
    fn draw_mirror_scene(&self, pass: &mut wgpu::RenderPass, c: &MirrorCull) {
        if self.lighting.is_some() && self.clear_color {
            pass.set_pipeline(&self.sky_pipeline);
            pass.set_bind_group(1, &self.textures[0], &[]);
            pass.draw(0..3, 0..1);
        }
        let (zone_inst, zone_args) = match (&self.cull, &self.cpu_cull) {
            (Some(g), _) => (&g.out, Some(Culled::Gpu(g, &g.args, c.zone_shown.as_slice()))),
            (None, Some(g)) => (&g.out, Some(Culled::Cpu(g, c.zone_placed.as_slice()))),
            (None, None) => (&self.instances, None),
        };
        let sub = self.sub.as_ref().filter(|s| s.shown).map(|s| {
            let culled = match (&s.cull, &s.cpu_cull) {
                (Some(g), _) => (&g.out, Some(Culled::Gpu(g, &g.args, c.sub_shown.as_slice()))),
                (None, Some(g)) => (&g.out, Some(Culled::Cpu(g, c.sub_placed.as_slice()))),
                (None, None) => (&s.instances, None),
            };
            (s, culled)
        });
        let mut bound = usize::MAX;
        for mode in 0..4u8 {
            // Each mode its own pipelines (the cache below is by cull and kind, not mode).
            let mut pipe = usize::MAX;
            pass.set_vertex_buffer(1, zone_inst.slice(..));
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
            for d in self.draws.iter().filter(|d| d.mode == mode) {
                self.draw_scenery_pipes(pass, d, mode, &mut bound, &mut pipe, zone_args, false, true);
            }
            if let Some((s, (inst, args))) = &sub {
                pass.set_vertex_buffer(1, inst.slice(..));
                pass.set_vertex_buffer(0, s.vertices.slice(..));
                pass.set_index_buffer(s.indices.slice(..), wgpu::IndexFormat::Uint16);
                for d in s.draws.iter().filter(|d| d.mode == mode) {
                    self.draw_scenery_pipes(pass, d, mode, &mut bound, &mut pipe, *args, false, true);
                }
            }
        }
    }

    /// The faded actors' offscreen target at the scene target's size (`scene`: the texture render draws into), in the
    /// pipelines' colour format. Without it render blends a faded actor triangle by triangle.
    pub fn prepare_faded(&mut self, gpu: &Gpu, scene: &wgpu::Texture) {
        let format = self.color_format;
        if self.faded_rt.as_ref().is_some_and(|(t, _, _)| t.size() == scene.size() && t.format() == format) {
            return;
        }
        let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("faded actor target"),
            size: scene.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = t.create_view(&Default::default());
        let g = view_bind_group(gpu, &self.texture_layout, &self.sampler, &view);
        self.faded_rt = Some((t, view, g));
    }
}

/// A faded actor's pixels in a w x h target: its box's NDC rect grown by a quarter of its size and 8 px each way (the
/// motion reaches past the box), as x, y, width, height; the whole target without a rect, none when it is off it.
fn faded_rect(screen: Option<[f32; 4]>, w: u32, h: u32) -> Option<[u32; 4]> {
    let Some([x0, y0, x1, y1]) = screen else { return Some([0, 0, w, h]) };
    let (mx, my) = ((x1 - x0) * 0.25, (y1 - y0) * 0.25);
    let (fw, fh) = (w as f32, h as f32);
    let l = (((x0 - mx) * 0.5 + 0.5) * fw - 8.0).floor().clamp(0.0, fw) as u32;
    let r = (((x1 + mx) * 0.5 + 0.5) * fw + 8.0).ceil().clamp(0.0, fw) as u32;
    let t = ((0.5 - (y1 + my) * 0.5) * fh - 8.0).floor().clamp(0.0, fh) as u32;
    let b = ((0.5 - (y0 - my) * 0.5) * fh + 8.0).ceil().clamp(0.0, fh) as u32;
    (r > l && b > t).then(|| [l, t, r - l, b - t])
}

impl ZoneRenderer {
    /// Actors with the refraction pass (scheduler ops 0x48 / 0x49), in the given order (farthest first, retail's sorted
    /// list): per actor the scene so far is copied whole (FUN_10025870 into DAT_10456e6c), then its batches, its shine
    /// and the refraction pass (FUN_1002dc10 -> FUN_10025330) sampling that copy at the pixel's screen point shifted
    /// by (L P11, L P22) / w. Without a copyable target they draw plainly.
    pub fn render_refraction(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        color_tex: Option<&wgpu::Texture>,
        depth: &wgpu::TextureView,
        camera: &Camera,
        aspect: f32,
        actors: &[&ActorGpu],
    ) {
        self.render_refraction_at(gpu, encoder, color, color_tex, depth, camera, aspect, actors, 0);
    }

    /// render_refraction from uniform slot `base` on: one actor at a time among the effects, each its slot.
    pub fn render_refraction_at(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        color_tex: Option<&wgpu::Texture>,
        depth: &wgpu::TextureView,
        camera: &Camera,
        aspect: f32,
        actors: &[&ActorGpu],
        base: usize,
    ) {
        let done = gpu.mips_done();
        let list: Vec<&ActorGpu> = actors
            .iter()
            .copied()
            .filter(|a| {
                a.mips <= done && a.refract.is_some() && a.skin.as_ref().is_some_and(|s| s.frame == self.pose_frame)
            })
            .take(SHINE_SLOTS.saturating_sub(base))
            .collect();
        if list.is_empty() || self.pose_gpu.is_none() {
            return;
        }
        let src = color_tex.filter(|t| t.usage().contains(wgpu::TextureUsages::COPY_SRC));
        if let Some(t) = src
            && self.refract_copy.as_ref().is_none_or(|(c, _)| c.size() != t.size() || c.format() != t.format())
        {
            let c = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("actor refraction copy"),
                size: t.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: t.format(),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[t.format().remove_srgb_suffix()],
            });
            // Read as the zone pass wrote it: raw bytes when the shaders encode gamma themselves.
            let vf = if self.encode_gamma { t.format().remove_srgb_suffix() } else { t.format() };
            let view = c.create_view(&wgpu::TextureViewDescriptor { format: Some(vf), ..Default::default() });
            let g = view_bind_group(gpu, &self.texture_layout, &self.sampler, &view);
            self.refract_copy = Some((c, g));
        }
        let proj = camera.proj(aspect);
        let (p00, p11) = (proj.x_axis.x, proj.y_axis.y);
        let Some((_, group, _)) = &self.pose_gpu else { return };
        for (i, a) in list.iter().enumerate() {
            let slot = base + i;
            let (Some(rf), Some(skin)) = (a.refract, a.skin.as_ref()) else { continue };
            let off = (slot as u64 * SHINE_STRIDE) as u32;
            gpu.queue.put(
                &self.refract_buf,
                off as u64,
                bytemuck::cast_slice(&[rf.level, rf.r, a.alpha, 0.0, p00, p11, 0.0, 0.0]),
            );
            if let (Some(t), Some((c, _))) = (src, self.refract_copy.as_ref()) {
                encoder.copy_texture_to_texture(t.as_image_copy(), c.as_image_copy(), t.size());
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("actor refraction"),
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
            });
            pass.set_bind_group(0, &self.globals, &[]);
            pass.set_bind_group(2, group, &[skin.offset]);
            pass.set_vertex_buffer(0, skin.vertices.slice(..));
            let shown = |wep: u8| wep == NO_WEP || a.hidden_weps & (1 << wep) == 0;
            pass.set_pipeline(&self.skin_pipeline);
            pass.set_bind_group(3, self.gear_group(gpu, a), &[]);
            for (tex, range, wep) in &a.draws {
                if shown(*wep) {
                    pass.set_bind_group(1, &a.textures[*tex], &[]);
                    pass.draw(range.clone(), 0..1);
                }
            }
            // Its shine in a slot from the top of the shine buffer (render's take the bottom).
            if let Some(s) = a.shine
                && let Some(tex) = self.shine_tex.get(&s.key)
            {
                let so = (SHINE_SLOTS - 1 - slot) as u64 * SHINE_STRIDE;
                gpu.queue.put(
                    &self.shine_buf,
                    so,
                    bytemuck::cast_slice(&[s.u, s.v, shine_wrap(), 0.0, s.tf[0], s.tf[1], s.tf[2], s.tf[3]]),
                );
                pass.set_pipeline(&self.shine_pipeline);
                pass.set_bind_group(3, self.shine_group(gpu, a, skin), &[so as u32]);
                pass.set_bind_group(1, tex, &[]);
                for (_, range, wep) in &a.draws {
                    if shown(*wep) {
                        pass.draw(range.clone(), 0..1);
                    }
                }
            }
            if let Some((_, g)) = self.refract_copy.as_ref().filter(|_| src.is_some()) {
                pass.set_pipeline(&self.refract_pipeline);
                pass.set_bind_group(1, g, &[]);
                pass.set_bind_group(3, &self.refract_group, &[off]);
                for (_, range, wep) in &a.draws {
                    if shown(*wep) {
                        pass.draw(range.clone(), 0..1);
                    }
                }
            }
        }
    }

    /// One model: both-sided models in one draw; otherwise the normal instances culled back, the mirrored front.
    /// `args`: the culled draws' indirect arguments (render/cull.rs), each run's at its slot.
    fn draw_scenery(
        &self,
        pass: &mut wgpu::RenderPass,
        d: &Draw,
        mode: u8,
        bound: &mut usize,
        pipe: &mut usize,
        culled: Option<Culled>,
    ) {
        self.draw_scenery_pipes(pass, d, mode, bound, pipe, culled, false, false)
    }

    /// `furn`: the furniture pipelines for a blended mode (depth writes on, no bias). `flip`: drawn through a mirror
    /// (which turns every face's winding round): both sides of every face.
    #[allow(clippy::too_many_arguments)]
    fn draw_scenery_pipes(
        &self,
        pass: &mut wgpu::RenderPass,
        d: &Draw,
        mode: u8,
        bound: &mut usize,
        pipe: &mut usize,
        culled: Option<Culled>,
        furn: bool,
        flip: bool,
    ) {
        let furn = furn && mode >= 2;
        let runs = d.runs();
        let live = |k: usize| {
            !runs[k].1.is_empty()
                && match culled {
                    None => true,
                    Some(Culled::Gpu(c, _, shown)) => shown[c.run_of(d.args[k])],
                    Some(Culled::Cpu(c, placed)) => !placed[c.run_of(d.args[k])].is_empty(),
                }
        };
        if !live(0) && !live(1) {
            return;
        }
        if d.texture != *bound {
            pass.set_bind_group(1, &self.textures[d.texture], &[]);
            *bound = d.texture;
        }
        let bump = d.bump.filter(|_| mode == 0).and_then(|b| self.bump_groups.get(b));
        if let Some(g) = bump {
            pass.set_bind_group(2, g, &[]);
        }
        for (k, (c, range)) in runs.clone().into_iter().enumerate() {
            if !live(k) {
                continue;
            }
            // The cull modes: none, back, front (the pipelines' `culls`). Through the mirror both sides draw: the
            // scenery is open shells, and seen from under the water a bank's back faces stand for the earth inside it
            // (culled, the sky showed through the reflection's shores).
            let c = if flip { 0 } else { c };
            let want = if bump.is_some() {
                8 + c
            } else if furn {
                16 + c
            } else {
                c
            };
            if *pipe != want {
                let normal =
                    if furn { &self.scenery_furn[mode as usize - 2][c] } else { &self.scenery[mode as usize][c] };
                pass.set_pipeline(self.wire(c).unwrap_or(if bump.is_some() { &self.scenery_bump[c] } else { normal }));
                *pipe = want;
            }
            match culled {
                Some(Culled::Gpu(_, a, _)) => pass.draw_indexed_indirect(a, d.args[k] as u64 * 20),
                Some(Culled::Cpu(c, placed)) => pass.draw_indexed(
                    d.first_index..d.first_index + d.index_count,
                    d.base_vertex,
                    placed[c.run_of(d.args[k])].clone(),
                ),
                None => pass.draw_indexed(d.first_index..d.first_index + d.index_count, d.base_vertex, range),
            }
        }
    }
}

/// The device with the neural rendering engine's Vulkan features, when an engine with vana_nr_dispatch is installed
/// and the device has them (render/upscale/vkdevice.rs); None for the usual device. Sets upscale::neural_status.
fn neural_device(adapter: &wgpu::Adapter, desc: &wgpu::DeviceDescriptor) -> Option<(wgpu::Device, wgpu::Queue)> {
    upscale::set_vulkan(adapter.get_info().backend == wgpu::Backend::Vulkan);
    let status = match upscale::external::probe() {
        _ if upscale::engine_outdated() => Err("the engine is from another release".to_string()),
        Ok((_, true)) if adapter.get_info().backend == wgpu::Backend::Vulkan => Ok(()),
        Ok((_, true)) => Err("neural rendering needs the Vulkan backend".to_string()),
        Ok(_) => Err("the engine has no vana_nr_dispatch".to_string()),
        Err(e) => Err(e),
    };
    #[cfg(any(target_os = "linux", windows))]
    let made = status.and_then(|()| upscale::vkdevice::open(adapter, desc));
    #[cfg(not(any(target_os = "linux", windows)))]
    let made: Result<(wgpu::Device, wgpu::Queue), String> = status.and(Err("Vulkan only".to_string()));
    match made {
        Ok(d) => {
            upscale::set_neural_status(Ok(()));
            Some(d)
        }
        Err(e) => {
            if upscale::external::library_path().exists() {
                log::warn!("neural rendering unavailable: {e}");
            }
            upscale::set_neural_status(Err(e));
            None
        }
    }
}

/// ActorGpu::pose_key: everything a GPU pose is made from.
fn pose_key(
    ch: &std::sync::Arc<crate::dat::character::Character>,
    layers: &[anim::JobLayer],
    over: [f32; 2],
    model: Mat4,
    look: Option<anim::HeadLook>,
    grips: &[(u16, u16)],
    hidden_weps: u16,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    let mut floats = |v: &[f32]| v.iter().for_each(|f| f.to_bits().hash(&mut h));
    floats(&model.to_cols_array());
    floats(&over);
    for l in layers {
        floats(&[l.frame, l.weight]);
    }
    if let Some(k) = look {
        floats(&[k.weight, k.drop]);
        [k.point, k.p3, k.p4.1].iter().for_each(|p| floats(&p.to_array()));
    }
    for l in layers {
        match l.src {
            anim::AnimSrc::Model(i) => (0usize, i).hash(&mut h),
            anim::AnimSrc::File(f, i) => (std::sync::Arc::as_ptr(f) as usize, i).hash(&mut h),
        }
        (l.start, l.over).hash(&mut h);
    }
    (std::sync::Arc::as_ptr(ch) as usize, look.map(|k| (k.bones, k.two)), grips, hidden_weps).hash(&mut h);
    h.finish()
}

/// The zone shader's group 0 (zone.wgsl): uniforms, point lights, areas, door parts, sway deltas, lamp shadows, then
/// the Dynamic shadows' uniform, maps and comparison and the characters' map (`world`'s, or `off`'s in their place),
/// then the Indirect Light's probes, the Dynamic shadows' near map and the lamps' maps, and the cloud shadows' noise
/// (`cloud`, the sky clouds' once made, else `off`'s stand-in).
#[allow(clippy::too_many_arguments)]
fn globals_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffers: [&wgpu::Buffer; 5],
    world: Option<&worldshadow::WorldShadow>,
    (lamps, lamp_off): (Option<&lampshadow::LampShadows>, &wgpu::Buffer),
    off: &worldshadow::Off,
    clamp: &wgpu::Sampler,
    probes: &probes::Probes,
    cloud: Option<&wgpu::TextureView>,
) -> wgpu::BindGroup {
    let (uniform, near, far, chars, own) = match world {
        Some(w) => (&w.uniform, &w.maps[0], w.far(), &w.chars, w.near.as_ref().map_or(&off.map, |n| &n.0)),
        None => (&off.uniform, &off.maps, &off.maps, &off.map, &off.map),
    };
    let (lamp_uniform, lamp_maps) = lamps.map_or((lamp_off, &off.maps), |l| (&l.uniform, &l.array));
    let mut entries: Vec<wgpu::BindGroupEntry> = buffers
        .iter()
        .enumerate()
        .map(|(k, b)| wgpu::BindGroupEntry { binding: k as u32, resource: b.as_entire_binding() })
        .collect();
    entries.extend([
        wgpu::BindGroupEntry { binding: 5, resource: lamp_uniform.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 6, resource: uniform.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(near) },
        wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(far) },
        wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::Sampler(&off.cmp) },
        // '#' placements' stage 0: the scenery sampler clamped.
        wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::Sampler(clamp) },
        wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(chars) },
        wgpu::BindGroupEntry { binding: 12, resource: probes.uniform.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 13, resource: wgpu::BindingResource::TextureView(&probes.view) },
        wgpu::BindGroupEntry { binding: 14, resource: wgpu::BindingResource::TextureView(own) },
        wgpu::BindGroupEntry { binding: 15, resource: wgpu::BindingResource::TextureView(lamp_maps) },
        wgpu::BindGroupEntry { binding: 16, resource: wgpu::BindingResource::TextureView(cloud.unwrap_or(&off.cloud)) },
        wgpu::BindGroupEntry { binding: 17, resource: wgpu::BindingResource::Sampler(&off.cloud_samp) },
    ]);
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("globals"), layout, entries: &entries })
}

/// The zone shader (zone.wgsl) with the cloud shadows' cover (cloud_shadow.wgsl) after it.
pub const ZONE_WGSL: &str = concat!(include_str!("zone.wgsl"), include_str!("cloud_shadow.wgsl"));

pub fn depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            // COPY_SRC: the effects copy it to soften glows against the scenery (render/effects.rs).
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// Renders several frames of one scene offscreen, one PNG each.
pub fn render_pngs(
    scene: &ZoneScene,
    frames: &[(&Camera, &std::path::Path)],
    width: u32,
    height: u32,
) -> Result<usize> {
    render_pngs_with(scene, frames, width, height, &|_, _| Vec::new())
}

/// As render_pngs, with actors built once by `setup` and drawn in every frame.
pub fn render_pngs_with(
    scene: &ZoneScene,
    frames: &[(&Camera, &std::path::Path)],
    width: u32,
    height: u32,
    setup: &dyn Fn(&Gpu, &mut ZoneRenderer) -> Vec<ActorGpu>,
) -> Result<usize> {
    let lit: Vec<_> = frames.iter().map(|(c, p)| (*c, *p, None)).collect();
    render_pngs_lit(scene, &lit, width, height, setup)
}

/// As render_pngs_with, each frame with optional retail lighting (dat/weather.rs).
pub fn render_pngs_lit(
    scene: &ZoneScene,
    frames: &[(&Camera, &std::path::Path, Option<crate::dat::weather::Lighting>)],
    width: u32,
    height: u32,
    setup: &dyn Fn(&Gpu, &mut ZoneRenderer) -> Vec<ActorGpu>,
) -> Result<usize> {
    render_pngs_post(scene, frames, width, height, setup, &mut |_, _, _, _, _, _, _| Ok(()))
}

/// Draws over the scene in each frame (after the zone pass, same targets): gpu, encoder, colour, depth, camera,
/// lighting.
pub type PostDraw<'a> = dyn FnMut(
        &Gpu,
        &mut wgpu::CommandEncoder,
        (&wgpu::TextureView, &wgpu::Texture),
        &wgpu::TextureView,
        &Camera,
        Option<&crate::dat::weather::Lighting>,
        &mut ZoneRenderer,
    ) -> Result<()>
    + 'a;

/// As render_pngs_lit, with `post` drawing over each frame.
pub fn render_pngs_post(
    scene: &ZoneScene,
    frames: &[(&Camera, &std::path::Path, Option<crate::dat::weather::Lighting>)],
    width: u32,
    height: u32,
    setup: &dyn Fn(&Gpu, &mut ZoneRenderer) -> Vec<ActorGpu>,
    post: &mut PostDraw,
) -> Result<usize> {
    let gpu = Gpu::headless()?;
    // A plain (not sRGB) target: the scene is written and blended in gamma space, as D3D8 did; its bytes are the PNG's.
    let format = wgpu::TextureFormat::Rgba8Unorm;
    // FFXI_EG_TONE_MAPPING=1|2 (ours): the scene drawn into Tone Mapping's float target and mapped to the frame by the
    // scaling pass with Neutral or Filmic, as the client does (render/tonemap.rs).
    // FFXI_EG_TONE_EXPOSURE / FFXI_EG_TONE_WHITE: its Exposure and White Point in percent.
    let tone = crate::enhanced::Enhanced::from_env().map_or(tonemap::Tone::from(0), |e| {
        let e = e.gated(crate::enhanced::Caps::running());
        tonemap::Tone { curve: e.tone_mapping, exposure: e.tone_exposure, white: e.tone_white }
    });
    let hdr = tonemap::op(tone.curve) > 0.0;
    let scene_format = if hdr { tonemap::HDR_FORMAT } else { format };
    let mut renderer = ZoneRenderer::new(&gpu, scene, scene_format);
    // FFXI_WORLD_SHADOWS=1|2 (ours): world sun shadows at Low / High (render/worldshadow.rs); FFXI_WS_REDRAW draws
    // their maps every frame (their cost when the cache refreshes).
    if let Some(level) = std::env::var("FFXI_WORLD_SHADOWS").ok().and_then(|v| v.parse::<u32>().ok()) {
        renderer.prepare_world_shadow(&gpu, level);
    }
    let actors = setup(&gpu, &mut renderer);
    let actor_refs: Vec<&ActorGpu> = actors.iter().collect();
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let out_view = target.create_view(&Default::default());
    let row = (width * 4).div_ceil(256) * 256;
    // FFXI_FSR1=1..4 / FFXI_CATROM=1..4 (ours): the scene drawn at that quality's render size (render/fsr1.rs) and
    // scaled to the frame by FSR 1 (RCAS at FFXI_FSR1_SHARP percent, default 50) or by the plain Catmull-Rom
    // scaling pass, as the client does; the frames compare the two with a native one.
    let env_q = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u32>().ok()).filter(|q| (1..=4).contains(q));
    let up = env_q("FFXI_FSR1").map(|q| (q, true)).or_else(|| env_q("FFXI_CATROM").map(|q| (q, false)));
    let sharp = std::env::var("FFXI_FSR1_SHARP").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(50);
    // FFXI_FSR3=0..4 (ours): FSR 3.1 at that quality (0 Native AA), FFXI_FSR3_FRAMES (default 32) jittered frames
    // of the still camera accumulated, the last one written; sharpness FFXI_FSR1_SHARP. FFXI_UPSCALER: another temporal
    // upscaler in its place at that quality (config `upscaler`: 2 the external engine, 4 DLSS).
    let fsr3_q = std::env::var("FFXI_FSR3").ok().and_then(|v| v.parse::<u32>().ok()).filter(|q| *q <= 4);
    let fsr3_frames = std::env::var("FFXI_FSR3_FRAMES").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(32).max(1);
    // FFXI_SWAY_STEP=T: the renderer clock (from FFXI_SWAY_TICKS) moves T ticks a frame through FSR 3.1's frames, so
    // the written frame is the last of a swaying run (one run a frame makes a sequence: FFXI_FSR3_FRAMES N, N + 1, ...).
    // It moves the grass, the sky and part animation; mesh sway stays at FFXI_SWAY_TICKS.
    let sway_step = std::env::var("FFXI_SWAY_STEP").ok().and_then(|v| v.parse::<f32>().ok());
    let up_kind = std::env::var("FFXI_UPSCALER")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|k| upscale::temporal(*k))
        .unwrap_or(1);
    // DLSS for a shot needs NGX running now: no plainly scaled frame passed off as DLSS.
    if fsr3_q.is_some() && up_kind == upscale::dlss::DLSS {
        upscale::dlss::status().map_err(|e| anyhow::anyhow!("DLSS: {e}"))?;
        if !upscale::dlss::runtime_present() {
            anyhow::bail!(
                "DLSS: no runtime in {} (choose DLSS in the client once to download it)",
                upscale::dlss::runtime_dir().display()
            );
        }
    }
    let mut fsr3 = fsr3_q.map(|_| upscale::Upscale::new(&gpu));
    let mut scale = (up.is_some() || fsr3.is_some() || hdr).then(|| scale::SceneScale::new(&gpu, format));
    let (rw, rh) = match (up, fsr3_q) {
        (_, Some(q)) => {
            let r = upscale::render_size([width, height], q);
            (r[0], r[1])
        }
        (Some((q, _)), None) => {
            let r = fsr1::render_size([width, height], q);
            (r[0], r[1])
        }
        (None, None) => (width, height),
    };
    // The texture LOD bias the client gives the upscalers (FFXI_LODBIAS=0: none, to compare).
    if std::env::var("FFXI_LODBIAS").as_deref() != Ok("0") && (up.is_some_and(|u| u.1) || fsr3.is_some()) {
        set_lod_bias(upscale::lod_bias(rw, width, fsr3.is_some()));
    }
    let (view, depth, scene_target) = match scale.as_mut() {
        Some(s) => s.target(&gpu, [rw, rh], hdr),
        None => (out_view.clone(), depth_view(&gpu.device, width, height), target.clone()),
    };
    // The scene's own view, for FSR 3.1.
    let raw = scale.as_ref().and_then(|s| s.raw_view()).unwrap_or_else(|| view.clone());
    let mut scale_up = |encoder: &mut wgpu::CommandEncoder, upscaled: Option<(&wgpu::TextureView, [u32; 2])>| {
        if let Some(s) = scale.as_mut() {
            let fsr1 = up.and_then(|(_, fsr)| fsr.then_some(sharp));
            s.blit(&gpu, encoder, &out_view, [width, height], [1.0; 3], None, false, 0, fsr1, upscaled, tone);
        }
    };
    let out_size = [width, height];
    let (width, height) = (rw, rh);
    // The scene effects their FFXI_ switches turn on (render/scenefx.rs), over the frame after the post step (and in
    // FFXI_BENCH's frames, so their cost is in its times).
    let fx_want = scenefx::Want::from_env();
    // FFXI_VOLUMETRIC_FOG's frames are in FFXI_WEATHER's weather (the number or the tag), the mist drifted to
    // FFXI_VOL_CLOCK seconds (37 by default: the same picture each run); FFXI_VOL_TURN: the camera's eased turning
    // (radians a second) the halos fade by, for frame sequences.
    let vol_tag = std::env::var("FFXI_WEATHER")
        .ok()
        .map(|v| v.parse::<u16>().map_or(v.clone(), |n| crate::dat::weather::weather_tag(n).to_string()))
        .unwrap_or_default();
    let vol_clock = std::env::var("FFXI_VOL_CLOCK").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(37.0);
    let vol_turn = std::env::var("FFXI_VOL_TURN").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    let mut scene_fx = fx_want.any().then(|| scenefx::SceneFx::new(scene_format));
    if let Some(fx) = scene_fx.as_mut() {
        fx.prepare(&gpu, fx_want, [width, height]);
        // FFXI_WET_GROUND's frames are soaked, the ripples caught at a fixed moment (the same picture each run).
        fx.set_rain(rain::Wetness::soaked(1.3));
        // FFXI_WEATHER_PARTICLES's frames show the kind FFXI_WEATHER (the weather's number or tag, as zone-shot's
        // --weather) brings, in full, at a fixed moment, lit by the first frame's light.
        let weather = std::env::var("FFXI_WEATHER").ok().and_then(|v| {
            v.parse::<u16>().ok().or_else(|| crate::dat::weather::table_find(0, v.as_bytes().try_into().ok()?))
        });
        if let Some((kind, heavy)) = weather.and_then(weatherfx::kind_of).filter(|_| fx_want.air.any()) {
            let mut air = weatherfx::Air::full(kind, heavy, 37.0);
            if let Some(l) = frames.first().and_then(|f| f.2.as_ref()) {
                air.light = weatherfx::light_of(l);
            }
            air.kinds[kind].density *= weatherfx::strength_share(fx_want.air.strength);
            fx.set_air(air);
        }
        // FFXI_BENCH's frames have no lamp scan: the volume's worst case, every halo it draws, round the target.
        if fx_want.vol != 0
            && let Some((camera, ..)) = frames.first()
        {
            let ring = (0..volfog::NEAREST).map(|k| {
                let a = k as f32 * 2.399_963;
                let r = 4.0 + 1.5 * k as f32;
                volfog::Source::of(camera.target + Vec3::new(a.cos() * r, -3.0, a.sin() * r), 0x8060_80a0, 1.0, 12.0)
            });
            fx.set_volume(&volfog::Volume::full(
                &vol_tag,
                fx_want.vol,
                &ring.collect::<Vec<_>>(),
                camera.eye,
                vol_clock,
            ));
        }
    }
    // FFXI_SKY_CLOUDS=1|2: the sky's clouds (render/clouds.rs) in FFXI_WEATHER's weather (the number or the tag) in
    // full, the wind at FFXI_SKY_CLOCK seconds (60 by default: the same picture each run). FFXI_SKY_AMOUNT and
    // FFXI_SKY_ZONE (the wind's direction) as the client has them.
    if let Some(strength) =
        std::env::var("FFXI_SKY_CLOUDS").ok().and_then(|v| v.parse::<u32>().ok()).filter(|n| *n != 0)
    {
        let num = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(d);
        let mut sky =
            clouds::Sky::full(&vol_tag, num("FFXI_SKY_ZONE", 100.0) as u16, strength, num("FFXI_SKY_CLOCK", 60.0));
        sky.amount(num("FFXI_SKY_AMOUNT", 100.0) as u32);
        // FFXI_CLOUD_SHADOWS=1: their shadows too (with the world shadows on).
        if std::env::var("FFXI_CLOUD_SHADOWS").is_ok_and(|v| v != "0") {
            sky = sky.with_shadows();
        }
        renderer.set_clouds(&gpu, sky);
    }
    // FFXI_BENCH=N: the first view N more times after a warm-up, its time a frame printed (GPU-bound offscreen).
    if let (Some(n), Some((camera, _, lighting))) =
        (std::env::var("FFXI_BENCH").ok().and_then(|v| v.parse::<u32>().ok()), frames.first())
    {
        renderer.lighting = *lighting;
        // With timestamps, the GPU's time for render() too (one pair a frame, up to 2048 frames).
        let ts = gpu
            .device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
        let n = n.min(2048);
        // FFXI_REFLECTIONS=1 / FFXI_EG_WATER: the water in the bench's frames too, as zone-shot draws it.
        let refl = std::env::var("FFXI_REFLECTIONS").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0) > 0;
        let caps = crate::enhanced::Caps::detect(&gpu.adapter.get_info());
        let water = crate::enhanced::Enhanced::from_env().map_or(0, |e| e.gated(caps).water);
        if refl || water > 0 {
            renderer.prepare_reflections(&gpu, refl, water);
        }
        let qs = ts.then(|| {
            gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("bench"),
                ty: wgpu::QueryType::Timestamp,
                count: n * 2,
            })
        });
        let mut run = |k: u32, timed: bool| -> Result<(f32, Option<f32>)> {
            let t = std::time::Instant::now();
            for f in 0..k {
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                let q = qs.as_ref().filter(|_| timed);
                if let Some(q) = q {
                    encoder.write_timestamp(q, f * 2);
                }
                let aspect = width as f32 / height as f32;
                // FSR 3.1 (FFXI_FSR3): the jittered frame, its snapshots and the upscaler, as the shot does.
                let mut cam = **camera;
                if let (Some(f), Some(q)) = (fsr3.as_mut(), fsr3_q) {
                    cam.jitter = f.begin(&gpu, out_size, q, scene_format, true).1;
                    renderer.snaps = f.targets.as_ref().map(|t| {
                        (scene_target.clone(), [t.snap_opaque.clone(), t.snap_blend.clone(), t.snap_pre_fx.clone()])
                    });
                    renderer.motion_target = f.motion_target().map(|mut m| {
                        m.vp = cam.steady().view_proj(aspect);
                        m.prev_vp = m.vp;
                        m
                    });
                }
                renderer.render(&gpu, &mut encoder, &view, &depth, &cam, aspect, &actor_refs);
                if refl || water > 0 {
                    renderer.render_reflections(
                        &gpu,
                        &mut encoder,
                        &view,
                        Some(&scene_target),
                        &depth,
                        &cam,
                        aspect,
                        &actor_refs,
                    );
                }
                if let Some((scene, s)) = renderer.snaps.as_ref().filter(|_| fsr3.is_some()) {
                    upscale::snap(&mut encoder, scene, &s[2]);
                }
                if let Some(fx) = &scene_fx {
                    let frame = renderer.fx_frame(&cam, aspect);
                    fx.draw(&gpu, &mut encoder, &view, &depth, &frame);
                }
                let out = fsr3.as_mut().and_then(|f| {
                    f.frame_camera = Some(upscale::FrameCamera { camera: cam, aspect });
                    f.run(&gpu, &mut encoder, &raw, &depth, up_kind, sharp, 0, false)
                });
                scale_up(&mut encoder, out.as_ref().map(|(v, sz)| (v, *sz)));
                if let Some(q) = q {
                    encoder.write_timestamp(q, f * 2 + 1);
                }
                gpu.queue.submit([encoder.finish()]);
            }
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None })?;
            let wall = t.elapsed().as_secs_f32() * 1000.0 / k as f32;
            let Some(q) = qs.as_ref().filter(|_| timed) else { return Ok((wall, None)) };
            let size = k as u64 * 16;
            let resolve = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let read = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut e = gpu.device.create_command_encoder(&Default::default());
            e.resolve_query_set(q, 0..k * 2, &resolve, 0);
            e.copy_buffer_to_buffer(&resolve, 0, &read, 0, size);
            gpu.queue.submit([e.finish()]);
            read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None })?;
            let ticks: Vec<u64> =
                bytemuck::cast_slice(&read.slice(..).get_mapped_range().map_err(|e| anyhow::anyhow!("{e:?}"))?)
                    .to_vec();
            let period = gpu.queue.get_timestamp_period() as f64;
            let total: f64 = ticks.chunks(2).map(|p| p[1].saturating_sub(p[0]) as f64 * period).sum();
            Ok((wall, Some((total / 1e6 / k as f64) as f32)))
        };
        run(20, false)?;
        let (wall, gpu_ms) = run(n, true)?;
        println!(
            "bench: {wall:.3} ms a frame over {n} frames at {width}x{height} ({} draws), gpu {}",
            renderer.draw_count(),
            gpu_ms.map_or("n/a".into(), |g| format!("{g:.3} ms"))
        );
        if let Some(c) = &renderer.cull {
            let (live, all, inst) = c.stats(&gpu);
            println!("cull: {live} of {all} indirect draws have an instance; {inst} instances drawn");
        }
        if let Some(c) = &renderer.cpu_cull {
            println!("cull (CPU): {} instances drawn", c.drawn());
        }
        if let Some((st, redrawn)) = renderer.world_shadow_stats() {
            println!("world shadows: strength {st:.2}, {redrawn} cascades drawn in the last frame");
        }
    }
    // Every pass of a camera starts from the same clock, so a stepped run ends at the same tick each time.
    let sway_base = renderer.now;
    for (camera, path, lighting) in frames {
        renderer.lighting = *lighting;
        let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (row * out_size[1]) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        renderer.update_leak(&gpu, camera, width as f32 / height as f32);
        let aspect = width as f32 / height as f32;
        // FSR 3.1: the frames before the written one, each jittered, accumulated into the upscaler's history.
        let mut jittered = **camera;
        if let (Some(f), Some(q)) = (fsr3.as_mut(), fsr3_q) {
            for k in 0..fsr3_frames {
                if let Some(s) = sway_step {
                    renderer.now = sway_base + k as f32 * s;
                }
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                let (_, jitter) = f.begin(&gpu, out_size, q, scene_format, true);
                jittered.jitter = jitter;
                renderer.snaps = f.targets.as_ref().map(|t| {
                    (scene_target.clone(), [t.snap_opaque.clone(), t.snap_blend.clone(), t.snap_pre_fx.clone()])
                });
                renderer.motion_target = f.motion_target().map(|mut m| {
                    m.vp = jittered.steady().view_proj(aspect);
                    m.prev_vp = m.vp;
                    m
                });
                if k + 1 == fsr3_frames {
                    break;
                }
                renderer.render(&gpu, &mut encoder, &view, &depth, &jittered, aspect, &actor_refs);
                if let Some((scene, s)) = &renderer.snaps {
                    upscale::snap(&mut encoder, scene, &s[2]);
                }
                f.frame_camera = Some(upscale::FrameCamera { camera: jittered, aspect });
                f.run(&gpu, &mut encoder, &raw, &depth, up_kind, sharp, 0, false);
                gpu.queue.submit([encoder.finish()]);
                f.after_submit(&gpu);
            }
        }
        let camera = &&jittered;
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.render(&gpu, &mut encoder, &view, &depth, camera, width as f32 / height as f32, &actor_refs);
        renderer.render_refraction(
            &gpu,
            &mut encoder,
            &view,
            Some(&scene_target),
            &depth,
            camera,
            width as f32 / height as f32,
            &actor_refs,
        );
        // An error (a GPU short of what the pass needs) stops before the frame is written over an older one.
        post(&gpu, &mut encoder, (&view, &scene_target), &depth, camera, lighting.as_ref(), &mut renderer)?;
        // FSR 3.1: the snapshot before the effects, as the client takes it.
        if let Some((scene, s)) = renderer.snaps.as_ref().filter(|_| fsr3.is_some()) {
            upscale::snap(&mut encoder, scene, &s[2]);
        }
        if let Some(fx) = &mut scene_fx {
            if fx_want.vol != 0 {
                let src = &renderer.halo_sources;
                let mut v = volfog::Volume::full(&vol_tag, fx_want.vol, src, camera.eye, vol_clock);
                v.turn = vol_turn;
                fx.set_volume(&v);
            }
            let frame = renderer.fx_frame(camera, width as f32 / height as f32);
            fx.draw(&gpu, &mut encoder, &view, &depth, &frame);
        }
        let out = fsr3.as_mut().and_then(|f| {
            f.frame_camera = Some(upscale::FrameCamera { camera: **camera, aspect });
            f.run(&gpu, &mut encoder, &raw, &depth, up_kind, sharp, 0, false)
        });
        if fsr3_q.is_some() && up_kind == upscale::dlss::DLSS && out.is_none() {
            anyhow::bail!("DLSS gave no frame (see the log)");
        }
        scale_up(&mut encoder, out.as_ref().map(|(v, sz)| (v, *sz)));
        let (width, height) = if up.is_some() || fsr3.is_some() { (out_size[0], out_size[1]) } else { (width, height) };
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        gpu.queue.submit([encoder.finish()]);
        readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None })?;
        let data = readback.slice(..).get_mapped_range().map_err(|e| anyhow::anyhow!("mapping readback: {e:?}"))?;
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            pixels.extend_from_slice(&data[(y * row) as usize..(y * row + width * 4) as usize]);
        }
        drop(data);
        readback.unmap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.write_header()?.write_image_data(&pixels)?;
    }
    Ok(renderer.draw_count())
}

#[cfg(test)]
mod refract_tests {
    use super::Refract;

    /// FUN_100d6d30: TFACTOR alpha 0x80 -> 0, 0x40 -> 0x40, 0x0b -> 0x75, 0xff -> 0x81 (it wraps).
    #[test]
    fn refract_tf_alpha() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert_eq!(Refract::tf_alpha(0x80), 0.0);
        assert!(
            near(Refract::tf_alpha(0x40), 0.250_980)
                && near(Refract::tf_alpha(0x0b), 0.458_824)
                && near(Refract::tf_alpha(0xff), 0.505_882)
        );
    }
}

#[cfg(test)]
mod furniture_tests {
    /// A lamp the leak's light displaces moves to a free slot; one already there is not doubled.
    #[test]
    fn leak_keeps_lamps() {
        assert_eq!(super::with_lamps([9, 0, 0, 0], [0, 0, 0, 0], Some([4, 0, 0, 0])), [9, 4, 0, 0]);
        assert_eq!(super::with_lamps([0, 0, 0, 0], [0, 0, 0, 0], Some([4, 5, 0, 0])), [4, 5, 0, 0]);
        assert_eq!(super::with_lamps([4, 0, 0, 0], [0, 3, 0, 0], Some([4, 3, 0, 0])), [4, 0, 0, 0]);
        assert_eq!(super::with_lamps([1, 2, 3, 6], [0, 0, 0, 0], Some([4, 5, 7, 8])), [1, 2, 3, 6]);
    }

    /// FUN_101844c0: l_01 at table slot 0 is light 1; no l_01, no light.
    #[test]
    fn furniture_lights() {
        assert_eq!(super::furniture_lights(&[u32::from_le_bytes(*b"l_01")]), [1, 0, 0, 0]);
        assert_eq!(super::furniture_lights(&[]), [0; 4]);
    }
}

#[cfg(test)]
mod faded_tests {
    /// A centred box a quarter of the target across grows by a quarter of its size and 8 px; none is the whole target,
    /// and a rect off the target is skipped.
    #[test]
    fn faded_rect_grows_and_clamps() {
        assert_eq!(super::faded_rect(Some([-0.25, -0.25, 0.25, 0.25]), 800, 400), Some([242, 117, 316, 166]));
        assert_eq!(super::faded_rect(None, 800, 400), Some([0, 0, 800, 400]));
        assert_eq!(super::faded_rect(Some([-1.5, -0.2, 1.5, 0.2]), 800, 400).map(|r| (r[0], r[2])), Some((0, 800)));
        assert_eq!(super::faded_rect(Some([2.0, 0.0, 2.5, 0.5]), 800, 400), None);
    }

    /// The zone pipelines, the faded actors' offscreen and composite passes among them, build and validate (WGSL
    /// included) for the scene formats in use.
    #[test]
    fn zone_pipes_build() {
        let Ok(gpu) = super::Gpu::headless() else {
            eprintln!("no GPU: skipped");
            return;
        };
        for f in [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8UnormSrgb] {
            let p = gpu.pipes.zone(f);
            assert_eq!(p.color_format, f);
        }
    }

    /// A one-bone character of one untextured quad, a yalm wide and two tall.
    fn quad() -> crate::dat::character::Character {
        use crate::dat::character::{Bone, Corner, Group, Influence, MeshPart, Skeleton};
        let v = |x: f32, y: f32| {
            vec![Influence { bone: 0, pos: glam::Vec3::new(x, y, 0.0), normal: glam::Vec3::Z, weight: 1.0 }]
        };
        let c = |vertex: u16| Corner { vertex, uv: [0.5; 2] };
        let group = Group {
            texture: String::new(),
            triangles: vec![[c(0), c(1), c(2)], [c(0), c(2), c(3)]],
            light: 1.0,
            part: 0,
            shine: Default::default(),
        };
        crate::dat::character::Character {
            skeleton: Skeleton {
                name: String::new(),
                bones: vec![Bone { parent: 0, term: 0, rot: glam::Quat::IDENTITY, pos: glam::Vec3::ZERO }],
                points: Vec::new(),
                point_rots: Vec::new(),
                look_limits: [[0.0; 3]; 2],
                boxes: Vec::new(),
                spheres: Vec::new(),
            },
            parts: vec![MeshPart {
                name: String::new(),
                mirrored: false,
                vertices: vec![v(-0.5, 0.0), v(0.5, 0.0), v(0.5, -2.0), v(-0.5, -2.0)],
                groups: vec![group],
                cloth: false,
                sim: None,
                hides: 0,
            }],
            textures: Vec::new(),
            animations: Vec::new(),
            size_info: [0xFF; 4],
            motions: Default::default(),
            schedulers: Vec::new(),
            files: Vec::new(),
            part_files: Vec::new(),
            cib: [-1; 3],
            ranged: -1,
            pc: None,
            mount: None,
            init_hidden: Default::default(),
            grips: [None; 2],
            blur: None,
            env: None,
            log: Vec::new(),
            packed: None,
            skin: None,
        }
    }

    /// Grass around the camera draws, and its sway into the upscaler's motion, without validation errors; off, nothing
    /// is kept.
    #[test]
    fn zone_renders_with_grass() {
        let Ok(gpu) = super::Gpu::headless() else { return };
        let scene = crate::dat::zone::ZoneScene {
            regions: vec![],
            collision: None,
            placements: vec![],
            meshes: vec![],
            textures: vec![],
            warnings: vec![],
            light_keys: vec![],
            paths: Default::default(),
            camera_lists: Default::default(),
            list_base: 0,
            sway: Default::default(),
            bumps: vec![],
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut r = super::ZoneRenderer::new(&gpu, &scene, format);
        let target = |format| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        };
        let tex = target(format);
        let depth = super::depth_view(&gpu.device, 64, 64);
        let camera = super::Camera {
            jitter: glam::Vec2::ZERO,
            eye: glam::Vec3::new(8.0, -2.0, 2.0),
            target: glam::Vec3::new(8.0, 0.0, 10.0),
            up: glam::Vec3::NEG_Y,
            fov_y: 1.0,
        };
        let shape = super::grass::Shape::of(100, 100, 1.0, 1.0);
        // The blades alone, then with two plants (one can't be read), then off.
        let mut plants = crate::grasslib::DEFAULT;
        (plants[6], plants[7]) = (100, 100);
        for (setting, shares) in [(3, crate::grasslib::DEFAULT), (1, plants), (0, plants)] {
            let look = super::grass::Look { setting, range: 0, shares, shape };
            let source = || super::grass::Source {
                field: Box::new(|| Ok(crate::grass::test_meadow())),
                plant: Box::new(|i| {
                    anyhow::ensure!(i == 6, "no plant");
                    let mip = |k: u32| vec![200u8; ((crate::grasslib::SIDE >> k).pow(2) * 4) as usize];
                    Ok(vec![(0..crate::grasslib::MIPS).map(mip).collect(); 2])
                }),
            };
            r.prepare_grass(&gpu, &look, 1, camera.eye, true, source);
            let there = r.grass.as_ref().map(|g| g.there());
            assert_eq!(there, (setting != 0).then(|| if setting == 1 { vec![6] } else { vec![] }));
            let drawn = r.grass_stats(&camera, 1.0).map(|s| s.2);
            assert_eq!(drawn.is_some_and(|n| n > 0), setting != 0, "{setting}: {drawn:?}");
            r.motion_target = Some(super::upscale::MotionTarget {
                view: target(super::upscale::OBJECT_MOTION_FORMAT).create_view(&Default::default()),
                vp: camera.view_proj(1.0),
                prev_vp: camera.view_proj(1.0),
                size: [64, 64],
            });
            // Nobody posed: the sway's motion does not wait for an actor.
            let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
            for now in [100.0, 101.0] {
                r.now = now;
                let mut enc = gpu.device.create_command_encoder(&Default::default());
                r.render(&gpu, &mut enc, &tex.create_view(&Default::default()), &depth, &camera, 1.0, &[]);
                gpu.queue.submit([enc.finish()]);
            }
            assert!(r.motion_prev.is_none());
            assert_eq!(r.grass.as_ref().map(|g| g.motion_from()), (setting != 0).then_some(Some(100.0)));
            let err = pollster::block_on(scope.pop());
            assert!(err.is_none(), "{setting}: {err:?}");
        }
        assert!(r.grass.is_none());
    }

    /// The scenery's LOD instances (FUN_1017c9c0): a placement with all three meshes gets a band each; with both
    /// distances 0 the medium one is left out (its band would read as "always") and only the low mesh draws past 0.
    /// Every band's instance is culled by the high mesh's box.
    #[test]
    fn lod_bands_and_boxes() {
        use crate::dat::zone::{Mmb, Model, Placement, Vertex};
        let mesh = |name: &str, half: f32| Mmb {
            name: name.into(),
            min: [-half; 3],
            max: [half; 3],
            models: vec![Model {
                texture: String::new(),
                blending: 0,
                vertices: [[-half, -half, -half], [half, half, half], [half, -half, half]]
                    .map(|pos| Vertex { pos, normal: [0.0, -1.0, 0.0], color: !0, uv: [0.0; 2], delta: [0.0; 3] })
                    .to_vec(),
                indices: vec![0, 1, 2],
                strip: false,
            }],
            animated: false,
            mesh_type: 0,
        };
        let place = |lod: [f32; 2]| Placement {
            name: "rock_h".into(),
            translate: [0.0; 3],
            rotate: [0.0; 3],
            scale: [1.0; 3],
            lights: [0; 4],
            link: 0,
            area: 0,
            id: 0,
            lod,
            world: false,
            own_dist: None,
            normalize: false,
            deferred: false,
        };
        let scene = |lod: [f32; 2]| crate::dat::zone::ZoneScene {
            regions: vec![],
            collision: None,
            placements: vec![place(lod)],
            meshes: vec![mesh("rock_h", 8.0), mesh("rock_m", 4.0), mesh("rock_l", 1.0)],
            textures: vec![],
            warnings: vec![],
            light_keys: vec![],
            paths: Default::default(),
            camera_lists: Default::default(),
            list_base: 0,
            sway: Default::default(),
            bumps: vec![],
        };
        let bands = |lod: [f32; 2]| -> Vec<[f32; 2]> {
            super::ZoneGeometry::build(&scene(lod)).matrices.iter().map(|i| [i.band[0], i.band[1]]).collect()
        };
        assert_eq!(bands([10.0, 20.0]), [[-1.0, 100.0], [100.0, 400.0], [400.0, f32::MAX]]);
        // The larger of the two is the far one.
        assert_eq!(bands([20.0, 10.0]), [[-1.0, 400.0], [400.0, 400.0], [400.0, f32::MAX]]);
        assert_eq!(bands([0.0, 20.0]), [[-1.0, 0.0], [0.0, 400.0], [400.0, f32::MAX]]);
        assert_eq!(bands([0.0, 0.0]), [[-1.0, 0.0], [0.0, f32::MAX]]);
        // A first distance below zero and larger in size: far² (tested first) ends the high mesh's band.
        assert_eq!(bands([-10.0, 5.0]), [[-1.0, 25.0], [25.0, 25.0], [25.0, f32::MAX]]);
        // A NaN first distance fails both compares: the high mesh at any distance. A NaN second leaves the first.
        assert_eq!(bands([f32::NAN, 5.0]), [[0.0, 0.0]]);
        assert_eq!(bands([10.0, f32::NAN]), [[-1.0, 100.0], [100.0, 100.0], [100.0, f32::MAX]]);
        // A high mesh with nothing to draw: each instance is culled by its own mesh's box.
        let mut bare = scene([10.0, 20.0]);
        bare.meshes[0].models[0].indices.clear();
        assert_eq!(super::ZoneGeometry::build(&bare).cull.half_extents(), vec![[0.0; 3], [4.0; 3], [1.0; 3]]);
        let geo = super::ZoneGeometry::build(&scene([10.0, 20.0]));
        assert_eq!(geo.cull.half_extents(), vec![[8.0; 3]; 3]);
    }

    /// An empty zone renders at every Shadows level with a character drawn into a lamp's shadow map, the maps made,
    /// bound and dropped again, without validation errors.
    #[test]
    fn zone_renders_with_lamp_shadows() {
        let Ok(gpu) = super::Gpu::headless() else { return };
        let scene = crate::dat::zone::ZoneScene {
            regions: vec![],
            collision: None,
            placements: vec![],
            meshes: vec![],
            textures: vec![],
            warnings: vec![],
            light_keys: vec![],
            paths: Default::default(),
            camera_lists: Default::default(),
            list_base: 0,
            sway: Default::default(),
            bumps: vec![],
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut r = super::ZoneRenderer::new(&gpu, &scene, format);
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: 8, height: 8, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth = super::depth_view(&gpu.device, 8, 8);
        let camera = super::Camera {
            jitter: glam::Vec2::ZERO,
            eye: glam::Vec3::new(0.0, -2.0, 5.0),
            target: glam::Vec3::ZERO,
            up: glam::Vec3::NEG_Y,
            fov_y: 1.0,
        };
        let light = super::lampshadow::Light {
            slot: 3,
            pos: glam::Vec3::new(1.0, -3.0, 0.0),
            range: 8.0,
            power: 10.0,
            intensity: 10.0,
        };
        let caster =
            super::lampshadow::Caster { id: 1, centre: glam::Vec3::NEG_Y, radius: 1.2, lights: [4, 0, 0, 0], pose: 1 };
        let mut actor = r.new_skinned(&gpu, &quad());
        for level in [1, 2, 3, 0] {
            r.prepare_lamp_shadows(&gpu, level);
            r.begin_poses();
            r.pose_actor(&mut actor, &[crate::dat::character::BoneXf::IDENTITY], glam::Mat4::IDENTITY);
            actor.lamp_mask = 0;
            assert_eq!(r.lamp_shadow.as_ref().map_or(0, |l| l.slots()), super::lampshadow::slots(level));
            if let Some(l) = &mut r.lamp_shadow {
                l.atlas.update(&[light], &[caster], camera.eye, camera.view_proj(1.0), 1.0);
                actor.lamp_mask = l.atlas.mask(1);
                assert_eq!(actor.lamp_mask, 1);
            }
            let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            r.upload_poses(&gpu, &mut enc);
            assert!(actor.casts_shadow(u64::MAX) && r.pose_gpu.is_some());
            r.render(&gpu, &mut enc, &tex.create_view(&Default::default()), &depth, &camera, 1.0, &[&actor]);
            gpu.queue.submit([enc.finish()]);
            let err = pollster::block_on(scope.pop());
            assert!(err.is_none(), "level {level}: {err:?}");
        }
    }
}

#[cfg(test)]
mod dynamic_shadow_tests {
    use glam::Vec3;

    fn empty_scene() -> crate::dat::zone::ZoneScene {
        crate::dat::zone::ZoneScene {
            regions: vec![],
            collision: None,
            placements: vec![],
            meshes: vec![],
            textures: vec![],
            warnings: vec![],
            light_keys: vec![],
            paths: Default::default(),
            camera_lists: Default::default(),
            list_base: 0,
            sway: Default::default(),
            bumps: vec![],
        }
    }

    /// Outdoors at noon (a bright sun straight down), or indoors (a fixed light).
    fn light(fixed: bool) -> crate::dat::weather::Lighting {
        let dir = Vec3::new(0.3, 1.0, 0.2);
        crate::dat::weather::Lighting {
            dir,
            diffuse: Vec3::ONE,
            ambient: Vec3::splat(0.4),
            actor_dir: dir,
            actor_diffuse: Vec3::ONE,
            actor_ambient: Vec3::splat(0.4),
            fog: Vec3::ZERO,
            fog_start: 100.0,
            fog_end: 200.0,
            clear: Vec3::ZERO,
            sky: None,
            area: Vec3::ZERO,
            draw_dist: 100.0,
            two: [dir, Vec3::ONE, -dir, Vec3::ZERO],
            fixed,
        }
    }

    /// Our character casting into its near map (needs the game's DATs): drawn and looked up without validation errors
    /// at Medium and High, changing part of the frame but not its overall light, and none of it without a caster of
    /// ours, at Low, or with a focus too large. Another character still shades ours.
    #[test]
    fn near_map_draws_our_character() {
        let Ok(gpu) = super::Gpu::headless() else { return };
        let cfg = crate::config::Config::load();
        let Ok(index) = crate::dat::DatIndex::open(&cfg.ffxi_dir()) else { return };
        let look = crate::dat::character::Look {
            race: 1,
            face: 2,
            head: 18,
            body: 21,
            hands: 1,
            legs: 1,
            feet: 1,
            main: 0,
            sub: 0,
            range: 0,
        };
        let Ok(ch) = crate::dat::character::load_character(&index, &look) else { return };
        let ch = std::sync::Arc::new(ch);
        let mut r = super::ZoneRenderer::new(&gpu, &empty_scene(), wgpu::TextureFormat::Rgba8Unorm);
        r.lighting = Some(light(false));
        r.shadow_level = 1.0;
        r.char_shadows = true;
        let camera = super::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::new(1.5, -1.6, 0.6),
            target: Vec3::new(0.0, -1.2, 0.0),
            up: Vec3::NEG_Y,
            fov_y: 1.0,
        };
        let mut actor = r.new_skinned(&gpu, &ch);
        let idle: Vec<_> = ch.find_animations("idl").into_iter().map(|a| (a, 0.0)).collect();
        let layers = super::anim::plain_layers(&ch, &idle);
        let depth = super::depth_view(&gpu.device, 256, 256);
        // Another, toward the light: the same body in the light's view, so its shadow covers ours.
        let mut other = r.new_skinned(&gpu, &ch);
        let up = super::worldshadow::direction(light(false).dir).unwrap() * -8.0;
        let mut frame = |r: &mut super::ZoneRenderer, level: u32, ours: bool, radius: f32, two: bool| {
            r.prepare_world_shadow(&gpu, level);
            r.near_focus = Some((Vec3::new(0.0, -1.0, 0.0), radius));
            actor.near_caster = ours;
            let (tex, view) = super::scenefx::test_util::filled(&gpu, [256, 256], |_, _| [0, 0, 0, 255]);
            let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            r.begin_poses();
            r.pose_actor_gpu(&mut actor, &ch, &layers, [0.0; 2], glam::Mat4::IDENTITY, None, &[]);
            let at = glam::Mat4::from_translation(up);
            r.pose_actor_gpu(&mut other, &ch, &layers, [0.0; 2], at, None, &[]);
            r.upload_poses(&gpu, &mut enc);
            let both = [&actor, &other];
            r.render(&gpu, &mut enc, &view, &depth, &camera, 1.0, if two { &both } else { &both[..1] });
            gpu.queue.submit([enc.finish()]);
            let err = pollster::block_on(scope.pop());
            assert!(err.is_none(), "level {level}: {err:?}");
            super::scenefx::test_util::read(&gpu, &tex)
        };
        let sum = |px: &[[u8; 4]]| px.iter().map(|p| p[0] as f32 + p[1] as f32 + p[2] as f32).sum::<f32>();
        // The first frame's mips: warm up.
        frame(&mut r, 3, true, 1.2, false);
        gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        for level in [2, 3] {
            let (far, near) = (frame(&mut r, level, false, 1.2, false), frame(&mut r, level, true, 1.2, false));
            let changed = far.iter().zip(&near).filter(|(a, b)| a != b).count();
            assert!(changed > 100, "level {level}: {changed} pixels changed");
            let (a, b) = (sum(&far), sum(&near));
            assert!((a - b).abs() < 0.05 * a, "level {level}: {a} then {b}");
            // The other's shadow stays where ours was erased: all of ours in the shade (its edges soft, the other 8
            // units off: the sun's penumbra, zone.wgsl chars_lit_sheared).
            let shaded = sum(&frame(&mut r, level, true, 1.2, true));
            assert!(shaded < 0.97 * b, "level {level}: {b} then {shaded} under another's shadow");
            assert!(frame(&mut r, level, true, 100.0, false) == far, "level {level}: too large a body");
        }
        assert!(frame(&mut r, 1, true, 1.2, false) == frame(&mut r, 1, false, 1.2, false), "Low has no near map");
    }

    /// An empty zone renders at every Shadows level, the characters' map drawn and bound, without validation errors;
    /// the characters' map is offered outdoors only while the characters cast (config 0x3a) and poses are up.
    #[test]
    fn levels_render_and_hand_over() {
        let Ok(gpu) = super::Gpu::headless() else { return };
        let scene = empty_scene();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut r = super::ZoneRenderer::new(&gpu, &scene, format);
        r.lighting = Some(light(false));
        r.shadow_level = 1.0;
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: 8, height: 8, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth = super::depth_view(&gpu.device, 8, 8);
        let camera = super::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::new(0.0, -2.0, 5.0),
            target: Vec3::ZERO,
            up: Vec3::NEG_Y,
            fov_y: 1.0,
        };
        for level in [1, 2, 3, 0] {
            r.prepare_world_shadow(&gpu, level);
            r.char_shadows = true;
            // No poses yet: no characters' map.
            if r.pose_gpu.is_none() {
                assert!(r.char_shadow_light(camera.target).is_none());
            }
            r.begin_poses();
            r.poses.resize(64, [0.0; 4]);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            r.upload_poses(&gpu, &mut enc);
            gpu.queue.submit([enc.finish()]);
            let lit = r.char_shadow_light(camera.target);
            assert_eq!(lit.is_some(), level > 0, "level {level}");
            if let Some((m, st, room)) = lit {
                assert!(st > 0.0 && !room);
                assert_eq!(r.shadow_cover(camera.target), Some(m));
                // The same map the depth pass draws: the level's size around the target.
                let size = super::worldshadow::char_size(level);
                let d = super::worldshadow::direction(light(false).dir).unwrap();
                assert_eq!(m, super::worldshadow::char_matrix(d, camera.target, size));
            }
            let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            r.render(&gpu, &mut enc, &tex.create_view(&Default::default()), &depth, &camera, 1.0, &[]);
            gpu.queue.submit([enc.finish()]);
            let err = pollster::block_on(scope.pop());
            assert!(err.is_none(), "level {level}: {err:?}");
        }
        // The near map: at Medium and High only, around our own character while it casts.
        r.near_focus = Some((Vec3::ZERO, 1.2));
        for level in [1, 2, 3] {
            r.prepare_world_shadow(&gpu, level);
            let ws = r.world_shadow.as_ref().unwrap();
            assert_eq!(ws.near.as_ref().map_or(0, |n| n.1), super::worldshadow::near_size(level));
            // No caster of ours among the actors: none.
            assert!(r.near_map(ws, &[], 0).is_none());
        }
        // An area with a light of its own (a shop in a town) is left to retail's shadows; one without, and the
        // zone's, take the Dynamic ones.
        let shop = u32::from_le_bytes(*b"shop");
        assert!(!r.area_lit(0) && !r.area_lit(shop));
        r.area_keys = vec![shop];
        r.set_area_lights(vec![None]);
        assert!(!r.area_lit(shop));
        r.set_area_lights(vec![Some(light(true))]);
        assert!(r.area_lit(shop) && !r.area_lit(0));
        r.prepare_world_shadow(&gpu, 2);
        // Config 0x3a off: the scenery still casts, the characters don't.
        r.char_shadows = false;
        assert!(r.char_shadow_light(camera.target).is_none());
        r.char_shadows = true;
        // Dusk, dawn and a dim moon: the characters' map stays theirs, fading with the light; retail's shadows don't
        // come back for those it covers.
        for level in [0.0, 0.1] {
            r.shadow_level = level;
            let (m, st, room) = r.char_shadow_light(camera.target).expect("dim light still casts");
            assert!(st < 0.1 && !room);
            assert_eq!(r.shadow_cover(camera.target), Some(m));
        }
        let mut dim = light(false);
        dim.diffuse = Vec3::splat(0.02);
        r.lighting = Some(dim);
        assert!(r.char_shadow_light(camera.target).is_some_and(|c| c.1 == 0.0));
        r.lighting = Some(light(false));
        r.shadow_level = 1.0;
        // Indoors (a fixed light) the room's light casts the characters' map at every level, whatever its colour and
        // the hour, from its direction under retail's silhouette rule at the flat indoor strength; the scenery casts
        // nothing.
        let mut room = light(true);
        room.diffuse = Vec3::ZERO;
        r.lighting = Some(room);
        r.shadow_level = 0.0;
        for level in [1, 2, 3] {
            r.prepare_world_shadow(&gpu, level);
            let (m, st, indoors) = r.char_shadow_light(camera.target).expect("room light casts");
            assert!(indoors && st == super::worldshadow::INDOOR_STRENGTH, "level {level}");
            let d = super::worldshadow::sun_direction(room.dir).unwrap();
            let size = super::worldshadow::char_size(level);
            assert_eq!(m, super::worldshadow::char_matrix(d, camera.target, size));
            assert_eq!(r.shadow_cover(camera.target), Some(m));
            let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            r.render(&gpu, &mut enc, &tex.create_view(&Default::default()), &depth, &camera, 1.0, &[]);
            gpu.queue.submit([enc.finish()]);
            let err = pollster::block_on(scope.pop());
            assert!(err.is_none(), "indoors, level {level}: {err:?}");
            assert_eq!(r.world_shadow_stats().map(|s| s.0), Some(0.0), "level {level}: the scenery casts indoors");
        }
        // A lamp lighting our floor: the map falls away from it as retail's silhouette, and no lamp shadow beside it.
        assert!(!r.lamp_shadows_fall());
        let lamp = super::lampshadow::Light {
            slot: 0,
            pos: Vec3::new(0.0, -3.2, 0.0),
            range: 11.0,
            power: 5.0,
            intensity: 6.0,
        };
        let at = Vec3::new(4.0, 0.0, 0.0);
        r.step_room_light(&[lamp], [1, 0, 0, 0], at, None);
        let d = super::worldshadow::RoomLight::new(lamp.pos - at).travel();
        let (m, _, _) = r.char_shadow_light(camera.target).expect("room light casts");
        assert_eq!(m, super::worldshadow::char_matrix(d, camera.target, super::worldshadow::char_size(3)));
        // Outdoors the room's light is let go, and the lamps cast again.
        r.lighting = Some(light(false));
        r.step_room_light(&[lamp], [1, 0, 0, 0], at, Some(1.0));
        assert!(r.lamp_shadows_fall() && r.room_light.is_none());
        // Back indoors with the lamp not yet read back: from the room's light; the lamp's first frame settles on it,
        // not a swing over from straight down.
        r.lighting = Some(room);
        r.step_room_light(&[], [0; 4], at, Some(1.0));
        let (down, _, _) = r.char_shadow_light(camera.target).expect("room light casts");
        r.step_room_light(&[lamp], [1, 0, 0, 0], at, Some(1.0));
        let (m, _, _) = r.char_shadow_light(camera.target).expect("room light casts");
        assert_ne!(m, down);
        assert_eq!(m, super::worldshadow::char_matrix(d, camera.target, super::worldshadow::char_size(3)));
        // The moogle standing still while we walk about: its shadow falls along its own light all the way (the map's
        // direction turns with ours, its shear with it), and ours casts unsheared.
        let still = Vec3::new(-3.0, 0.0, 1.0);
        r.step_room_casters(&[lamp], &[(9, [1, 0, 0, 0], still)], Some(1.0));
        let own_light = |r: &super::ZoneRenderer| {
            let map = r.char_light().unwrap().0;
            let s = r.room_shear(9, 0.0);
            (map / map.y + Vec3::new(s[0], 0.0, s[1])).normalize()
        };
        let first = own_light(&r);
        assert!(first.angle_between(super::worldshadow::RoomLight::new(lamp.pos - still).travel()) < 1e-5);
        let mut turned = 0.0f32;
        for k in 0..120 {
            let p = Vec3::new(4.0, 0.0, 4.0 - 8.0 * k as f32 / 120.0);
            let map = r.char_light().unwrap().0;
            r.step_room_light(&[lamp], [1, 0, 0, 0], p, Some(1.0));
            turned = turned.max(r.char_light().unwrap().0.angle_between(map));
            r.step_room_casters(&[lamp], &[(9, [1, 0, 0, 0], still)], Some(1.0));
            assert!(own_light(&r).angle_between(first) < 1e-4, "frame {k}");
        }
        assert!(turned > 0.0);
        assert_eq!(r.room_shear(1, 0.0), [0.0; 4], "one without its own light");
        // Gone: dropped; outdoors all are let go.
        r.step_room_casters(&[lamp], &[], Some(1.0));
        assert!(r.room_casters.is_empty());
        r.step_room_casters(&[lamp], &[(9, [1, 0, 0, 0], still)], Some(1.0));
        r.lighting = Some(light(false));
        r.step_room_casters(&[lamp], &[(9, [1, 0, 0, 0], still)], Some(1.0));
        assert!(r.room_casters.is_empty() && r.room_shear(9, 0.0) == [0.0; 4]);
        r.lighting = Some(room);
        // Config 0x3a off: none indoors either.
        r.char_shadows = false;
        assert!(r.char_shadow_light(camera.target).is_none());
        r.char_shadows = true;
        r.prepare_world_shadow(&gpu, 0);
        assert!(r.char_shadow_light(camera.target).is_none());
    }
}

#[cfg(test)]
mod boost_tests {
    /// FUN_1000be50 at the default gamma (1.5 per channel): red x 1.3915, green x 1.3604, blue x 1.4527; at 1.0 the
    /// ramp is linear (2.3 x 120 / 255 ..).
    #[test]
    fn light_boost_factors() {
        let near = |a: [f32; 4], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5) && a[3] == 1.0;
        assert!(near(super::light_boost([1.5; 3]), [1.391_511, 1.360_417, 1.452_683]));
        assert!(near(super::light_boost([1.0; 3]), [1.082_353, 1.046_274, 1.154_510]));
    }

    /// FUN_10188e00 / FUN_1000be50: boosted only while every part is below 0.8, then capped at 1; the ambient's
    /// bytes after it (fx::elem::ambient_ref, zone.wgsl ambient_rs) are about half the env's.
    #[test]
    fn boosted_ambient() {
        use glam::Vec3;
        let b = super::light_boost([1.5; 3]);
        let a = super::boosted(Vec3::splat(0.5), b);
        assert!((a.x - 0.695_755).abs() < 1e-5 && (a.z - 0.726_341).abs() < 1e-5);
        assert_eq!(super::boosted(Vec3::new(0.5, 0.5, 0.8), b), Vec3::new(0.5, 0.5, 0.8));
        assert_eq!(super::boosted(Vec3::splat(0.75), b).max_element(), 1.0);
        assert_eq!(super::boosted(Vec3::splat(0.5), [0.0; 4]), Vec3::splat(0.5));
        // 0xa0 / 255 -> trunc(0.627 x 128) = 80 bytes: 80 / 255, not 160 / 255.
        assert_eq!(crate::fx::elem::ambient_ref(Vec3::splat(160.0 / 255.0)).x * 255.0, 80.0);
    }
}

#[cfg(test)]
mod limits_tests {
    /// A desktop adapter gets what the client always asked for (the defaults, 16 storage buffers); a GLES one (the
    /// Pi's 15 inter-stage variables, 4096 textures, 16 KiB uniforms) gets its own values, never more than it has.
    #[test]
    fn wanted_limits_clamp_to_the_adapter() {
        let desktop = wgpu::Limits { max_storage_buffers_per_shader_stage: 1_000_000, ..wgpu::Limits::unlimited() };
        assert_eq!(
            super::wanted_limits(&desktop),
            wgpu::Limits {
                max_storage_buffers_per_shader_stage: 16,
                max_storage_textures_per_shader_stage: 16,
                ..Default::default()
            }
        );
        let pi = wgpu::Limits {
            max_inter_stage_shader_variables: 15,
            max_texture_dimension_2d: 4096,
            max_uniform_buffer_binding_size: 16384,
            max_storage_buffers_per_shader_stage: 12,
            ..wgpu::Limits::downlevel_defaults()
        };
        let got = super::wanted_limits(&pi);
        assert!(got.check_limits(&pi));
        assert_eq!(got.max_inter_stage_shader_variables, 15);
        assert_eq!(got.max_storage_buffers_per_shader_stage, 12);
        assert!(super::short_limits(&got).is_empty());
    }

    #[test]
    fn short_limits_name_what_is_missing() {
        // Mali's 8 storage buffers are enough; GLES 3.1's guaranteed 4 are not.
        let mali = wgpu::Limits { max_storage_buffers_per_shader_stage: 8, ..super::LOW_LIMITS };
        assert!(super::short_limits(&mali).is_empty());
        let four = wgpu::Limits { max_storage_buffers_per_shader_stage: 4, ..super::LOW_LIMITS };
        let short = super::short_limits(&four);
        assert_eq!(short, ["max_storage_buffers_per_shader_stage is 4, the client needs 8"]);
        // Panfrost on Midgard: 128 invocations.
        let midgard = wgpu::Limits {
            max_storage_buffers_per_shader_stage: 16,
            max_compute_invocations_per_workgroup: 128,
            max_compute_workgroup_size_x: 128,
            ..super::LOW_LIMITS
        };
        let short = super::short_limits(&midgard);
        assert_eq!(
            short,
            [
                "max_compute_invocations_per_workgroup is 128, the client needs 256",
                "max_compute_workgroup_size_x is 128, the client needs 256"
            ]
        );
        // Any limit counts, not only the three the effects, scenery and mip generator name: 2 colour attachments.
        let two = wgpu::Limits { max_color_attachments: 2, ..super::NEEDED };
        assert_eq!(super::short_limits(&two), ["max_color_attachments is 2, the client needs 4"]);
        assert!(super::short_limits(&super::NEEDED).is_empty());
        let desktop = wgpu::Limits { max_storage_buffers_per_shader_stage: 16, ..Default::default() };
        assert!(super::short_limits(&super::wanted_limits(&desktop)).is_empty());
    }
}

#[cfg(test)]
mod actor_shade_tests {
    use super::*;

    /// Windurst Woods at 7:48, clear: a fair-haired Tarutaru at Taraihi-Perunhi's spot (in the shade of the tree beside
    /// her), World Shadows High when `shade`. The actor's pixels' luma (gamma space, sorted), told apart by a frame
    /// without it; None without the game's DATs or a GPU.
    fn actor_luma(shade: bool) -> Option<Vec<f32>> {
        let cfg = crate::config::Config::load();
        let index = crate::dat::DatIndex::open(&cfg.ffxi_dir()).ok()?;
        let keys =
            crate::dat::zone::Keys::from_ffximain(&std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir())).ok()?).ok()?;
        let file = index.read(crate::dat::zone::file_id(241)).ok()?;
        let scene = crate::dat::zone::load_scene(&keys, &file).ok()?;
        let sky = crate::dat::weather::Sky::of_zone_file(&file);
        let m = sky.minute(7.8 * 60.0);
        let env = crate::dat::weather::ZoneWeather::parse(&file).ok()?.at("suny", m)?;
        let look = crate::dat::character::Look {
            race: 5,
            face: 0,
            head: 0,
            body: 8,
            hands: 8,
            legs: 8,
            feet: 8,
            main: 0,
            sub: 0,
            range: 0,
        };
        let ch = std::sync::Arc::new(crate::dat::character::load_character(&index, &look).ok()?);
        let gpu = Gpu::headless().ok()?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut r = ZoneRenderer::new(&gpu, &scene, format);
        r.lighting = Some(crate::dat::weather::Lighting::from_env_k(&env, m, sky.tilt, 1.0));
        if shade {
            r.prepare_world_shadow(&gpu, 2);
        }
        let camera = Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::new(97.0, -6.4, -57.0),
            target: Vec3::new(99.6, -5.7, -60.0),
            up: Vec3::NEG_Y,
            fov_y: 60f32.to_radians(),
        };
        if let Some(c) = scene.collision.as_ref() {
            let list = crate::client::ground::Ground::from_collision(c, &scene.light_keys).camera_list(camera.eye);
            r.set_camera_list(&gpu, list, None);
        }
        let mut actor = r.new_skinned(&gpu, &ch);
        let idle: Vec<_> = ch.find_animations("idl").into_iter().map(|a| (a, 0.0)).collect();
        let model = Mat4::from_translation(Vec3::new(99.6, -5.0, -60.0)) * Mat4::from_rotation_y(3.94);
        let (w, h) = (320u32, 240u32);
        let frame = |r: &mut ZoneRenderer, actors: &[&ActorGpu]| {
            let (tex, view) = super::scenefx::test_util::filled(&gpu, [w, h], |_, _| [0, 0, 0, 255]);
            let depth = depth_view(&gpu.device, w, h);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            r.render(&gpu, &mut enc, &view, &depth, &camera, w as f32 / h as f32, actors);
            gpu.queue.submit([enc.finish()]);
            super::scenefx::test_util::read(&gpu, &tex)
        };
        r.begin_poses();
        r.pose_actor_gpu(&mut actor, &ch, &anim::plain_layers(&ch, &idle), [0.0; 2], model, None, &[]);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        r.upload_poses(&gpu, &mut enc);
        gpu.queue.submit([enc.finish()]);
        let with = frame(&mut r, &[&actor]);
        let without = frame(&mut r, &[]);
        let luma = |p: [u8; 4]| (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
        let mut px: Vec<f32> = with.iter().zip(&without).filter(|(a, b)| a != b).map(|(a, _)| luma(*a)).collect();
        px.sort_by(f32::total_cmp);
        Some(px)
    }

    /// Bastok Markets at night, a lamp beside a Hume: with lamp shadows the frame only loses light (the shadow on the
    /// ground behind, the character's own), and a lamp on the other side takes none of the first's. The luma lost at
    /// each pixel; None without the game's DATs or a GPU that runs Enhanced Graphics.
    fn lamp_lost(side: f32) -> Option<Vec<f32>> {
        let cfg = crate::config::Config::load();
        let index = crate::dat::DatIndex::open(&cfg.ffxi_dir()).ok()?;
        let keys =
            crate::dat::zone::Keys::from_ffximain(&std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir())).ok()?).ok()?;
        let file = index.read(crate::dat::zone::file_id(235)).ok()?;
        let scene = crate::dat::zone::load_scene(&keys, &file).ok()?;
        let sky = crate::dat::weather::Sky::of_zone_file(&file);
        let m = sky.minute(22.0 * 60.0);
        let env = crate::dat::weather::ZoneWeather::parse(&file).ok()?.at("suny", m)?;
        let look = crate::dat::character::Look {
            race: 1,
            face: 2,
            head: 0,
            body: 8,
            hands: 8,
            legs: 8,
            feet: 8,
            main: 0,
            sub: 0,
            range: 0,
        };
        let ch = std::sync::Arc::new(crate::dat::character::load_character(&index, &look).ok()?);
        let gpu = Gpu::headless().ok()?;
        // Enhanced Graphics' adapters only.
        if !crate::enhanced::Caps::of(&gpu.adapter.get_info()).enhanced {
            return None;
        }
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut r = ZoneRenderer::new(&gpu, &scene, format);
        r.lighting = Some(crate::dat::weather::Lighting::from_env_k(&env, m, sky.tilt, 1.0));
        r.smooth_lights = true;
        let feet = Vec3::new(-198.0, -6.0, -69.0);
        let camera = Camera {
            jitter: glam::Vec2::ZERO,
            eye: feet + Vec3::new(4.0, -4.4, -1.5),
            target: feet + Vec3::new(0.0, -0.5, 0.0),
            up: Vec3::NEG_Y,
            fov_y: 60f32.to_radians(),
        };
        if let Some(c) = scene.collision.as_ref() {
            let list = crate::client::ground::Ground::from_collision(c, &scene.light_keys).camera_list(camera.eye);
            r.set_camera_list(&gpu, list, None);
        }
        let slot = r.light_keys.len() as u32;
        let light = lampshadow::Light {
            slot,
            pos: feet + Vec3::new(0.0, -2.5, side),
            range: 8.0,
            power: 20.0,
            intensity: 20.0,
        };
        let p = light.pos;
        gpu.queue.write_buffer(
            &r.lights,
            slot as u64 * 32,
            bytemuck::cast_slice(&[p.x, p.y, p.z, 8.0, 1.0, 1.0, 1.0, 20.0]),
        );
        r.set_lamps(&gpu, &[(p, slot)]);
        let mut actor = r.new_skinned(&gpu, &ch);
        actor.lights = [slot as u8 + 1, 0, 0, 0];
        let idle: Vec<_> = ch.find_animations("idl").into_iter().map(|a| (a, 0.0)).collect();
        let model = Mat4::from_translation(feet);
        let (w, h) = (320u32, 240u32);
        let mut frame = |level: u32| {
            r.prepare_lamp_shadows(&gpu, level);
            r.begin_poses();
            r.pose_actor_gpu(&mut actor, &ch, &anim::plain_layers(&ch, &idle), [0.0; 2], model, None, &[]);
            let aspect = w as f32 / h as f32;
            if let Some(l) = &mut r.lamp_shadow {
                let b = crate::client::box_corners(ch.skeleton.boxes[0]).map(|c| model.transform_point3(c));
                let c = lampshadow::Caster::new(1, &b, actor.lights, actor.pose_key);
                l.atlas.update(&[light], &[c], camera.eye, camera.view_proj(aspect), 1.0);
                actor.lamp_mask = l.atlas.mask(1);
            }
            let (tex, view) = super::scenefx::test_util::filled(&gpu, [w, h], |_, _| [0, 0, 0, 255]);
            let depth = depth_view(&gpu.device, w, h);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            r.upload_poses(&gpu, &mut enc);
            r.render(&gpu, &mut enc, &view, &depth, &camera, aspect, &[&actor]);
            gpu.queue.submit([enc.finish()]);
            super::scenefx::test_util::read(&gpu, &tex)
        };
        let luma = |p: &[u8; 4]| (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
        let (off, on) = (frame(0), frame(3));
        Some(off.iter().zip(&on).map(|(a, b)| luma(a) - luma(b)).collect())
    }

    #[test]
    fn lamp_shadow_falls_away_from_its_lamp() {
        let (Some(left), Some(right)) = (lamp_lost(-2.5), lamp_lost(2.5)) else { return };
        for lost in [&left, &right] {
            assert!(lost.iter().all(|l| *l > -0.01), "brighter: {}", lost.iter().copied().fold(0.0, f32::min));
            let dark = lost.iter().filter(|l| **l > 0.08).count();
            assert!(dark > 200, "{dark} pixels in shadow");
        }
        let both = left.iter().zip(&right).filter(|(a, b)| **a > 0.08 && **b > 0.08).count();
        let least = left.iter().filter(|l| **l > 0.08).count().min(right.iter().filter(|l| **l > 0.08).count());
        assert!(both * 2 < least, "{both} of {least} pixels dark either way");
    }

    /// In the shade of the scenery a character keeps only part of its ambient: its brightest parts (pale hair) come out
    /// well under what the bare ambient gives them (p95 0.50 with the whole ambient kept, 0.29 now).
    #[test]
    fn world_shade_dims_an_actors_ambient() {
        let Some(shaded) = actor_luma(true) else { return };
        assert!(shaded.len() > 200, "the actor drew {} pixels", shaded.len());
        let p95 = shaded[shaded.len() * 95 / 100];
        assert!(p95 < 0.4, "{p95}");
        // Without World Shadows the same actor stands in the sun.
        let Some(lit) = actor_luma(false) else { return };
        assert!(lit.len() > 200, "the actor drew {} pixels", lit.len());
        assert!(lit[lit.len() * 95 / 100] > 0.5, "{}", lit[lit.len() * 95 / 100]);
    }
}
