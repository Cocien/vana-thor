//! Enhanced Graphics (ours, not retail): the one menu that holds every non-retail look of the 3D scene, and the
//! hardware gate in front of it. An adapter that can't run it (the GL / GLES backend, or a software rasterizer such
//! as llvmpipe or WARP) gets no menu and renders retail whatever the config says; the saved values are kept for
//! when the game runs on a GPU that can. The renderer reads `Enhanced::effective`, never the config's fields.

use crate::config::Config;
use std::sync::atomic::{AtomicBool, Ordering};

/// The running device's `Caps` (Caps::set_running, when the device is made); none before it.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// What the adapter can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    /// Enhanced Graphics: Vulkan, DX12 or Metal on a hardware adapter (integrated GPUs included).
    pub enhanced: bool,
}

impl Caps {
    /// From the adapter's backend and device type alone.
    pub fn of(info: &wgpu::AdapterInfo) -> Self {
        Self::of_kind(info.backend, info.device_type)
    }

    fn of_kind(backend: wgpu::Backend, device_type: wgpu::DeviceType) -> Self {
        let api = matches!(backend, wgpu::Backend::Vulkan | wgpu::Backend::Dx12 | wgpu::Backend::Metal);
        Self { enhanced: api && device_type != wgpu::DeviceType::Cpu }
    }

    /// The running adapter's, with FFXI_EG_GATED set (tests, the shot tools) gated whatever it is.
    pub fn detect(info: &wgpu::AdapterInfo) -> Self {
        let gated = std::env::var_os("FFXI_EG_GATED").is_some();
        Self { enhanced: Self::of(info).enhanced && !gated }
    }

    /// The device the game draws with is made: what it can run, for the menu and every frame.
    pub fn set_running(info: &wgpu::AdapterInfo) {
        let caps = Self::detect(info);
        RUNNING.store(caps.enhanced, Ordering::Relaxed);
        log::info!(
            "Enhanced Graphics: {}",
            if caps.enhanced { "available" } else { "not on this adapter (retail look)" }
        );
    }

    /// The running device's (gated before it is made).
    pub fn running() -> Self {
        Self { enhanced: RUNNING.load(Ordering::Relaxed) }
    }
}

/// The Enhanced Graphics values the renderer uses. Each is the config key of the same name (see its doc there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Enhanced {
    /// 0 Retail, 1 Enhanced.
    pub lighting: u32,
    /// 0 Retail, 1 Low, 2 Medium, 3 High.
    pub shadows: u32,
    pub ssao: bool,
    pub indirect_light: bool,
    /// 0 Off, 1 Low, 2 Medium, 3 High.
    pub grass: u32,
    /// The blades' height and width in percent.
    pub grass_height: u32,
    pub grass_width: u32,
    /// How far it reaches in yalms (0 by `grass`), and how much of it each plant is.
    pub grass_range: u32,
    pub grass_plants: crate::grasslib::Shares,
    pub reflections: bool,
    pub reflect_floors: bool,
    /// 0 Retail, 1 Enhanced, 2 High.
    pub water: u32,
    pub material_maps: u32,
    pub bloom: u32,
    pub height_fog: u32,
    pub god_rays: u32,
    /// Depth of Field in percent of the most, 0 off.
    pub dof: u32,
    pub wet_ground: u32,
    /// 0 Off, 1 Subtle, 2 Strong; the kinds shown (bit n render::weatherfx::LOOKS[n]).
    pub weather_particles: u32,
    pub weather_kinds: u32,
    /// 0 Off, 1 Subtle, 2 Strong.
    pub volumetric_fog: u32,
    /// Sky: 0 Retail, 1 Subtle, 2 Strong (render/clouds.rs); Cloud amount and Cloud speed in percent (100 the
    /// weather's own).
    pub sky_clouds: u32,
    pub sky_cloud_amount: u32,
    pub sky_cloud_speed: u32,
    pub grading: u32,
    /// 0 Off, 1 Neutral, 2 Filmic.
    pub tone_mapping: u32,
    /// Percent: exposure 50..200 (100 as drawn), white point 150..400 (250).
    pub tone_exposure: u32,
    pub tone_white: u32,
    pub antialias: u32,
    pub neural: bool,
    /// Percent of retail's distance, 0 no limit (retail is 100).
    pub draw_distance: u32,
    /// Characters' and voyages' own distances: as draw_distance, or SAME_DISTANCE.
    pub character_distance: u32,
    pub voyage_distance: u32,
    /// 0 Retail, 1 Far, 2 Very far, 3 Max.
    pub model_detail: u32,
    /// 0 As Day, 1 Moonlit.
    pub night_shadows: u32,
    pub ps2_accuracy: bool,
}

impl Enhanced {
    /// Every row at retail's look.
    pub const RETAIL: Self = Self {
        lighting: 0,
        shadows: 0,
        ssao: false,
        indirect_light: false,
        grass: 0,
        grass_height: 100,
        grass_width: 100,
        grass_range: 0,
        grass_plants: crate::grasslib::DEFAULT,
        reflections: false,
        reflect_floors: false,
        water: 0,
        material_maps: 0,
        bloom: 0,
        height_fog: 0,
        god_rays: 0,
        dof: 0,
        wet_ground: 0,
        weather_particles: 0,
        weather_kinds: crate::render::weatherfx::ALL,
        volumetric_fog: 0,
        sky_clouds: 0,
        sky_cloud_amount: 100,
        sky_cloud_speed: 100,
        grading: 0,
        tone_mapping: 0,
        tone_exposure: 100,
        tone_white: 250,
        antialias: 0,
        neural: false,
        draw_distance: 100,
        character_distance: SAME_DISTANCE,
        voyage_distance: SAME_DISTANCE,
        model_detail: 0,
        night_shadows: 0,
        ps2_accuracy: false,
    };

    /// The values as saved, whatever the adapter.
    pub fn saved(c: &Config) -> Self {
        Self {
            lighting: c.lighting,
            shadows: c.shadows,
            ssao: c.ssao,
            indirect_light: c.indirect_light,
            grass: c.grass,
            grass_height: c.grass_height,
            grass_width: c.grass_width,
            grass_range: c.grass_range,
            grass_plants: crate::grasslib::shares(&c.grass_plants),
            reflections: c.reflections,
            reflect_floors: c.reflect_floors,
            water: c.water,
            material_maps: c.material_maps,
            bloom: c.bloom,
            height_fog: c.height_fog,
            god_rays: c.god_rays,
            dof: c.depth_of_field,
            wet_ground: c.wet_ground,
            weather_particles: c.weather_particles,
            weather_kinds: c.weather_kinds,
            volumetric_fog: c.volumetric_fog,
            sky_clouds: c.sky_clouds,
            sky_cloud_amount: c.sky_cloud_amount.min(200),
            sky_cloud_speed: c.sky_cloud_speed.min(400),
            grading: c.grading,
            tone_mapping: c.tone_mapping,
            tone_exposure: c.tone_exposure.clamp(50, 200),
            tone_white: c.tone_white.clamp(150, 400),
            antialias: c.antialias,
            neural: c.neural,
            draw_distance: c.draw_distance,
            character_distance: c.character_distance,
            voyage_distance: c.voyage_distance,
            model_detail: c.model_detail,
            night_shadows: c.night_shadows,
            ps2_accuracy: c.ps2_accuracy,
        }
    }

    /// What the renderer draws with: the saved values, or retail's on an adapter without Enhanced Graphics.
    pub fn effective(c: &Config, caps: Caps) -> Self {
        if caps.enhanced { Self::saved(c) } else { Self::RETAIL }
    }

    /// `effective` on the running device: what the client's frame reads.
    pub fn of(c: &Config) -> Self {
        Self::effective(c, Caps::running())
    }

    /// Retail's values with any FFXI_EG_<KEY> set (KEY as the field, upper case: FFXI_EG_SHADOWS=2,
    /// FFXI_EG_SSAO=1), for the shot tools. A value that doesn't parse is an error, not a silent retail.
    pub fn from_env() -> anyhow::Result<Self> {
        Self::from_vars(|k| std::env::var(k).ok())
    }

    fn from_vars(var: impl Fn(&str) -> Option<String>) -> anyhow::Result<Self> {
        let mut e = Self::RETAIL;
        let num = |k: &str, v: &mut u32| -> anyhow::Result<()> {
            if let Some(s) = var(&format!("FFXI_EG_{k}")) {
                *v = s.trim().parse().map_err(|_| anyhow::anyhow!("FFXI_EG_{k}={s}: not a number"))?;
            }
            Ok(())
        };
        let flag = |k: &str, v: &mut bool| -> anyhow::Result<()> {
            let mut n = u32::from(*v);
            num(k, &mut n)?;
            *v = n != 0;
            Ok(())
        };
        num("LIGHTING", &mut e.lighting)?;
        num("SHADOWS", &mut e.shadows)?;
        flag("SSAO", &mut e.ssao)?;
        flag("INDIRECT_LIGHT", &mut e.indirect_light)?;
        num("GRASS", &mut e.grass)?;
        num("GRASS_HEIGHT", &mut e.grass_height)?;
        num("GRASS_WIDTH", &mut e.grass_width)?;
        num("GRASS_RANGE", &mut e.grass_range)?;
        // FFXI_EG_GRASS_PLANTS=blades=50,riverne=100
        if let Some(s) = var("FFXI_EG_GRASS_PLANTS") {
            let mut map = std::collections::BTreeMap::new();
            for part in s.split(',') {
                let known = |k: &str| crate::grasslib::PLANTS.iter().any(|p| p.key == k);
                let pair = part.split_once('=').map(|(k, v)| (k.trim(), v.trim().parse::<u32>()));
                let Some((k, Ok(v))) = pair.filter(|p| known(p.0)) else {
                    anyhow::bail!("FFXI_EG_GRASS_PLANTS={s}: {part}");
                };
                map.insert(k.to_string(), v);
            }
            e.grass_plants = crate::grasslib::shares(&map);
        }
        flag("REFLECTIONS", &mut e.reflections)?;
        flag("REFLECT_FLOORS", &mut e.reflect_floors)?;
        num("WATER", &mut e.water)?;
        num("MATERIAL_MAPS", &mut e.material_maps)?;
        // Off or On (config migrate_material_maps); the tools' own strength is FFXI_MATERIAL_STRENGTH.
        e.material_maps = e.material_maps.min(1);
        num("BLOOM", &mut e.bloom)?;
        num("HEIGHT_FOG", &mut e.height_fog)?;
        num("GOD_RAYS", &mut e.god_rays)?;
        num("DOF", &mut e.dof)?;
        num("WET_GROUND", &mut e.wet_ground)?;
        num("WEATHER_PARTICLES", &mut e.weather_particles)?;
        num("WEATHER_KINDS", &mut e.weather_kinds)?;
        num("VOLUMETRIC_FOG", &mut e.volumetric_fog)?;
        num("SKY_CLOUDS", &mut e.sky_clouds)?;
        num("SKY_CLOUD_AMOUNT", &mut e.sky_cloud_amount)?;
        num("SKY_CLOUD_SPEED", &mut e.sky_cloud_speed)?;
        (e.sky_cloud_amount, e.sky_cloud_speed) = (e.sky_cloud_amount.min(200), e.sky_cloud_speed.min(400));
        num("GRADING", &mut e.grading)?;
        num("TONE_MAPPING", &mut e.tone_mapping)?;
        num("TONE_EXPOSURE", &mut e.tone_exposure)?;
        num("TONE_WHITE", &mut e.tone_white)?;
        (e.tone_exposure, e.tone_white) = (e.tone_exposure.clamp(50, 200), e.tone_white.clamp(150, 400));
        num("ANTIALIAS", &mut e.antialias)?;
        flag("NEURAL", &mut e.neural)?;
        num("DRAW_DISTANCE", &mut e.draw_distance)?;
        num("CHARACTER_DISTANCE", &mut e.character_distance)?;
        num("VOYAGE_DISTANCE", &mut e.voyage_distance)?;
        num("MODEL_DETAIL", &mut e.model_detail)?;
        num("NIGHT_SHADOWS", &mut e.night_shadows)?;
        flag("PS2_ACCURACY", &mut e.ps2_accuracy)?;
        Ok(e)
    }

    /// As `effective`, for values not from a config (the shot tools).
    pub fn gated(self, caps: Caps) -> Self {
        if caps.enhanced { self } else { Self::RETAIL }
    }

    /// The scenery's draw distance in force (percent of retail's, 0 no limit): Voyage Distance on a ship's or
    /// airship's route unless it is Same, else Draw Distance.
    pub fn scenery_distance(&self, voyage: bool) -> u32 {
        if voyage && self.voyage_distance != SAME_DISTANCE { self.voyage_distance } else { self.draw_distance }
    }

    /// The characters' draw distance in force: Character Distance unless it is Same, else the scenery's.
    pub fn character_distance(&self, voyage: bool) -> u32 {
        if self.character_distance != SAME_DISTANCE { self.character_distance } else { self.scenery_distance(voyage) }
    }

    /// Every row at retail's look.
    pub fn is_retail(&self) -> bool {
        *self == Self::RETAIL
    }
}

/// Character Distance's and Voyage Distance's "Same": as far as the scenery's (Draw Distance's) row.
pub const SAME_DISTANCE: u32 = 1;

/// The Graphics Quality row's presets (ours): Retail, Balanced, High and Ultra, in that order. Each sets the rows that
/// trade speed for looks. The taste rows (Depth of Field, Colour Grading), those that need something installed
/// (Material Maps, Neural Rendering) and the grass library and weather kinds are left as the player set them by every
/// preset. The row is not saved: it is the preset the rows match, else Custom (client/settings.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset {
    pub lighting: u32,
    pub indirect_light: bool,
    pub shadows: u32,
    pub night_shadows: u32,
    pub ssao: bool,
    pub reflections: bool,
    pub reflect_floors: bool,
    pub water: u32,
    pub bloom: u32,
    pub height_fog: u32,
    pub volumetric_fog: u32,
    pub god_rays: u32,
    pub wet_ground: u32,
    pub antialias: u32,
    pub grass: u32,
    pub draw_distance: u32,
    pub model_detail: u32,
    pub weather_particles: u32,
    /// Sky (sky clouds): every preset leaves it at Retail (it is experimental); picking one turns it off.
    pub sky_clouds: u32,
}

/// The intensity rows (Bloom, Light Shafts, Wet Ground, Weather Particles, Volumetric Fog) are never Strong: where a
/// preset turns one on it is Subtle, as Strong is a look, not more quality. Retail is Enhanced::RETAIL's values (the test `retail_preset_is_retail`).
pub const PRESETS: [Preset; 4] = [
    Preset {
        lighting: 0,
        indirect_light: false,
        shadows: 0,
        night_shadows: 0,
        ssao: false,
        reflections: false,
        reflect_floors: false,
        water: 0,
        bloom: 0,
        height_fog: 0,
        volumetric_fog: 0,
        god_rays: 0,
        wet_ground: 0,
        antialias: 0,
        grass: 0,
        draw_distance: 100,
        model_detail: 0,
        weather_particles: 0,
        sky_clouds: 0,
    },
    // Balanced: the cheap ones, Low shadows and grass, water reflections only.
    Preset {
        lighting: 1,
        indirect_light: true,
        shadows: 1,
        night_shadows: 1,
        ssao: false,
        reflections: true,
        reflect_floors: false,
        water: 1,
        bloom: 1,
        height_fog: 0,
        volumetric_fog: 0,
        god_rays: 1,
        wet_ground: 1,
        antialias: 1,
        grass: 1,
        draw_distance: 150,
        model_detail: 1,
        weather_particles: 1,
        sky_clouds: 0,
    },
    // High: Medium shadows and grass, ambient occlusion, floor reflections, both fogs.
    Preset {
        lighting: 1,
        indirect_light: true,
        shadows: 2,
        night_shadows: 1,
        ssao: true,
        reflections: true,
        reflect_floors: true,
        water: 1,
        bloom: 1,
        height_fog: 1,
        volumetric_fog: 1,
        god_rays: 1,
        wet_ground: 1,
        antialias: 1,
        grass: 2,
        draw_distance: 200,
        model_detail: 2,
        weather_particles: 1,
        sky_clouds: 0,
    },
    // Ultra: the most of each, short of Unlimited draw distance.
    Preset {
        lighting: 1,
        indirect_light: true,
        shadows: 3,
        night_shadows: 1,
        ssao: true,
        reflections: true,
        reflect_floors: true,
        water: 2,
        bloom: 1,
        height_fog: 1,
        volumetric_fog: 1,
        god_rays: 1,
        wet_ground: 1,
        antialias: 1,
        grass: 3,
        draw_distance: 300,
        model_detail: 3,
        weather_particles: 1,
        sky_clouds: 0,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Vulkan / DX12 / Metal on hardware keep the menu, integrated GPUs too; GL and software adapters don't.
    #[test]
    fn gate_by_backend_and_device() {
        use wgpu::{Backend as B, DeviceType as D};
        for (b, d, want) in [
            (B::Vulkan, D::DiscreteGpu, true),
            (B::Vulkan, D::IntegratedGpu, true),
            (B::Dx12, D::IntegratedGpu, true),
            (B::Metal, D::IntegratedGpu, true),
            (B::Vulkan, D::Cpu, false),
            (B::Dx12, D::Cpu, false),
            (B::Gl, D::DiscreteGpu, false),
            (B::Gl, D::Cpu, false),
        ] {
            assert_eq!(Caps::of_kind(b, d).enhanced, want, "{b:?} {d:?}");
        }
    }

    /// A gated adapter draws retail whatever is saved, and the saved values stay.
    #[test]
    fn gated_adapter_draws_retail() {
        let c = Config {
            shadows: 3,
            lighting: 1,
            bloom: 2,
            ssao: true,
            draw_distance: 0,
            model_detail: 3,
            night_shadows: 1,
            water: 1,
            ps2_accuracy: true,
            ..Config::default()
        };
        let on = Enhanced::effective(&c, Caps { enhanced: true });
        assert_eq!((on.shadows, on.lighting, on.bloom, on.ssao, on.draw_distance), (3, 1, 2, true, 0));
        assert_eq!((on.model_detail, on.water, on.night_shadows, on.ps2_accuracy), (3, 1, 1, true));
        let off = Enhanced::effective(&c, Caps { enhanced: false });
        assert!(off.is_retail() && off.draw_distance == 100 && off.model_detail == 0 && off.night_shadows == 0);
        assert_eq!((c.shadows, c.lighting), (3, 1));
    }

    /// Same follows the rows above it: characters the scenery's, a voyage's scenery Draw Distance; a set value wins.
    #[test]
    fn same_distances_follow() {
        let mut e = Enhanced { draw_distance: 200, ..Enhanced::RETAIL };
        assert_eq!((e.scenery_distance(true), e.character_distance(true)), (200, 200));
        e.voyage_distance = 100;
        assert_eq!((e.scenery_distance(false), e.scenery_distance(true), e.character_distance(true)), (200, 100, 100));
        e.character_distance = 0;
        assert_eq!((e.character_distance(false), e.character_distance(true)), (0, 0));
    }

    /// A new config's values are retail's.
    #[test]
    fn new_config_is_retail() {
        assert!(Enhanced::saved(&Config::default()).is_retail());
    }

    /// The Retail preset is every row it sets at retail's value, so a new config opens on it.
    #[test]
    fn retail_preset_is_retail() {
        let r = Enhanced::RETAIL;
        let p = PRESETS[0];
        assert_eq!(
            p,
            Preset {
                lighting: r.lighting,
                indirect_light: r.indirect_light,
                shadows: r.shadows,
                night_shadows: r.night_shadows,
                ssao: r.ssao,
                reflections: r.reflections,
                reflect_floors: r.reflect_floors,
                water: r.water,
                bloom: r.bloom,
                height_fog: r.height_fog,
                volumetric_fog: r.volumetric_fog,
                god_rays: r.god_rays,
                wet_ground: r.wet_ground,
                antialias: r.antialias,
                grass: r.grass,
                draw_distance: r.draw_distance,
                model_detail: r.model_detail,
                weather_particles: r.weather_particles,
                sky_clouds: r.sky_clouds,
            }
        );
    }

    #[test]
    fn env_values() {
        let vars = |list: &'static [(&'static str, &'static str)]| {
            move |k: &str| list.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())
        };
        assert!(Enhanced::from_vars(vars(&[])).unwrap().is_retail());
        let e = Enhanced::from_vars(vars(&[("FFXI_EG_SHADOWS", "2"), ("FFXI_EG_SSAO", "1"), ("FFXI_EG_WATER", "1")]))
            .unwrap();
        assert_eq!((e.shadows, e.ssao, e.lighting, e.water), (2, true, 0, 1));
        assert!(Enhanced::from_vars(vars(&[("FFXI_EG_SHADOWS", "high")])).is_err());
        let e = Enhanced::from_vars(vars(&[("FFXI_EG_GRASS_PLANTS", "blades=20, riverne=80")])).unwrap();
        assert_eq!((e.grass_plants[0], e.grass_plants[6]), (20, 80));
        assert!(Enhanced::from_vars(vars(&[("FFXI_EG_GRASS_PLANTS", "nothing=1")])).is_err());
        assert!(Enhanced::from_vars(vars(&[("FFXI_EG_GRASS_PLANTS", "riverne")])).is_err());
        assert!(Enhanced::from_vars(vars(&[("FFXI_EG_GRASS_PLANTS", "riverne=x")])).is_err());
    }
}
