//! Sky clouds (ours, not retail; Enhanced Graphics > Weather > Sky, config `sky_clouds`: 0 Retail, the default, 1
//! Subtle, 2 Strong): one layer of clouds on a curved shell over the camera, shaped and darkened by the zone's
//! weather, lit by the zone's sun or moon in its colour at that hour, and shaded with retail's own sky dome colours,
//! so dawn, dusk and night keep the zone's look. Retail's dome stays under them; the sun, moon, stars and the
//! weather's effects are drawn over them as before.
//!
//! The pass runs in the zone pass after the opaque and cut-out scenery (render::ZoneRenderer::render, mode 2), at
//! the far plane with a less-equal depth test: only pixels where the dome shows run it, nothing indoors (no dome, or
//! a fixed light). Its work per pixel is fixed (a few taps of one 256^2 noise texture made once, with mips), so its
//! cost follows the sky on screen and nothing else.
//!
//! With the cloud shadows on, the layer is fixed to the world LAYER units over the eye: walking passes under it
//! (Sky::pan_step; with them off the sky is as before), so the cloud shadows (config `cloud_shadows`, with Shadows on: Sky::shadow, zone.wgsl cloud_lit, cloud_shadow.wgsl) fall on the
//! ground under the clouds seen and stay there as the camera moves; they take part of the sun's direct light by day.
//!
//! Photosensitivity: nothing here flashes. The clouds drift a fraction of a degree a second at the zenith (a few in
//! gales) and change shape over minutes; every change of weather eases over EASE_SECS, the setting over SHOW_SECS,
//! stepping indoors or out over OUTDOORS_SECS. The noise has a mip chain, so far clouds don't shimmer.
//! `tests::no_pixel_flashes` counts the WCAG 2.3.1 flashes per pixel on the GPU's own frames.
//! `tests::no_cloud_shadow_flashes` does the same for the cloud shadows on the ground, walking and turning too.

use super::{Gpu, Put};
use glam::{DVec2, Mat4, Vec3};

/// One weather's clouds: how much of the sky they cover (0..1), how soft their edges are, the size of their shapes
/// (the noise's scale: larger is smaller clouds), the overcast deck under them (0..1), how dark they are (0..1),
/// the storm cores (0..1), how fast the wind carries them (x the base speed) and the high wisps over them (0..1,
/// drawn on Strong).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub cover: f32,
    pub soft: f32,
    pub scale: f32,
    pub deck: f32,
    pub dark: f32,
    pub core: f32,
    pub speed: f32,
    pub wisp: f32,
}

impl Look {
    const FIELDS: usize = 8;

    fn to_array(self) -> [f32; Self::FIELDS] {
        [self.cover, self.soft, self.scale, self.deck, self.dark, self.core, self.speed, self.wisp]
    }

    fn from_array(a: [f32; Self::FIELDS]) -> Self {
        Self { cover: a[0], soft: a[1], scale: a[2], deck: a[3], dark: a[4], core: a[5], speed: a[6], wisp: a[7] }
    }
}

const FAIR: Look =
    Look { cover: 0.38, soft: 0.16, scale: 0.42, deck: 0.0, dark: 0.0, core: 0.0, speed: 1.0, wisp: 0.6 };

/// The look of weather `tag` (either of retail's two tag tables, dat::weather::WEATHER_TAGS and WEATHER_TAGS_1).
pub fn look_of_tag(tag: &str) -> Look {
    let tag = tag
        .as_bytes()
        .try_into()
        .ok()
        .and_then(|t| crate::dat::weather::table_find(1, t))
        .map_or(tag, |n| crate::dat::weather::WEATHER_TAGS[n as usize]);
    match tag {
        // Sunshine: a few small heaps.
        "suny" => Look { cover: 0.3, wisp: 0.7, ..FAIR },
        // Clouds: bigger, joined ones.
        "clod" => Look { cover: 0.7, soft: 0.25, scale: 0.3, deck: 0.6, dark: 0.3, wisp: 0.35, ..FAIR },
        // Fog: a low pale deck, little shape.
        "mist" => Look { cover: 0.5, soft: 0.3, scale: 0.25, deck: 0.7, dark: 0.08, speed: 0.4, wisp: 0.0, ..FAIR },
        // Hot spells and heat waves: clear but for a few.
        "dryw" | "heat" => Look { cover: 0.15, speed: 0.6, wisp: 0.8, ..FAIR },
        // Rain and squalls: a grey overcast deck.
        "rain" => Look { cover: 0.75, soft: 0.25, scale: 0.28, deck: 0.82, dark: 0.45, core: 0.15, wisp: 0.1, ..FAIR },
        "squl" => {
            Look { cover: 0.8, soft: 0.25, scale: 0.28, deck: 0.88, dark: 0.55, core: 0.25, speed: 1.8, wisp: 0.1 }
        }
        // Dust and sand: thin broken haze, fast.
        "dust" => Look { cover: 0.35, soft: 0.3, scale: 0.5, dark: 0.1, speed: 2.0, wisp: 0.3, ..FAIR },
        "sand" => Look { cover: 0.5, soft: 0.3, scale: 0.5, deck: 0.3, dark: 0.18, speed: 2.6, wisp: 0.2, ..FAIR },
        // Wind and gales: broken heaps, fast.
        "wind" => Look { cover: 0.42, soft: 0.14, scale: 0.48, speed: 2.4, wisp: 0.85, ..FAIR },
        "stom" => Look { cover: 0.55, soft: 0.14, scale: 0.48, dark: 0.15, speed: 3.4, wisp: 0.7, ..FAIR },
        // Snow and blizzards: a pale grey deck.
        "snow" => Look { cover: 0.7, soft: 0.28, scale: 0.3, deck: 0.75, dark: 0.22, wisp: 0.15, ..FAIR },
        "bliz" => Look { cover: 0.8, soft: 0.28, scale: 0.3, deck: 0.9, dark: 0.35, speed: 2.6, wisp: 0.1, ..FAIR },
        // Thunder: dark towering cores in a dark deck.
        "thdr" => {
            Look { cover: 0.72, soft: 0.18, scale: 0.26, deck: 0.85, dark: 0.78, core: 0.7, speed: 1.4, wisp: 0.2 }
        }
        "bolt" => {
            Look { cover: 0.82, soft: 0.18, scale: 0.26, deck: 0.88, dark: 0.86, core: 0.85, speed: 1.8, wisp: 0.15 }
        }
        // Auroras, stellar glare, gloom and darkness: retail's own sky effects carry them; a thin few.
        "aura" | "ligt" => Look { cover: 0.15, ..FAIR },
        "fogd" | "dark" => Look { cover: 0.3, soft: 0.3, deck: 0.2, dark: 0.5, speed: 0.5, wisp: 0.2, ..FAIR },
        // None (`fine`) and anything else.
        _ => FAIR,
    }
}

/// Seconds for a change of weather to come in fully.
pub const EASE_SECS: f32 = 10.0;
/// Seconds for the clouds to come in or go as the setting changes.
pub const SHOW_SECS: f32 = 1.5;
/// Seconds for the clouds to come in after we step outdoors (or the sky comes back), and to go as it goes.
pub const OUTDOORS_SECS: f32 = 3.0;
/// The wind's base drift and the shapes' change, in noise texture units a second.
const DRIFT: f64 = 0.0035;
/// Where the wind's, the walk's and the slow change's offsets wrap (noise texture units): a whole number of tiles at
/// every channel's scale (clouds_lib.wgsl samples at 1, 3.1, 0.5 and 1.3 times, the slow change at 0.5 and 0.7 and the
/// wisps at 0.5), so a wrap is never seen. They wrapped at 1 before, which moved the detail channels at each wrap.
const PERIOD: f64 = 10.0;
/// The cloud layer's height over the eye in world units: what one layer height of the shell is on the ground. The
/// clouds are fixed to the world at it (Sky::pan_step), so their shadows (Sky::shadow) fall under the clouds seen.
pub const LAYER: f32 = 200.0;
/// A camera moving faster than this (world units a second: a warp, a cutscene's camera, a fast dolly) is a cut: the
/// clouds don't follow it, so they never sweep fast across the sky (100 units a second is half a radian a second
/// overhead).
const PAN_CUT: f32 = 100.0;
/// Seconds for the cloud shadows to come in or go as their setting (or a setting they need) changes.
pub const SHADOW_SECS: f32 = 3.0;
/// The share of the sun's direct light a cloud's shadow takes (worldshadow::STRENGTH's shadows take 0.85).
pub const CLOUD_SHADE: f32 = 0.5;
const MORPH: f64 = 0.0015;
/// The high wisps' drift (in their own stretched texture units: they move along their streaks) and how far their
/// wind veers from the low one (radians).
const HIGH_DRIFT: f64 = 0.0012;
const HIGH_VEER: f64 = 0.5;

/// What the settings turn on: Sky 0 Retail, 1 Subtle, 2 Strong; Cloud amount and Cloud speed in percent (100 =
/// the weather's own); Cloud Shadows (with Shadows on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Want {
    pub strength: u32,
    pub amount: u32,
    pub speed: u32,
    pub shadows: bool,
}

impl Want {
    /// Enhanced Graphics' Sky, Cloud Amount and Cloud Speed as the frame draws them.
    pub fn of(e: &crate::enhanced::Enhanced) -> Self {
        Self {
            strength: e.sky_clouds,
            amount: e.sky_cloud_amount,
            speed: e.sky_cloud_speed,
            shadows: e.cloud_shadows != 0 && e.shadows != 0,
        }
    }
}

/// The zones whose sky is part of the place's own look keep retail's sky: Promyvion and its spires, Riverne, the
/// Tu'Lia and Al'Taieu zones and the Empyreal Paradox, Dynamis, Abyssea, Escha - Ru'Aun and Desuetia (zone numbers as
/// the server's).
pub const RETAIL_SKY_ZONES: [u16; 43] = [
    15, 16, 17, 18, 19, 20, 21, 22, 23, 29, 30, 33, 34, 35, 36, 39, 40, 41, 42, 45, 130, 132, 134, 135, 177, 178, 185,
    186, 187, 188, 215, 216, 217, 218, 253, 254, 255, 289, 290, 294, 295, 296, 297,
];

/// Whether `zone` keeps retail's sky whatever the setting.
pub fn retail_sky_zone(zone: u16) -> bool {
    RETAIL_SKY_ZONES.contains(&zone)
}

impl Default for Want {
    fn default() -> Self {
        Self { strength: 0, amount: 100, speed: 100, shadows: false }
    }
}

/// The clouds' state, followed every world frame whether they are on or not (a change of setting or weather finds
/// them where they are).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sky {
    /// The look as it eases (Look::to_array).
    look: [f32; Look::FIELDS],
    /// The look it eases toward, and how far each field had to go when that was set (each eases across its whole
    /// change in EASE_SECS).
    goal: [f32; Look::FIELDS],
    span: [f32; Look::FIELDS],
    /// The zone it is for, whose number also sets the wind's direction.
    pub zone: Option<u16>,
    /// The wind's offset and the shapes' change, wrapped to the texture; the high wisps' own offset.
    wind: DVec2,
    /// How far the camera has walked under the clouds, in noise texture units at the scale of the time (Sky::pan_step),
    /// wrapped at PERIOD, and where it was at the last frame.
    pan: DVec2,
    last_eye: Option<(Vec3, f64)>,
    /// Whether the clouds follow the walk this frame: with their shadows wanted (Sky::step), so with Cloud Shadows off
    /// the sky is as it was.
    panning: bool,
    /// How much the cloud shadows show for their setting (0..1, eased over SHADOW_SECS).
    pub shadow: f32,
    high: DVec2,
    morph: f64,
    clock: f64,
    /// How much shows for the setting (0..1, eased over SHOW_SECS) and outdoors (eased over OUTDOORS_SECS).
    pub show: f32,
    pub outdoors: f32,
    /// The setting the clouds draw with (the last one on, while they fade out after it goes off).
    pub strength: u32,
    /// How much of the sun and of the moon the clouds hide now (0..1, Sky::veil_step: eased, at most VEIL_RATE a
    /// second).
    pub veil: [f32; 2],
    /// The camera's view and clock at the last frame, and how fast it turns lately (radians a second, Sky::turn_step).
    last_view: Option<(Vec3, f64)>,
    turn: f32,
    /// How far the high wisps are hushed for the camera's turning (0..1, eased at most HUSH_RATE a second).
    hush: f32,
}

/// Where an offset blowing along `dir` starts in a new zone: 1 on an axis it falls along, else 0, so its first unit of
/// drift stays inside 0..1 (where the wrap at 1 kept it before PERIOD).
fn start(dir: DVec2) -> DVec2 {
    DVec2::new(if dir.x < 0.0 { 1.0 } else { 0.0 }, if dir.y < 0.0 { 1.0 } else { 0.0 })
}

/// The camera's turning as the high wisps see it: a jump counts at once and settles back over about this long
/// (seconds), counted at most TURN_MAX (radians a second). A turn of more than CUT (radians) in one frame is a camera
/// cut (a zone-in, a warp, a cutscene), not a sweep: it starts the count afresh.
const TURN_SETTLE: f32 = 0.4;
const TURN_MAX: f32 = 6.0;
const CUT: f32 = 1.5;
/// The high wisps fade out as the camera turns faster than HUSH_FROM (radians a second) and are gone by HUSH_TO: swept
/// across the view that fast their streaks would pass a spot more often than a flash may (no_pixel_flashes).
const HUSH_FROM: f32 = 1.2;
const HUSH_TO: f32 = 2.4;
/// The most the wisps' hush changes in a second (they fade, never blink).
const HUSH_RATE: f32 = 1.5;

/// The most the sun's or the moon's veil changes in a second: a cloud's edge crossing the sun dims it over a second
/// or more, never as a flash.
pub const VEIL_RATE: f32 = 0.6;
/// The share of the sun's glow (and the moon's) a full cloud hides: the brightest of it still tints the cloud.
const VEIL_MAX: f32 = 0.9;

impl Sky {
    /// `dt` seconds on in the weather `tag` names in `zone`, as `want` has the settings; `outdoors` when the frame
    /// has a sun or moon (a dome and no fixed light). A new zone starts at its weather's look.
    pub fn step(&mut self, tag: &str, zone: Option<u16>, want: Want, dt: f32, outdoors: bool) {
        let dt = dt.clamp(0.0, 0.5);
        let mut target = look_of_tag(tag);
        let amount = want.amount.min(200) as f32 / 100.0;
        target.cover = (target.cover * amount).min(0.97);
        target.deck *= amount.min(1.0);
        target.wisp *= amount.min(1.0);
        let target = target.to_array();
        let new_zone = zone != self.zone || self.look == [0.0; Look::FIELDS];
        if new_zone {
            // The camera's turning starts afresh in a new zone (its first view is a cut).
            (self.last_view, self.turn, self.last_eye) = (None, 0.0, None);
        }
        self.zone = zone;
        if new_zone {
            // The offsets start where the wind's first steps keep them inside 0..1 (as the wrap at 1 kept them).
            (self.wind, self.high) = (start(self.wind_dir()), start(self.high_dir()));
            (self.pan, self.morph) = (DVec2::ZERO, 0.0);
            // The shadows come in afresh once the zone's first sun map is drawn (want.shadows waits for it).
            self.shadow = 0.0;
        }
        if target != self.goal {
            self.goal = target;
            for ((sp, v), t) in self.span.iter_mut().zip(self.look).zip(target) {
                *sp = (t - v).abs();
            }
        }
        let rate = dt / EASE_SECS;
        for ((v, t), sp) in self.look.iter_mut().zip(target).zip(self.span) {
            let step = if new_zone { f32::INFINITY } else { rate * sp };
            *v = if *v < t { (*v + step).min(t) } else { (*v - step).max(t) };
        }
        if want.strength != 0 {
            self.strength = want.strength;
        }
        let on = want.strength != 0;
        let s = dt / SHOW_SECS;
        self.show = if on { (self.show + s).min(1.0) } else { (self.show - s).max(0.0) };
        let sh = dt / SHADOW_SECS;
        self.shadow = if want.shadows && on { (self.shadow + sh).min(1.0) } else { (self.shadow - sh).max(0.0) };
        self.panning = want.shadows && on || self.shadow > 0.0;
        let o = dt / OUTDOORS_SECS;
        self.outdoors = if new_zone {
            outdoors as u32 as f32
        } else if outdoors {
            (self.outdoors + o).min(1.0)
        } else {
            (self.outdoors - o).max(0.0)
        };
        self.clock += f64::from(dt);
        let speed = f64::from(self.look[6]) * f64::from(want.speed.min(400)) / 100.0;
        let dir = self.wind_dir();
        self.wind = (self.wind + dir * DRIFT * speed * f64::from(dt)).rem_euclid(DVec2::splat(PERIOD));
        self.high = (self.high + self.high_dir() * HIGH_DRIFT * speed * f64::from(dt)).rem_euclid(DVec2::splat(PERIOD));
        self.morph = (self.morph + MORPH * f64::from(dt)).rem_euclid(PERIOD);
    }

    /// The camera at `eye` this frame (after Sky::step): while the cloud shadows are wanted the clouds stay where they
    /// are over the world as it moves, so walking passes under them (and their shadows on the ground stay put). A cut
    /// (faster than PAN_CUT, a long gap, or a new zone) moves nothing; a frame at the same clock keeps the last.
    pub fn pan_step(&mut self, eye: Vec3) {
        if let Some((e0, c0)) = self.last_eye {
            let dt = (self.clock - c0) as f32;
            if dt.abs() <= 1e-4 {
                return;
            }
            let d = glam::Vec2::new(eye.x - e0.x, eye.z - e0.z);
            if self.panning && dt > 0.0 && dt < 0.5 && d.length() <= PAN_CUT * dt {
                self.pan = (self.pan + d.as_dvec2() * f64::from(self.per_unit())).rem_euclid(DVec2::splat(PERIOD));
            }
        }
        self.last_eye = Some((eye, self.clock));
    }

    /// Noise texture units per world unit across the layer at this weather's scale (clouds.wgsl shell_uv at the
    /// zenith, LAYER world units a layer height).
    fn per_unit(&self) -> f32 {
        self.look[2] * 0.4 / LAYER
    }

    /// The clouds' offset in the noise: the wind's and the walk's, wrapped at PERIOD.
    fn offset(&self) -> DVec2 {
        (self.wind + self.pan).rem_euclid(DVec2::splat(PERIOD))
    }

    /// The cloud shadows' uniform (zone.wgsl WorldShadowU cloud and cloud_shape) for the sun toward `to_sun` (world,
    /// y down) seen from `eye`, at `level` of the Dynamic shadows' full strength (worldshadow::strength over its
    /// STRENGTH: dim light and the hours round the change take it away); None when none show. A point `p` reads the
    /// noise at p.xz * cloud.y + cloud.zw: where its ray to the sun meets the layer, so under the eye that is the cloud
    /// seen toward the sun.
    /// The third vec4 (cloud_view) holds the field's mean shade in y (shadow_mean: the far ground's even dimming); the
    /// caller puts a pixel's angle in x. Turning the camera changes nothing (the shadows are on the ground like any
    /// scenery, and soft enough to sweep past: no_cloud_shadow_flashes).
    pub fn shadow(&self, to_sun: Vec3, eye: Vec3, level: f32) -> Option<[[f32; 4]; 3]> {
        let l = self.look();
        let strength = CLOUD_SHADE * level.clamp(0.0, 1.0) * self.shadow * self.show * self.outdoors;
        if !self.shows() || strength <= 0.0 || self.strength == 0 {
            return None;
        }
        let k = self.per_unit();
        let sun = self.shell_at(to_sun.normalize_or(Vec3::NEG_Y));
        let at = (sun + self.offset() - glam::DVec2::new(f64::from(eye.x), f64::from(eye.z)) * f64::from(k))
            .rem_euclid(DVec2::splat(PERIOD));
        // Calibrated on the mip the shadows read (shadow_threshold), so `cover` of the ground lies under them as `cover`
        // of the sky lies under the clouds drawn at full detail.
        let (thr, spread) = shadow_threshold(l.cover);
        let shape = [thr, l.soft * spread * 2.0, l.deck, self.morph as f32];
        Some([[strength, k, at.x as f32, at.y as f32], shape, [0.0, shadow_mean(shape), 0.0, 0.0]])
    }

    /// Where `ray` (normalised, world, y down) meets the cloud shell from the eye, in noise texture units before the
    /// offset (clouds_lib.wgsl shell_uv).
    fn shell_at(&self, ray: Vec3) -> DVec2 {
        let upc = (-ray.y).max(0.02);
        let r = SHELL_R;
        let t = (r * r * upc * upc + 2.0 * r + 1.0).sqrt() - r * upc;
        DVec2::new(f64::from(ray.x), f64::from(ray.z)) * f64::from(t * self.look[2] * 0.4)
    }

    /// The way the wind blows (x, z): a direction of the zone's own, veering slowly.
    fn wind_dir(&self) -> DVec2 {
        let base = f64::from(self.zone.unwrap_or(0)) * 2.399_963;
        let a = base + 0.3 * (self.clock * std::f64::consts::TAU / 180.0).sin();
        DVec2::new(a.cos(), a.sin())
    }

    /// The way the wind blows up where the wisps are: veered from the low wind, and along their streaks.
    fn high_dir(&self) -> DVec2 {
        DVec2::from_angle(HIGH_VEER).rotate(self.wind_dir())
    }

    /// The camera's view `forward` this frame (after Sky::step): how fast it turns, and the high wisps' hush with it.
    /// A frame at the same clock keeps the last; across a long gap (over half a second) the turn only settles.
    pub fn turn_step(&mut self, forward: Vec3) {
        let forward = forward.normalize_or(Vec3::Z);
        if let Some((f0, c0)) = self.last_view {
            let dt = (self.clock - c0) as f32;
            if dt.abs() > 1e-4 {
                let angle = f0.angle_between(forward);
                let now = if dt > 0.0 && dt < 0.5 && angle <= CUT { angle / dt } else { 0.0 };
                let now = if now.is_finite() { now.min(TURN_MAX) } else { 0.0 };
                let dt = dt.abs().min(0.5);
                self.turn = now.max(self.turn * (-dt / TURN_SETTLE).exp());
                let goal = smoothstep(HUSH_FROM, HUSH_TO, self.turn);
                let step = HUSH_RATE * dt;
                self.hush += (goal - self.hush).clamp(-step, step);
            }
        }
        if self.last_view.is_none_or(|l| l.1 != self.clock) {
            self.last_view = Some((forward, self.clock));
        }
    }

    /// The look as it is now.
    pub fn look(&self) -> Look {
        Look::from_array(self.look)
    }

    /// How much of the sky our clouds hold now (0..1): retail's own cloud layers are faded by the rest.
    pub fn cover_share(&self) -> f32 {
        if self.strength == 0 { 0.0 } else { self.show * self.outdoors }
    }

    /// Whether the clouds show now (drawn while they fade out after the setting goes off).
    pub fn shows(&self) -> bool {
        self.show > 0.0 && self.outdoors > 0.0 && self.strength != 0
    }

    /// The clouds' alpha toward `to` (world, y down; 0..1), as clouds.wgsl draws it (from the noise's level 0, without
    /// the high wisps): a point's worth, the sun's or the moon's centre, at this frame's wind.
    pub fn alpha_toward(&self, to: Vec3) -> f32 {
        if !self.shows() {
            return 0.0;
        }
        let ray = to.normalize_or(Vec3::NEG_Y);
        let up = -ray.y;
        let l = self.look();
        let uv = (self.shell_at(ray) + self.offset()).as_vec2();
        let m = self.morph as f32;
        let n = sample(uv, 0) * 0.6
            + sample(uv * 3.1 + glam::Vec2::new(0.37, m), 1) * 0.22
            + sample(uv * 0.5 + glam::Vec2::new(m * 0.5, 0.71), 2) * 0.18;
        let (thr, spread) = threshold(l.cover);
        let w = l.soft * spread * 2.0;
        let dens = smoothstep(thr - w * 0.25, thr + w, n);
        let erode = (1.0 - sample(uv * 1.3 + glam::Vec2::new(m * 0.7, 0.19), 3)) * 0.45;
        let dens = ((dens - erode) / (1.0 - erode)).clamp(0.0, 1.0).max(l.deck * (0.78 + 0.22 * n));
        dens * smoothstep(0.02, 0.16, up) * self.show * self.outdoors * smoothstep(0.0, 0.05, l.cover + l.deck)
    }

    /// The sun's and the moon's veils as they would end up (Sky::veil, not eased: zone-shot's still frames).
    pub fn veil_now(&self, sun: Vec3, moon: Vec3) -> [f32; 2] {
        [sun, moon].map(|to| self.alpha_toward(to) * VEIL_MAX)
    }

    /// The sun's and the moon's veils (Sky::veil) eased `dt` seconds toward the clouds' alpha toward each (`sun`,
    /// `moon`: the way to them, world, y down).
    pub fn veil_step(&mut self, sun: Vec3, moon: Vec3, dt: f32) {
        let step = dt.clamp(0.0, 0.5) * VEIL_RATE;
        let goals = self.veil_now(sun, moon);
        for (v, goal) in self.veil.iter_mut().zip(goals) {
            *v = if *v < goal { (*v + step).min(goal) } else { (*v - step).max(goal) };
        }
    }

    /// The cover and deck scaled by Cloud amount `percent`, at once (zone-shot's FFXI_SKY_AMOUNT).
    pub fn amount(&mut self, percent: u32) {
        let a = percent.min(200) as f32 / 100.0;
        self.look[0] = (self.look[0] * a).min(0.97);
        self.look[3] *= a.min(1.0);
        self.look[7] *= a.min(1.0);
    }

    /// The weather's look in full, outdoors, at `clock` seconds of wind: zone-shot's frames (FFXI_SKY_CLOUDS).
    pub fn full(tag: &str, zone: u16, strength: u32, clock: f64) -> Self {
        let mut s = Self::default();
        s.step(tag, Some(zone), Want { strength, ..Default::default() }, 0.0, true);
        s.show = 1.0;
        s.clock = clock;
        let dir = s.wind_dir();
        s.wind = (start(dir) + dir * DRIFT * f64::from(s.look[6]) * clock).rem_euclid(DVec2::splat(PERIOD));
        s.high = (start(s.high_dir()) + s.high_dir() * HIGH_DRIFT * f64::from(s.look[6]) * clock)
            .rem_euclid(DVec2::splat(PERIOD));
        s.morph = (MORPH * clock).rem_euclid(PERIOD);
        s
    }

    /// The cloud shadows in full (zone-shot's FFXI_CLOUD_SHADOWS).
    pub fn with_shadows(mut self) -> Self {
        self.shadow = 1.0;
        self
    }
}

/// What a frame of clouds is drawn from.
#[derive(Clone, Copy, Debug)]
pub struct CloudFrame {
    pub view_proj: Mat4,
    pub eye: Vec3,
    /// The target holds gamma bytes (no sRGB encode).
    pub gamma: bool,
    /// Retail's dome rings (colours horizon to zenith, gamma; and their elevations).
    pub sky: ([Vec3; 8], [f32; 8]),
    /// The way the sun's (or moon's) light travels (world y down) and its colour (gamma).
    pub light_dir: Vec3,
    pub light: Vec3,
    pub moon: bool,
}

impl CloudFrame {
    /// The frame from the zone's lighting, None indoors (no dome, or a fixed light).
    pub fn of(view_proj: Mat4, eye: Vec3, gamma: bool, l: &crate::dat::weather::Lighting) -> Option<Self> {
        let sky = l.sky.filter(|_| !l.fixed)?;
        // `two` holds the sun and the moon (direction, colour each): the sun while it is above the horizon.
        let moon = l.two[0].y <= 0.0;
        let (light_dir, light) = if moon { (l.two[2], l.two[3]) } else { (l.two[0], l.two[1]) };
        Some(Self { view_proj, eye, gamma, sky, light_dir, light: light.min(Vec3::ONE), moon })
    }
}

/// What the water reads the clouds through (Clouds::prepare_water): this frame's uniform and the noise.
#[derive(Clone, Debug)]
pub struct WaterClouds {
    pub uniform: wgpu::Buffer,
    pub noise: wgpu::TextureView,
}

/// The pass's uniform (clouds_lib.wgsl CloudU).
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CloudU {
    inv_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    sky_colors: [[f32; 4]; 8],
    sky_stops: [[f32; 4]; 2],
    shape: [f32; 4],
    tone: [f32; 4],
    wind: [f32; 4],
    sun: [f32; 4],
    light: [f32; 4],
    high: [f32; 4],
}

/// The uniform for `frame` with the clouds in `sky`, None when nothing shows.
pub fn uniform(frame: &CloudFrame, sky: &Sky) -> Option<CloudU> {
    if !sky.shows() {
        return None;
    }
    let l = sky.look();
    let mut u = CloudU::zeroed_u();
    u.inv_view_proj = frame.view_proj.inverse().to_cols_array_2d();
    u.eye = [frame.eye.x, frame.eye.y, frame.eye.z, frame.gamma as u32 as f32];
    for i in 0..8 {
        let c = frame.sky.0[i];
        u.sky_colors[i] = [c.x, c.y, c.z, 1.0];
        u.sky_stops[i / 4][i % 4] = frame.sky.1[i];
    }
    let (level, spread) = threshold(l.cover);
    u.shape = [level, l.soft * spread * 2.0, l.scale, l.deck];
    u.tone = [l.dark, l.core, l.cover, sky.show * sky.outdoors];
    let off = sky.offset();
    u.wind = [off.x as f32, off.y as f32, sky.morph as f32, (sky.strength >= 2) as u32 as f32];
    let to = -frame.light_dir.normalize_or(Vec3::NEG_Y);
    u.sun = [to.x, to.y, to.z, frame.moon as u32 as f32];
    u.light = [frame.light.x, frame.light.y, frame.light.z, 0.0];
    let hd = sky.high_dir();
    let wisp = if sky.strength >= 2 { l.wisp * (1.0 - sky.hush) } else { 0.0 };
    u.high = [sky.high.x as f32, sky.high.y as f32, wisp, hd.y.atan2(hd.x) as f32];
    Some(u)
}

impl CloudU {
    fn zeroed_u() -> Self {
        bytemuck::Zeroable::zeroed()
    }
}

/// The cloud field's level (clouds.wgsl `field`: 0.6 R + 0.22 G + 0.18 B of the noise) that leaves `cover` of the sky
/// above it, and the field's spread (the middle two thirds' width), from the noise itself, so a cover means that
/// share of the sky whatever the noise's shape.
pub fn threshold(cover: f32) -> (f32, f32) {
    static SORTED: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    let v = SORTED.get_or_init(|| {
        let n = noise_bytes();
        let mut v: Vec<f32> = n
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| (0.6 * f32::from(p[0]) + 0.22 * f32::from(p[1]) + 0.18 * f32::from(p[2])) / 255.0)
            .collect();
        v.sort_by(f32::total_cmp);
        v
    });
    let q = |f: f32| v[((f.clamp(0.0, 1.0) * (v.len() - 1) as f32) as usize).min(v.len() - 1)];
    (q(1.0 - cover), q(0.84) - q(0.16))
}

/// The mip of the noise the cloud shadows read near the eye (cloud_shadow.wgsl CLOUD_LOD).
const SHADOW_MIP: u32 = 4;

/// The noise at SHADOW_MIP (box-averaged, as the GPU's mips), as floats 0..1.
fn shadow_noise() -> &'static [[f32; 4]] {
    static MIP: std::sync::OnceLock<Vec<[f32; 4]>> = std::sync::OnceLock::new();
    MIP.get_or_init(|| {
        let n = noise_bytes();
        let side = (n.len() / 4).isqrt();
        let (b, m) = (1usize << SHADOW_MIP, side >> SHADOW_MIP);
        let mut out = vec![[0.0f32; 4]; m * m];
        for (i, o) in out.iter_mut().enumerate() {
            let (x0, y0) = ((i % m) * b, (i / m) * b);
            for y in y0..y0 + b {
                for x in x0..x0 + b {
                    let p = (y * side + x) * 4;
                    for c in 0..4 {
                        o[c] += f32::from(n[p + c]) / 255.0 / (b * b) as f32;
                    }
                }
            }
        }
        out
    })
}

/// The cloud field's level at the shadows' mip that leaves `cover` of the ground under it, and its spread, as `threshold` finds them at full detail: the coarse mip's field is narrower (blurred toward its mean), so
/// the full-detail level would leave almost nothing above it in fair weather and the shadows would not show.
pub fn shadow_threshold(cover: f32) -> (f32, f32) {
    static SORTED: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    let v = SORTED.get_or_init(|| {
        let mut v: Vec<f32> = shadow_noise().iter().map(|p| 0.6 * p[0] + 0.22 * p[1] + 0.18 * p[2]).collect();
        v.sort_by(f32::total_cmp);
        v
    });
    let q = |f: f32| v[((f.clamp(0.0, 1.0) * (v.len() - 1) as f32) as usize).min(v.len() - 1)];
    (q(1.0 - cover), q(0.84) - q(0.16))
}

/// The mean of cloud_shadow.wgsl's cloud_cover over the whole noise at the shadows' mip for `shape` (its level, edge,
/// deck and change): the shade the far ground takes evenly, so the distance neither shimmers nor lightens.
pub fn shadow_mean(shape: [f32; 4]) -> f32 {
    let [thr, w, deck, _] = shape;
    let v = shadow_noise();
    let sum: f32 = v
        .iter()
        .map(|p| {
            let n = 0.6 * p[0] + 0.22 * p[1] + 0.18 * p[2];
            let dens = smoothstep(thr - w * 0.25, thr + w, n);
            let erode = (1.0 - p[3]) * 0.45;
            let dens = ((dens - erode) / (1.0 - erode)).clamp(0.0, 1.0);
            dens + (CLOUD_OVERCAST - dens) * deck
        })
        .sum();
    sum / v.len() as f32
}

/// cloud_shadow.wgsl CLOUD_OVERCAST.
const CLOUD_OVERCAST: f32 = 0.55;

/// The SHELL_R of clouds.wgsl: the shell's radius in layer heights.
const SHELL_R: f32 = 12.0;

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The noise texture (noise()), made once.
fn noise_bytes() -> &'static [u8] {
    static NOISE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    NOISE.get_or_init(noise)
}

/// Channel `ch` of the noise at `uv` (wrapped, bilinear: the texture's level 0 as the sampler reads it), 0..1.
fn sample(uv: glam::Vec2, ch: usize) -> f32 {
    let n = noise_bytes();
    let side = NOISE_SIDE as f32;
    let p = uv * side - 0.5;
    let (x0, y0) = (p.x.floor(), p.y.floor());
    let (fx, fy) = (p.x - x0, p.y - y0);
    let at = |x: f32, y: f32| {
        let (x, y) =
            ((x as i64).rem_euclid(NOISE_SIDE as i64) as usize, (y as i64).rem_euclid(NOISE_SIDE as i64) as usize);
        f32::from(n[(y * NOISE_SIDE + x) * 4 + ch]) / 255.0
    };
    let a = at(x0, y0) + (at(x0 + 1.0, y0) - at(x0, y0)) * fx;
    let b = at(x0, y0 + 1.0) + (at(x0 + 1.0, y0 + 1.0) - at(x0, y0 + 1.0)) * fx;
    a + (b - a) * fy
}

/// The noise texture's side; its four channels tile at it.
pub const NOISE_SIDE: usize = 256;

/// The noise texture (RGBA8, tiling): R the clouds' shapes (fbm, 4 cells across), G their detail (16 across), B the
/// slow change of shape (8 across, its own seed), A the fine detail that breaks up the edges (32 across). Made once,
/// the same every run.
pub fn noise() -> Vec<u8> {
    let n = NOISE_SIDE;
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (u, v) = (x as f32 / n as f32, y as f32 / n as f32);
            let o = (y * n + x) * 4;
            out[o] = to_byte(fbm(u, v, 4, 5, 1));
            out[o + 1] = to_byte(fbm(u, v, 16, 3, 2));
            out[o + 2] = to_byte(fbm(u, v, 8, 4, 3));
            out[o + 3] = to_byte(fbm(u, v, 32, 2, 4));
        }
    }
    out
}

fn to_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Tiling fractal value noise at (u, v) in 0..1: `cells` across at the first octave, doubling each, `octaves` of them,
/// normalised to about 0..1.
fn fbm(u: f32, v: f32, cells: u32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 0.5, 0.0);
    for o in 0..octaves {
        let c = cells << o;
        sum += amp * value(u * c as f32, v * c as f32, c, seed.wrapping_mul(31).wrapping_add(o));
        norm += amp;
        amp *= 0.5;
    }
    // Spread the sum (which bunches near 0.5) toward the whole range.
    ((sum / norm - 0.5) * 1.8 + 0.5).clamp(0.0, 1.0)
}

/// Smooth value noise on a grid that wraps every `period` cells.
fn value(x: f32, y: f32, period: u32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let p = period as i64;
    let at = |i: f32, j: f32| hash((i as i64).rem_euclid(p) as u32, (j as i64).rem_euclid(p) as u32, seed);
    let a = at(x0, y0) + (at(x0 + 1.0, y0) - at(x0, y0)) * sx;
    let b = at(x0, y0 + 1.0) + (at(x0 + 1.0, y0 + 1.0) - at(x0, y0 + 1.0)) * sx;
    a + (b - a) * sy
}

fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

/// The mip chain of an RGBA8 square of side `side` (2x2 box averages), level 0 first.
fn mips(level0: Vec<u8>, side: usize) -> Vec<(usize, Vec<u8>)> {
    let mut out = vec![(side, level0)];
    while out.last().unwrap().0 > 1 {
        let (s, prev) = out.last().unwrap();
        let h = s / 2;
        let mut next = vec![0u8; h * h * 4];
        for y in 0..h {
            for x in 0..h {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| u32::from(prev[((2 * y + dy) * s + 2 * x + dx) * 4 + c]);
                    next[(y * h + x) * 4 + c] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                }
            }
        }
        out.push((h, next));
    }
    out
}

/// The clouds' pass: their shapes and colour (clouds_lib.wgsl, also the water's: reflect.wgsl) and the pass's own.
const WGSL: &str = concat!(include_str!("clouds_lib.wgsl"), include_str!("clouds.wgsl"));

/// The clouds' pipeline, noise and uniform, made at the first frame that shows them.
pub struct Clouds {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// The water's reflections of the sky (prepare_water): their uniform (the mirrored camera's when Water's High
    /// mirrors the scene) and its group, and the noise as the water reads it.
    water_uniform: wgpu::Buffer,
    water_group: wgpu::BindGroup,
    /// The mirrored scene's sky: the dome with the clouds over it, opaque (fs_clouds_sky).
    water_pipe: wgpu::RenderPipeline,
    noise: wgpu::TextureView,
    /// The sky veil (fs_veil): its pipeline and layout, and the scene kept before retail's sky elements (snap) with
    /// its bind group.
    veil_pipe: wgpu::RenderPipeline,
    veil_layout: wgpu::BindGroupLayout,
    before: Option<(wgpu::Texture, wgpu::TextureFormat, wgpu::BindGroup)>,
    /// snap kept this frame's scene (veil draws only then).
    snapped: bool,
}

impl Clouds {
    /// `scene`: the scene target's format.
    pub fn new(gpu: &Gpu, scene: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky clouds"),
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
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky clouds"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky clouds"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let veil_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky veil"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let veil_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky veil"),
            bind_group_layouts: &[Some(&layout), Some(&veil_layout)],
            immediate_size: 0,
        });
        // Over the dome by the clouds' alpha; the scene's alpha kept.
        let blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky clouds"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_clouds"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: super::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_clouds"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: scene,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // The mirrored scene's sky: the same, the dome under the clouds drawn too.
        let water_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky clouds water"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_clouds"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: super::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_clouds_sky"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: scene,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // The veil: no depth test (where only scenery is, the scene is the same before and after the sky elements).
        let veil_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky veil"),
            layout: Some(&veil_pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_clouds"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_veil"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: scene,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let levels = mips(noise(), NOISE_SIDE);
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sky clouds noise"),
            size: wgpu::Extent3d { width: NOISE_SIDE as u32, height: NOISE_SIDE as u32, depth_or_array_layers: 1 },
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, (side, data)) in levels.iter().enumerate() {
            let side = *side as u32;
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 4), rows_per_image: Some(side) },
                wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
            );
        }
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky clouds noise"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let noise = tex.create_view(&Default::default());
        let made = |label| {
            let uniform = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: std::mem::size_of::<CloudU>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&noise) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                ],
            });
            (uniform, group)
        };
        let (uniform, group) = made("sky clouds");
        let (water_uniform, water_group) = made("sky clouds water");
        Self {
            pipeline,
            uniform,
            group,
            water_uniform,
            water_group,
            water_pipe,
            noise,
            veil_pipe,
            veil_layout,
            before: None,
            snapped: false,
        }
    }

    /// Keeps the scene in `tex` as it is before retail's sky elements are drawn (veil puts them under the clouds),
    /// read through a view of `format` (the format the clouds draw in). False, and nothing kept (the copy freed when
    /// `tex` is None: the clouds don't show), when `tex` can't be copied or `format` isn't one of its own.
    pub fn snap(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        tex: Option<&wgpu::Texture>,
        format: wgpu::TextureFormat,
    ) -> bool {
        let Some(tex) = tex else {
            (self.snapped, self.before) = (false, None);
            return false;
        };
        let same = format == tex.format() || format.remove_srgb_suffix() == tex.format().remove_srgb_suffix();
        self.snapped = tex.usage().contains(wgpu::TextureUsages::COPY_SRC) && same;
        if !self.snapped {
            return false;
        }
        if self
            .before
            .as_ref()
            .is_none_or(|(t, f, _)| t.size() != tex.size() || t.format() != tex.format() || *f != format)
        {
            let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("sky veil before"),
                size: tex.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: tex.format(),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: if format == tex.format() { &[] } else { std::slice::from_ref(&format) },
            });
            let view = t.create_view(&wgpu::TextureViewDescriptor { format: Some(format), ..Default::default() });
            let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sky veil before"),
                layout: &self.veil_layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
            });
            self.before = Some((t, format, g));
        }
        let Some((t, _, _)) = &self.before else { return false };
        encoder.copy_texture_to_texture(tex.as_image_copy(), t.as_image_copy(), tex.size());
        true
    }

    /// What retail's sky elements added since snap, under the clouds pixel by pixel, into `color` (the view of snap's
    /// texture in its format); nothing without a snap this frame. Its uniform is the frame's (prepare).
    pub fn veil(&self, encoder: &mut wgpu::CommandEncoder, color: &wgpu::TextureView) {
        let Some((_, _, before)) = self.before.as_ref().filter(|_| self.snapped) else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sky veil"),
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
        pass.set_pipeline(&self.veil_pipe);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_bind_group(1, before, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Writes this frame's uniform; false when nothing shows (then `draw` must not run).
    pub fn prepare(&self, gpu: &Gpu, frame: Option<&CloudFrame>, sky: &Sky) -> bool {
        let Some(u) = frame.and_then(|f| uniform(f, sky)) else { return false };
        gpu.queue.put(&self.uniform, 0, bytemuck::bytes_of(&u));
        true
    }

    /// The noise (with its mips), which the cloud shadows read too (zone.wgsl cloud_lit).
    pub fn noise(&self) -> &wgpu::TextureView {
        &self.noise
    }

    /// The clouds into `pass` (bind group 0 is theirs afterwards: the caller binds its own again).
    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Writes the water's uniform for `frame` (the camera the mirrored scene is drawn from, or the frame's own: the
    /// water's rays use only its sky and clouds); None when nothing shows, else what reflect.wgsl reads them through
    /// (render/reflect.rs Reflections::set_clouds).
    pub fn prepare_water(&self, gpu: &Gpu, frame: Option<&CloudFrame>, sky: &Sky) -> Option<WaterClouds> {
        let u = frame.and_then(|f| uniform(f, sky))?;
        gpu.queue.put(&self.water_uniform, 0, bytemuck::bytes_of(&u));
        Some(WaterClouds { uniform: self.water_uniform.clone(), noise: self.noise.clone() })
    }

    /// The sky with the clouds into the mirrored scene's `pass` (Water's High) where its scenery left the sky, with
    /// the water's uniform (prepare_water: from the mirrored camera); the dome under them drawn again (fs_clouds_sky).
    /// Bind group 0 is theirs afterwards.
    pub fn draw_water(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.water_pipe);
        pass.set_bind_group(0, &self.water_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every weather of both tag tables has a look, the two tables alike, and the heavier of each pair is no
    /// lighter.
    #[test]
    fn every_weather_has_a_look() {
        for n in 0..20 {
            let a = look_of_tag(crate::dat::weather::WEATHER_TAGS[n]);
            let b = look_of_tag(crate::dat::weather::WEATHER_TAGS_1[n]);
            assert_eq!(a, b, "{n}");
            assert!((0.0..=1.0).contains(&a.cover) && a.soft > 0.0 && a.scale > 0.0 && a.speed > 0.0, "{n}");
        }
        for (light, heavy) in [("rain", "squl"), ("snow", "bliz"), ("thdr", "bolt"), ("wind", "stom")] {
            let (l, h) = (look_of_tag(light), look_of_tag(heavy));
            assert!(h.cover >= l.cover && h.dark >= l.dark, "{light} {heavy}");
        }
        assert!(look_of_tag("rain").deck > 0.5 && look_of_tag("suny").deck == 0.0);
    }

    /// A change of weather eases over EASE_SECS; a new zone starts at its weather's look; Retail draws nothing.
    #[test]
    fn weather_eases_and_zone_starts_at_its_look() {
        let on = Want { strength: 1, ..Default::default() };
        let mut s = Sky::default();
        s.step("suny", Some(100), on, 0.1, true);
        assert_eq!(s.look(), look_of_tag("suny"));
        for _ in 0..50 {
            s.step("rain", Some(100), on, 0.1, true);
        }
        let half = s.look();
        assert!(half.cover > look_of_tag("suny").cover && half.cover < look_of_tag("rain").cover, "{half:?}");
        for _ in 0..60 {
            s.step("rain", Some(100), on, 0.1, true);
        }
        assert_eq!(s.look(), look_of_tag("rain"));
        s.step("suny", Some(101), on, 0.1, true);
        assert_eq!(s.look(), look_of_tag("suny"));
        let mut off = Sky::default();
        off.step("suny", Some(100), Want::default(), 0.1, true);
        assert!(!off.shows());
    }

    /// Cloud amount scales the cover (0 none), and the wind's offset stays wrapped.
    #[test]
    fn amount_and_wind() {
        let mut s = Sky::default();
        s.step("clod", Some(100), Want { strength: 1, amount: 0, speed: 100, shadows: false }, 0.1, true);
        assert_eq!(s.look().cover, 0.0);
        let mut s = Sky::default();
        for _ in 0..10_000 {
            s.step("stom", Some(7), Want { strength: 2, amount: 200, speed: 400, shadows: false }, 0.5, true);
        }
        assert!(s.look().cover <= 0.97);
        assert!((0.0..PERIOD).contains(&s.wind.x) && (0.0..PERIOD).contains(&s.wind.y), "{:?}", s.wind);
    }

    /// The high wisps hush while the camera turns fast, never all at once, and come back once it slows.
    #[test]
    fn wisps_hush_while_turning() {
        let mut s = Sky::full("suny", 102, 2, 95.0);
        let fps = 60.0;
        let step = |s: &mut Sky, a: f32| {
            s.step("suny", Some(102), Want { strength: 2, ..Default::default() }, 1.0 / fps, true);
            s.turn_step(Vec3::new(a.sin(), -0.5, a.cos()));
        };
        let (mut a, mut last) = (0.0f32, 0.0f32);
        for _ in 0..120 {
            step(&mut s, a);
            assert!(s.hush - last <= HUSH_RATE / fps + 1e-5, "eased");
            last = s.hush;
            a += 3.0 / fps;
        }
        assert!(s.hush > 0.99, "hushed turning 3 radians a second: {}", s.hush);
        for _ in 0..120 {
            step(&mut s, a);
            assert!(last - s.hush <= HUSH_RATE / fps + 1e-5, "eased");
            last = s.hush;
            a += 0.3 / fps;
        }
        assert!(s.hush < 0.01, "back turning slowly: {}", s.hush);
        // A cut (half a turn in one frame) is not a sweep.
        for k in 0..60 {
            step(&mut s, a + if k >= 30 { std::f32::consts::PI } else { 0.0 });
        }
        assert!(s.hush < 0.01, "a cut leaves them: {}", s.hush);
    }

    /// The sun's and the moon's veils follow the clouds toward each, never faster than VEIL_RATE a second, and are
    /// nothing with the setting off or Cloud Amount None.
    #[test]
    fn veil_follows_the_clouds_slowly() {
        let sun = Vec3::new(0.3, -0.8, 0.2);
        let moon = Vec3::new(-0.4, -0.6, 0.1);
        let mut s = Sky::default();
        let want = Want { strength: 1, amount: 200, speed: 400, shadows: false };
        let dt = 1.0 / 75.0;
        let mut last = s.veil;
        let mut most = 0.0f32;
        let mut seen = [0.0f32; 2];
        for _ in 0..75 * 60 {
            s.step("thdr", Some(102), want, dt, true);
            s.veil_step(sun, moon, dt);
            for k in 0..2 {
                most = most.max((s.veil[k] - last[k]).abs() / dt);
                seen[k] = seen[k].max(s.veil[k]);
            }
            last = s.veil;
        }
        assert!(most <= VEIL_RATE * 1.001, "{most}");
        assert!(seen[0] > 0.3 && seen[1] > 0.3, "the thunder deck covers them: {seen:?}");
        for _ in 0..75 * 5 {
            s.veil_step(sun, moon, dt);
        }
        for (v, to) in s.veil.into_iter().zip([sun, moon]) {
            assert!((v - s.alpha_toward(to) * VEIL_MAX).abs() < 0.05, "{v}");
        }
        let mut none = Sky::default();
        for _ in 0..75 * 5 {
            none.step("thdr", Some(102), Want { amount: 0, ..want }, dt, true);
            none.veil_step(sun, moon, dt);
        }
        assert_eq!(none.veil, [0.0; 2]);
        let mut off = Sky::default();
        for _ in 0..75 * 5 {
            off.step("thdr", Some(102), Want::default(), dt, true);
            off.veil_step(sun, moon, dt);
        }
        assert_eq!(off.veil, [0.0; 2]);
    }

    /// The CPU's alpha toward a direction (alpha_toward, for the sun's and moon's veils) is the pass's own: at the
    /// centre of the GPU's frame, looking that way, in sunshine, clouds and thunder.
    #[test]
    fn alpha_toward_matches_the_pass() {
        use super::super::scenefx::test_util::filled;
        let Ok(gpu) = Gpu::headless() else { return };
        let size = [512u32, 512];
        let row = size[0] as usize * 4;
        let clouds = Clouds::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        let depth = gpu
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: super::super::DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let mut checked = 0;
        let mut worst = 0.0f32;
        for tag in ["suny", "clod", "thdr"] {
            for clock in [30.0, 95.0, 210.0] {
                for look in [Vec3::new(0.2, -0.9, 0.3), Vec3::new(-0.6, -0.5, 0.4), Vec3::new(0.7, -0.3, -0.5)] {
                    let s = Sky::full(tag, 102, 1, clock);
                    let fr = frame(look, Vec3::splat(0.5), Vec3::ONE);
                    assert!(clouds.prepare(&gpu, Some(&fr), &s));
                    // Over black and over white: the alpha is 1 less their difference.
                    let mut px = [[0.0f32; 3]; 2];
                    for (k, v) in [0u8, 255].into_iter().enumerate() {
                        let (tex, view) = filled(&gpu, size, |_, _| [v, v, v, 255]);
                        let mut enc = gpu.device.create_command_encoder(&Default::default());
                        {
                            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: None,
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &view,
                                    resolve_target: None,
                                    depth_slice: None,
                                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                                })],
                                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                    view: &depth,
                                    depth_ops: Some(wgpu::Operations {
                                        load: wgpu::LoadOp::Clear(1.0),
                                        store: wgpu::StoreOp::Discard,
                                    }),
                                    stencil_ops: None,
                                }),
                                ..Default::default()
                            });
                            clouds.draw(&mut pass);
                        }
                        let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                            label: None,
                            size: (row * size[1] as usize) as u64,
                            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                            mapped_at_creation: false,
                        });
                        enc.copy_texture_to_buffer(
                            tex.as_image_copy(),
                            wgpu::TexelCopyBufferInfo {
                                buffer: &buf,
                                layout: wgpu::TexelCopyBufferLayout {
                                    offset: 0,
                                    bytes_per_row: Some(row as u32),
                                    rows_per_image: Some(size[1]),
                                },
                            },
                            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                        );
                        gpu.queue.submit([enc.finish()]);
                        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                        gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
                        let data = buf.slice(..).get_mapped_range().unwrap();
                        // The centre: between pixels 255 and 256 of each axis, their mean.
                        for (x, y) in [(255usize, 255usize), (256, 255), (255, 256), (256, 256)] {
                            for c in 0..3 {
                                px[k][c] += f32::from(data[y * row + x * 4 + c]) / 255.0 / 4.0;
                            }
                        }
                    }
                    let gpu_alpha = 1.0 - (0..3).map(|c| px[1][c] - px[0][c]).sum::<f32>() / 3.0;
                    let cpu = s.alpha_toward(look);
                    worst = worst.max((gpu_alpha - cpu).abs());
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 27);
        assert!(worst < 0.05, "worst difference {worst}");
    }

    /// The sky veil: what was drawn after the snap shows by 1 less the clouds' alpha (a star under a thick deck goes,
    /// in a gap it stays), and where nothing was drawn the scene is unchanged to the byte.
    #[test]
    fn veil_hides_what_the_sky_drew() {
        use super::super::scenefx::test_util::filled;
        let Ok(gpu) = Gpu::headless() else { return };
        let size = [64u32, 64];
        let row = size[0] as usize * 4;
        let mut clouds = Clouds::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        let mut worst = 0.0f32;
        for (tag, clock) in [("suny", 30.0), ("suny", 95.0), ("thdr", 30.0), ("clod", 210.0)] {
            let look = Vec3::new(0.2, -0.9, 0.3);
            let s = Sky::full(tag, 102, 2, clock);
            let fr = frame(look, Vec3::splat(0.5), Vec3::ONE);
            assert!(clouds.prepare(&gpu, Some(&fr), &s));
            let (tex, view) = filled(&gpu, size, |_, _| [100, 120, 140, 255]);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            assert!(clouds.snap(&gpu, &mut enc, Some(&tex), wgpu::TextureFormat::Rgba8Unorm));
            gpu.queue.submit([enc.finish()]);
            // A white star over the four centre pixels, after the snap.
            for (x, y) in [(31u32, 31u32), (32, 31), (31, 32), (32, 32)] {
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x, y, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &[255, 255, 255, 255],
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
                    wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                );
            }
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            clouds.veil(&mut enc, &view);
            let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (row * size[1] as usize) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            enc.copy_texture_to_buffer(
                tex.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buf,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row as u32),
                        rows_per_image: Some(size[1]),
                    },
                },
                wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            );
            gpu.queue.submit([enc.finish()]);
            buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            let data = buf.slice(..).get_mapped_range().unwrap();
            for y in 0..size[1] as usize {
                for x in 0..size[0] as usize {
                    let p = &data[y * row + x * 4..y * row + x * 4 + 3];
                    if !(31..=32).contains(&x) || !(31..=32).contains(&y) {
                        assert_eq!(p, [100, 120, 140], "{tag} {clock}: unchanged at {x},{y}");
                    }
                }
            }
            // The star's red: 100 + 155 x (1 - alpha), alpha as the CPU has it toward the centre.
            let red = f32::from(data[31 * row + 31 * 4]);
            let want = 100.0 + 155.0 * (1.0 - s.alpha_toward(look));
            worst = worst.max((red - want).abs() / 155.0);
        }
        assert!(worst < 0.08, "worst {worst}");
    }

    /// The noise tiles: its first and last columns and rows are neighbours.
    #[test]
    fn noise_tiles() {
        let n = noise();
        let at = |x: usize, y: usize, c: usize| f32::from(n[(y * NOISE_SIDE + x) * 4 + c]);
        for c in 0..3 {
            let mut edge = 0.0;
            let mut inside = 0.0;
            for i in 0..NOISE_SIDE {
                edge += (at(0, i, c) - at(NOISE_SIDE - 1, i, c)).abs() + (at(i, 0, c) - at(i, NOISE_SIDE - 1, c)).abs();
                inside += (at(100, i, c) - at(101, i, c)).abs() + (at(i, 100, c) - at(i, 101, c)).abs();
            }
            assert!(edge < inside * 2.0 + NOISE_SIDE as f32, "channel {c}: edge {edge} inside {inside}");
        }
    }

    /// A frame looking from the origin toward `look` (y down), over a dome of one `sky` colour lit by `light`.
    fn frame(look: Vec3, sky: Vec3, light: Vec3) -> CloudFrame {
        let cam = crate::render::Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::ZERO,
            target: look,
            up: Vec3::NEG_Y,
            fov_y: 0.8,
        };
        let stops = [0.0, 0.1, 0.2, 0.3, 0.5, 0.7, 0.85, 1.0];
        CloudFrame {
            view_proj: cam.view_proj(16.0 / 9.0),
            eye: Vec3::ZERO,
            gamma: true,
            sky: ([sky; 8], stops),
            light_dir: Vec3::new(0.3, 1.0, 0.2).normalize(),
            light,
            moon: false,
        }
    }

    /// No pixel flashes (photosensitive epilepsy): the pass's own GPU frames, 75 a second for 6 seconds, in fair
    /// weather, clouds and thunder at the most amount and the fastest wind, by day and by night, the camera looking up
    /// and standing or turning (1.6 and 3 radians a second). Each frame is drawn over black and over white, and the
    /// light is counted over the dome's colour (the pass draws nowhere else) as WCAG 2.3.1's general flash: at most
    /// one a second on average and three in any second. Standing, every pixel is counted; turning, every block of
    /// about 10 degrees of view (WCAG counts a flash over a quarter of 10 degrees).
    #[test]
    fn no_pixel_flashes() {
        use super::super::scenefx::test_util::{changes, filled, luminance};
        let Ok(gpu) = Gpu::headless() else { return };
        let size = [160u32, 90];
        let clouds = Clouds::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        let (fps, secs) = (75usize, 6usize);
        let frames = fps * secs;
        let (black, black_view) = filled(&gpu, size, |_, _| [0, 0, 0, 255]);
        let (white, white_view) = filled(&gpu, size, |_, _| [255, 255, 255, 255]);
        let depth = gpu
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: super::super::DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let row = (size[0] * 4).div_ceil(256) * 256;
        let frame_bytes = u64::from(row * size[1]);
        let pixels = (size[0] * size[1]) as usize;
        let mut drawn_any = false;
        let mut failed = Vec::new();
        let want = |strength| Want { strength, amount: 200, speed: 400, shadows: false };
        let day = (Vec3::new(0.55, 0.6, 0.85), Vec3::new(1.0, 0.95, 0.8));
        let night = (Vec3::new(0.08, 0.08, 0.16), Vec3::new(0.5, 0.55, 0.7));
        for tag in ["suny", "clod", "thdr"] {
            for (sky, light) in [day, night] {
                for turn in [0.0f32, 1.6, 3.0] {
                    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                        label: None,
                        size: frame_bytes * 2 * frames as u64,
                        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                        mapped_at_creation: false,
                    });
                    let mut s = Sky::default();
                    for _ in 0..fps * 4 {
                        s.step(tag, Some(102), want(2), 1.0 / fps as f32, true);
                    }
                    for f in 0..frames {
                        let t = f as f32 / fps as f32;
                        s.step(tag, Some(102), want(2), 1.0 / fps as f32, true);
                        let a = turn * t;
                        let look = Vec3::new(a.sin(), -0.5, a.cos());
                        s.turn_step(look);
                        let fr = frame(look, sky, light);
                        assert!(clouds.prepare(&gpu, Some(&fr), &s));
                        for (k, (tex, view)) in [(&black, &black_view), (&white, &white_view)].into_iter().enumerate() {
                            let val = if k == 0 { 0u8 } else { 255 };
                            gpu.queue.write_texture(
                                tex.as_image_copy(),
                                &vec![val; (size[0] * size[1] * 4) as usize],
                                wgpu::TexelCopyBufferLayout {
                                    offset: 0,
                                    bytes_per_row: Some(size[0] * 4),
                                    rows_per_image: Some(size[1]),
                                },
                                wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                            );
                            let mut enc = gpu.device.create_command_encoder(&Default::default());
                            {
                                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                    label: None,
                                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                        view,
                                        resolve_target: None,
                                        depth_slice: None,
                                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                                    })],
                                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                        view: &depth,
                                        depth_ops: Some(wgpu::Operations {
                                            load: wgpu::LoadOp::Clear(1.0),
                                            store: wgpu::StoreOp::Discard,
                                        }),
                                        stencil_ops: None,
                                    }),
                                    ..Default::default()
                                });
                                clouds.draw(&mut pass);
                            }
                            enc.copy_texture_to_buffer(
                                tex.as_image_copy(),
                                wgpu::TexelCopyBufferInfo {
                                    buffer: &buf,
                                    layout: wgpu::TexelCopyBufferLayout {
                                        offset: frame_bytes * (2 * f + k) as u64,
                                        bytes_per_row: Some(row),
                                        rows_per_image: Some(size[1]),
                                    },
                                },
                                wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                            );
                            gpu.queue.submit([enc.finish()]);
                        }
                    }
                    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                    gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
                    let data = buf.slice(..).get_mapped_range().unwrap();
                    let at = |f: usize, k: usize, p: usize| -> [f32; 3] {
                        let (x, y) = (p % size[0] as usize, p / size[0] as usize);
                        let o = frame_bytes as usize * (2 * f + k) + y * row as usize + x * 4;
                        [0, 1, 2].map(|c| f32::from(data[o + c]) / 255.0)
                    };
                    // Standing, each pixel is counted. Turning, the sky's shapes sweep across the pixels as any
                    // scenery does (motion, not a flash): there each block of 20 x 18 pixels (about 10 degrees of
                    // view across) is counted on its mean light.
                    let (bw, bh) = if turn == 0.0 { (1, 1) } else { (20usize, 18usize) };
                    let (nx, ny) = (size[0] as usize / bw, size[1] as usize / bh);
                    // Over the dome: the pass draws nowhere else (far-plane depth test).
                    let greys = [sky.to_array()];
                    let mut lum = vec![vec![0.0f32; frames]; nx * ny * greys.len()];
                    for p in 0..pixels {
                        let (x, y) = (p % size[0] as usize, p / size[0] as usize);
                        let blk = (y / bh) * nx + x / bw;
                        for f in 0..frames {
                            let (b, w) = (at(f, 0, p), at(f, 1, p));
                            drawn_any |= b.iter().any(|x| *x > 0.05);
                            for (g, grey) in greys.iter().enumerate() {
                                let l = luminance([0, 1, 2].map(|c| grey[c] * (w[c] - b[c]) + b[c]));
                                lum[blk * greys.len() + g][f] += l / (bw * bh) as f32;
                            }
                        }
                    }
                    let mut worst = (0.0f32, 0u32);
                    for l in &lum {
                        let rate = changes(l) as f32 / 2.0 / secs as f32;
                        let most =
                            (0..secs).map(|s| changes(&l[s * fps..((s + 1) * fps + 1).min(frames)])).max().unwrap_or(0);
                        worst = (worst.0.max(rate), worst.1.max(most));
                    }
                    if std::env::var_os("FFXI_FLASH_REPORT").is_some() {
                        eprintln!(
                            "{tag} sky {sky} turning {turn}: {} a second, {} changes in one second",
                            worst.0, worst.1
                        );
                    }
                    if worst.0 > 1.0 || worst.1 > 6 {
                        failed.push(format!(
                            "{tag} sky {sky} turning {turn}: {} a second, {} in one second",
                            worst.0, worst.1
                        ));
                    }
                }
            }
        }
        assert!(drawn_any, "the clouds show");
        assert!(failed.is_empty(), "{failed:#?}");
    }

    /// The cloud shadows fall under the clouds seen: under the eye, the ground reads the same point of the noise as
    /// the sky toward the sun (as the veil finds it), whatever the wind and the walk; and a point of the ground keeps
    /// its place in the noise as the camera walks or turns (only the wind moves it), while a cut moves nothing.
    #[test]
    fn shadows_fall_under_the_clouds_seen() {
        let want = Want { strength: 2, amount: 100, speed: 100, shadows: true };
        let mut s = Sky::default();
        let mut eye = Vec3::new(-120.0, -20.0, 340.0);
        for _ in 0..120 {
            s.step("clod", Some(102), want, 1.0 / 30.0, true);
            s.pan_step(eye);
        }
        let to_sun = Vec3::new(0.4, -0.7, -0.3).normalize();
        let wrap = |v: DVec2| v.rem_euclid(DVec2::splat(PERIOD));
        let near = |a: DVec2, b: DVec2| {
            let d = wrap(a - b + DVec2::splat(PERIOD / 2.0)) - DVec2::splat(PERIOD / 2.0);
            d.length() < 1e-4
        };
        let ground = |s: &Sky, eye: Vec3, p: Vec3| {
            let [c, _, _] = s.shadow(to_sun, eye, 1.0).unwrap();
            DVec2::new(f64::from(p.x * c[1] + c[2]), f64::from(p.z * c[1] + c[3]))
        };
        assert!(near(ground(&s, eye, eye), wrap(s.shell_at(to_sun) + s.offset())));
        // Walking 2 units a frame (60 a second, a fast mount) for a second, the wind still: a point ahead stays put.
        let still = Want { speed: 0, ..want };
        let p = eye + Vec3::new(30.0, 8.0, -12.0);
        let before = ground(&s, eye, p);
        for _ in 0..30 {
            eye += Vec3::new(1.6, 0.2, -1.2);
            s.step("clod", Some(102), still, 1.0 / 30.0, true);
            s.pan_step(eye);
        }
        let after = ground(&s, eye, p);
        assert!(near(before, after), "{before} {after}");
        assert!(near(ground(&s, eye, eye), wrap(s.shell_at(to_sun) + s.offset())));
        // A cut: the sky stays as it was (the ground at the new place is new ground).
        let sky = wrap(s.shell_at(to_sun) + s.offset());
        eye += Vec3::new(500.0, 0.0, 0.0);
        s.step("clod", Some(102), still, 1.0 / 30.0, true);
        s.pan_step(eye);
        assert!(near(sky, wrap(s.shell_at(to_sun) + s.offset())));
        // A dolly faster than PAN_CUT (150 units a second) moves nothing either.
        for _ in 0..30 {
            eye += Vec3::new(5.0, 0.0, 0.0);
            s.step("clod", Some(102), still, 1.0 / 30.0, true);
            s.pan_step(eye);
        }
        assert!(near(sky, wrap(s.shell_at(to_sun) + s.offset())));
        // With the cloud shadows off (once faded out) the clouds don't follow the walk: the sky is as before.
        let mut plain = s;
        for _ in 0..100 {
            plain.step("clod", Some(102), Want { shadows: false, ..still }, 1.0 / 30.0, true);
            plain.pan_step(eye);
        }
        let sky = wrap(plain.shell_at(to_sun) + plain.offset());
        for _ in 0..30 {
            eye += Vec3::new(1.0, 0.0, 1.0);
            plain.step("clod", Some(102), Want { shadows: false, ..still }, 1.0 / 30.0, true);
            plain.pan_step(eye);
        }
        assert!(near(sky, wrap(plain.shell_at(to_sun) + plain.offset())));
        // Off: the setting, Shadows (Want::of), Sky Retail, no strength, indoors.
        let mut off = s;
        off.shadow = 0.0;
        assert!(off.shadow(to_sun, eye, 1.0).is_none());
        assert!(s.shadow(to_sun, eye, 0.0).is_none());
        let mut retail = s;
        for _ in 0..200 {
            retail.step("clod", Some(102), Want { strength: 0, ..want }, 0.05, true);
        }
        assert!(retail.shadow(to_sun, eye, 1.0).is_none());
        let mut e = crate::enhanced::Enhanced::RETAIL;
        (e.sky_clouds, e.cloud_shadows) = (2, 1);
        assert!(!Want::of(&e).shadows, "Shadows Retail");
        e.shadows = 1;
        assert!(Want::of(&e).shadows);
    }

    /// Turning the camera leaves the shadows as they are (a fade for it brightened the whole view at each turn).
    #[test]
    fn turning_keeps_the_shadows() {
        let want = Want { strength: 2, amount: 100, speed: 100, shadows: true };
        let mut s = Sky::default();
        let (to_sun, eye) = (Vec3::new(0.3, -0.8, 0.2).normalize(), Vec3::new(5.0, -10.0, 7.0));
        for _ in 0..240 {
            s.step("suny", Some(102), want, 1.0 / 60.0, true);
            s.pan_step(eye);
        }
        let before = s.shadow(to_sun, eye, 1.0).unwrap()[0][0];
        for f in 0..120 {
            s.step("suny", Some(102), Want { speed: 0, ..want }, 1.0 / 60.0, true);
            s.turn_step(Vec3::new((f as f32 * 0.05).sin(), 0.2, (f as f32 * 0.05).cos()));
            assert_eq!(s.shadow(to_sun, eye, 1.0).unwrap()[0][0], before);
        }
    }

    /// The setting eases in and out over SHADOW_SECS, never at once.
    #[test]
    fn cloud_shadows_ease() {
        let want = |shadows| Want { strength: 1, amount: 100, speed: 100, shadows };
        let mut s = Sky::default();
        s.step("suny", Some(102), want(true), 0.0, true);
        let mut last = s.shadow;
        for k in 0..(SHADOW_SECS * 60.0) as usize + 10 {
            s.step("suny", Some(102), want(k < 400), 1.0 / 60.0, true);
            assert!((s.shadow - last).abs() <= 1.0 / 60.0 / SHADOW_SECS + 1e-6);
            last = s.shadow;
        }
    }

    /// No cloud shadow flashes (photosensitive epilepsy): the shadows' own cover (cloud_shadow.wgsl, as zone.wgsl
    /// cloud_lit reads it) on flat ground under the camera, the GPU's frames, 75 a second for 6 seconds, at the most
    /// amount and the fastest wind, in fair weather, clouds, rain, squalls, storms and thunder, and a change from fair
    /// to thunder and back; standing, walking (8 units a second, the pan's walk), turning at 0.8 to 3 radians a second,
    /// and flicking the camera (3 radians a second for 0.3 s every 1.2 s). Nothing fades for the turning (that lifted
    /// the whole view's brightness at each turn): the shadows' edges are soft and wide enough to sweep past. The far ground's
    /// mip is the one a 1080-line screen reads (finer than the test's own pixels, so harsher). The ground's colour is
    /// 0.9 x its light (gamma), the sun 45% of it (see `shares`). Counted as WCAG 2.3.1's general flash, held to a
    /// stricter rule: at most one flash a second on average and two changes in any one second. Standing and walking
    /// every pixel is counted; turning, every block of about 10 degrees of view (the ground sweeps by as any scenery
    /// does: motion, not a flash).
    #[test]
    fn no_cloud_shadow_flashes() {
        use super::super::scenefx::test_util::{changes, luminance};
        let Ok(gpu) = Gpu::headless() else { return };
        let device = &gpu.device;
        let clouds = Clouds::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        let off = super::super::worldshadow::Off::new(&gpu);
        let wgsl = concat!(
            r#"
struct U { inv_vp: mat4x4<f32>, eye: vec4<f32>, cloud: vec4<f32>, shape: vec4<f32>, misc: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var cloud_noise: texture_2d<f32>;
@group(0) @binding(2) var cloud_samp: sampler;
struct O { @builtin(position) clip: vec4<f32>, @location(0) ndc: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> O {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    return O(vec4<f32>(p, 0.5, 1.0), p);
}
@fragment fn fs(in: O) -> @location(0) vec4<f32> {
    let far = u.inv_vp * vec4<f32>(in.ndc, 1.0, 1.0);
    let ray = normalize(far.xyz / far.w - u.eye.xyz);
    if (ray.y <= 0.01) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    let p = u.eye.xyz + ray * (-u.eye.y / ray.y);
    let lit = 1.0 - u.cloud.x * cloud_cover(p.xz * u.cloud.y + u.cloud.zw, u.shape, cloud_lod(p, u.eye.xyz, u.cloud.y, u.eye.w), u.misc.y);
    return vec4<f32>(vec3<f32>(0.9 * (1.0 - u.misc.x * (1.0 - lit))), 1.0);
}
"#,
            include_str!("cloud_shadow.wgsl")
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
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
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 128,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(clouds.noise()) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&off.cloud_samp) },
            ],
        });
        let size = [160u32, 90];
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let (fps, secs) = (75usize, 6usize);
        let frames = fps * secs;
        let row = (size[0] * 4).div_ceil(256) * 256;
        let frame_bytes = u64::from(row * size[1]);
        let pixels = (size[0] * size[1]) as usize;
        let want = Want { strength: 2, amount: 200, speed: 400, shadows: true };
        let to_sun = Vec3::new(0.5, -0.6, 0.3).normalize();
        let mut failed = Vec::new();
        let mut shaded_any = false;
        // (weather, then weather after the first second; turning radians a second; walking units a second; flicks)
        let mut cases = Vec::new();
        for tag in ["suny", "clod", "rain", "squl", "stom", "thdr"] {
            for (turn, walk) in [(0.0f32, 0.0f32), (0.0, 8.0), (0.8, 0.0), (1.2, 0.0), (1.6, 0.0), (3.0, 0.0)] {
                cases.push((tag, tag, turn, walk, false));
            }
            cases.push((tag, tag, 3.0, 0.0, true));
        }
        cases.push(("suny", "thdr", 0.0, 0.0, false));
        cases.push(("thdr", "suny", 0.0, 8.0, false));
        // Held to the rule: the sun 45% of the ground's light (a full cloud's shade leaves 0.58 of its luminance; the
        // darkest the game's renders showed was 0.66). Reported only: all of it the sun's (FFXI_FLASH_REPORT).
        let shares: &[f32] = if std::env::var_os("FFXI_FLASH_REPORT").is_some() { &[0.45, 1.0] } else { &[0.45] };
        let cases: Vec<_> = shares.iter().flat_map(|&sh| cases.iter().map(move |c| (sh, *c))).collect();
        for (share, (tag, then, turn, walk, flick)) in cases {
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: frame_bytes * frames as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut s = Sky::default();
            let mut eye = Vec3::new(10.0, -10.0, -30.0);
            for _ in 0..fps * 4 {
                s.step(tag, Some(102), want, 1.0 / fps as f32, true);
                s.pan_step(eye);
            }
            for f in 0..frames {
                let t = f as f32 / fps as f32;
                s.step(if t < 1.0 { tag } else { then }, Some(102), want, 1.0 / fps as f32, true);
                // Flicks: turning for the first 0.3 s of every 1.2 s, still between.
                let a = if flick { turn * ((t / 1.2).floor() * 0.3 + (t % 1.2).min(0.3)) } else { turn * t };
                let look = Vec3::new(a.sin(), 0.35, a.cos());
                eye += Vec3::new(0.0, 0.0, walk / fps as f32);
                s.pan_step(eye);
                s.turn_step(look);
                let cam = crate::render::Camera {
                    jitter: glam::Vec2::ZERO,
                    eye,
                    target: eye + look,
                    up: Vec3::NEG_Y,
                    fov_y: 0.8,
                };
                let [c, shape, cv] = s.shadow(to_sun, eye, 1.0).unwrap_or([[0.0; 4]; 3]);
                let mut u = [0.0f32; 32];
                u[..16].copy_from_slice(&cam.view_proj(16.0 / 9.0).inverse().to_cols_array());
                u[16..20].copy_from_slice(&[eye.x, eye.y, eye.z, 0.8 / 1080.0]);
                u[20..24].copy_from_slice(&c);
                u[24..28].copy_from_slice(&shape);
                (u[28], u[29]) = (share, cv[1]);
                gpu.queue.write_buffer(&ubuf, 0, bytemuck::cast_slice(&u));
                let mut enc = device.create_command_encoder(&Default::default());
                {
                    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: None,
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        ..Default::default()
                    });
                    pass.set_pipeline(&pipe);
                    pass.set_bind_group(0, &group, &[]);
                    pass.draw(0..3, 0..1);
                }
                enc.copy_texture_to_buffer(
                    target.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: &buf,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: frame_bytes * f as u64,
                            bytes_per_row: Some(row),
                            rows_per_image: Some(size[1]),
                        },
                    },
                    wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                );
                gpu.queue.submit([enc.finish()]);
            }
            buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            let data = buf.slice(..).get_mapped_range().unwrap();
            let (bw, bh) = if turn == 0.0 { (1, 1) } else { (20usize, 18usize) };
            let (nx, ny) = (size[0] as usize / bw, size[1] as usize / bh);
            let mut lum = vec![vec![0.0f32; frames]; nx * ny];
            for p in 0..pixels {
                let (x, y) = (p % size[0] as usize, p / size[0] as usize);
                let blk = (y / bh) * nx + x / bw;
                for (f, l) in lum[blk].iter_mut().enumerate() {
                    let o = frame_bytes as usize * f + y * row as usize + x * 4;
                    let c = [0, 1, 2].map(|k| f32::from(data[o + k]) / 255.0);
                    shaded_any |= c[0] > 0.0 && c[0] < 0.85;
                    *l += luminance(c) / (bw * bh) as f32;
                }
            }
            let mut worst = (0.0f32, 0u32);
            for l in &lum {
                let rate = changes(l) as f32 / 2.0 / secs as f32;
                let most = (0..secs).map(|s| changes(&l[s * fps..((s + 1) * fps + 1).min(frames)])).max().unwrap_or(0);
                worst = (worst.0.max(rate), worst.1.max(most));
            }
            let name = format!("sun share {share}: {tag}->{then} turning {turn} walking {walk} flicks {flick}");
            if std::env::var_os("FFXI_FLASH_REPORT").is_some() {
                eprintln!("{name}: {} flashes a second, {} changes in one second", worst.0, worst.1);
            }
            if share < 1.0 && (worst.0 > 1.0 || worst.1 > 2) {
                failed.push(format!("{name}: {} a second, {} changes in one second", worst.0, worst.1));
            }
        }
        assert!(shaded_any, "the shadows show");
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
