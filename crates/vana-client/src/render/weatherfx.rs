//! Weather particles (ours, not retail; Settings > Enhanced Weather, config `weather_particles` and `weather_kinds`):
//! small things in the air around the camera that the zone's weather brings, over retail's own weather effects. Six
//! kinds, each with its switch: embers in a hot spell or heat wave, dust in a dust or sand storm, leaves and faint
//! wind streaks in wind and gales, snow that drifts down or blows in a blizzard, soft coloured motes under auroras
//! and stellar glare, and ash in gloom and darkness. Rain and thunder stay as retail draws them (Wet Ground,
//! render/rain.rs, is the rain's). Outdoors only, as the wet ground: nothing without a sun or moon in the frame.
//!
//! One instanced draw a kind, no vertex buffer, no storage buffer and no compute: each particle is worked out in the
//! vertex shader from its index and a few numbers a frame (where its kind has drifted to, how far its life cycles
//! have run), so nothing is kept per particle and nothing grows with the scene. The particles fill a box centred a
//! little ahead of the camera (where it sees most of them), wrapped as the camera moves and fading out well inside
//! the box's faces, so none pops in or out at the edge; the scene's depth hides those behind scenery.
//!
//! Photosensitivity: nothing here flashes, twinkles or strobes. Each particle fades in and out over seconds of its
//! life and keeps its colour; one is never drawn under 2.5 pixels across (a smaller one keeps its light, spread
//! thinner), so none shimmers as it crosses pixels; those close to the camera fade out before they grow large;
//! and a particle fades while it sweeps across the screen fast (the camera turning or running, or the particle's own
//! speed close by). A change of weather eases the particles in and out over EASE_SECS, a few at a time.
//! `tests::no_pixel_flashes` counts the WCAG 2.3.1 flashes per pixel on the GPU's own frames.

use super::Gpu;
use super::scenefx::Frame;
use glam::{DVec3, Vec3};

/// The kinds, in the order of their switches (config `weather_kinds`, bit n for kind n).
pub const KINDS: usize = 6;
/// Every kind on (config `weather_kinds`'s default).
pub const ALL: u32 = (1 << KINDS) - 1;

/// What a kind looks like and how it moves. `[light, heavy]` pairs are for the lighter and the heavier of its two
/// weathers (a hot spell and a heat wave), or for auroras and stellar glare, which differ in colour only.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// The kind's switch on the settings page.
    pub name: &'static str,
    pub help: &'static str,
    /// Particles at Strong in the heavy weather: the most drawn.
    pub count: u32,
    /// The share of `count` the light weather shows.
    pub light_share: f32,
    /// Across (units).
    pub size: f32,
    /// One particle's life and the time it takes to fade in and to fade out (seconds).
    pub life: f32,
    pub fade: f32,
    /// Its own speed down (units a second; world y points down, so a negative one rises).
    pub fall: [f32; 2],
    /// Its speed with the wind (units a second).
    pub wind: [f32; 2],
    /// How far it sways (units) and how fast (radians a second).
    pub wobble: f32,
    pub wobble_rate: f32,
    /// How much of what is behind its middle it covers, 0..1.
    pub cover: f32,
    /// 1 gives its own light (not dimmed at night), 0 lit by the zone, between: some of each.
    pub glow: f32,
    /// Its colour (gamma space), and the other end of the spread each particle takes its own between.
    pub colour: [[f32; 3]; 2],
    pub spread: [[f32; 3]; 2],
    /// The share drawn as long faint streaks along the wind, and their length (units).
    pub streaks: f32,
    pub streak_len: f32,
    /// Turns a second while it tumbles, 0 a round particle (a leaf otherwise).
    pub spin: f32,
    /// The box it fills (half its side, units), centred SHIFT of it ahead of the camera, where the eye sees most of it.
    pub radius: f32,
}

pub const LOOKS: [Look; KINDS] = [
    Look {
        name: "Embers",
        help: "Glowing embers rise slowly on the air in a hot spell or a heat wave (not retail).",
        count: 2500,
        light_share: 0.5,
        size: 0.07,
        life: 7.0,
        fade: 2.5,
        fall: [-0.3, -0.45],
        wind: [0.4, 0.6],
        wobble: 0.4,
        wobble_rate: 0.8,
        cover: 0.5,
        glow: 1.0,
        colour: [[1.0, 0.5, 0.16], [1.0, 0.42, 0.1]],
        spread: [[1.0, 0.72, 0.34], [1.0, 0.6, 0.22]],
        streaks: 0.0,
        streak_len: 0.0,
        spin: 0.0,
        radius: 12.0,
    },
    Look {
        name: "Dust & Sand",
        help: "Grains of dust blow past in a dust storm, thicker and faster sand in a sand storm (not retail).",
        count: 9000,
        light_share: 0.5,
        size: 0.05,
        life: 6.0,
        fade: 2.0,
        fall: [0.05, 0.0],
        wind: [1.8, 3.2],
        wobble: 0.25,
        wobble_rate: 1.2,
        cover: 0.45,
        glow: 0.0,
        colour: [[0.76, 0.68, 0.55], [0.82, 0.68, 0.46]],
        spread: [[0.62, 0.55, 0.45], [0.72, 0.56, 0.36]],
        streaks: 0.0,
        streak_len: 0.0,
        spin: 0.0,
        radius: 10.0,
    },
    Look {
        name: "Wind",
        help: "Leaves tumble past on the wind, with faint streaks of moving air; more in gales (not retail).",
        count: 1800,
        light_share: 0.6,
        size: 0.16,
        life: 8.0,
        fade: 2.5,
        fall: [0.2, 0.15],
        wind: [3.0, 5.0],
        wobble: 0.5,
        wobble_rate: 1.0,
        cover: 0.55,
        glow: 0.0,
        colour: [[0.42, 0.5, 0.22], [0.42, 0.5, 0.22]],
        spread: [[0.56, 0.42, 0.2], [0.56, 0.42, 0.2]],
        streaks: 0.35,
        streak_len: 2.5,
        spin: 0.25,
        radius: 14.0,
    },
    Look {
        name: "Snow",
        help: "Snowflakes drift down around you when it snows, and blow sideways, thicker, in a blizzard (not retail).",
        count: 9000,
        light_share: 0.45,
        size: 0.08,
        life: 9.0,
        fade: 2.5,
        fall: [0.9, 1.3],
        wind: [0.4, 3.0],
        wobble: 0.35,
        wobble_rate: 1.0,
        cover: 0.65,
        glow: 0.0,
        colour: [[0.95, 0.96, 1.0], [0.95, 0.96, 1.0]],
        spread: [[0.84, 0.87, 0.94], [0.84, 0.87, 0.94]],
        streaks: 0.0,
        streak_len: 0.0,
        spin: 0.0,
        radius: 12.0,
    },
    Look {
        name: "Aurora Motes",
        help: "Soft motes of coloured light float slowly in the air under auroras and stellar glare (not retail).",
        count: 1500,
        light_share: 1.0,
        size: 0.08,
        life: 10.0,
        fade: 3.5,
        fall: [-0.06, -0.06],
        wind: [0.1, 0.1],
        wobble: 0.5,
        wobble_rate: 0.5,
        cover: 0.55,
        glow: 1.0,
        colour: [[0.45, 1.0, 0.7], [1.0, 0.92, 0.7]],
        spread: [[0.55, 0.62, 1.0], [0.95, 0.95, 1.0]],
        streaks: 0.0,
        streak_len: 0.0,
        spin: 0.0,
        radius: 12.0,
    },
    Look {
        name: "Gloom Ash",
        help: "Dark flakes of ash drift down in gloom, more in darkness (not retail).",
        count: 5000,
        light_share: 0.5,
        size: 0.07,
        life: 8.0,
        fade: 2.5,
        fall: [0.3, 0.4],
        wind: [0.4, 0.8],
        wobble: 0.4,
        wobble_rate: 0.9,
        cover: 0.55,
        glow: 0.35,
        colour: [[0.36, 0.33, 0.36], [0.3, 0.26, 0.34]],
        spread: [[0.46, 0.43, 0.43], [0.4, 0.34, 0.44]],
        streaks: 0.0,
        streak_len: 0.0,
        spin: 0.0,
        radius: 12.0,
    },
];

/// The kind weather `number` (0x057's, or an event's) brings, and whether it is the heavier of the two (1) or not
/// (0), by its tag (dat::weather::WEATHER_TAGS: retail's weather numbers 4..19).
pub fn kind_of(number: u16) -> Option<(usize, f32)> {
    kind_of_tag(crate::dat::weather::weather_tag(number))
}

/// The kind a weather `tag` brings (either of retail's two tag tables, dat::weather::WEATHER_TAGS and WEATHER_TAGS_1:
/// the one in force names the weather the zone shows).
pub fn kind_of_tag(tag: &str) -> Option<(usize, f32)> {
    let tag = crate::dat::weather::table_find(1, tag.as_bytes().try_into().ok()?)
        .map_or(tag, |n| crate::dat::weather::WEATHER_TAGS[n as usize]);
    Some(match tag {
        "dryw" => (0, 0.0),
        "heat" => (0, 1.0),
        "dust" => (1, 0.0),
        "sand" => (1, 1.0),
        "wind" => (2, 0.0),
        "stom" => (2, 1.0),
        "snow" => (3, 0.0),
        "bliz" => (3, 1.0),
        "aura" => (4, 0.0),
        "ligt" => (4, 1.0),
        "fogd" => (5, 0.0),
        "dark" => (5, 1.0),
        _ => return None,
    })
}

/// Seconds for a kind to come in fully once its weather starts, and to go once it ends.
pub const EASE_SECS: f32 = 10.0;

/// The share of `count` each Weather Particles setting draws (1 Subtle, 2 Strong).
pub fn strength_share(strength: u32) -> f32 {
    match strength {
        0 => 0.0,
        1 => 0.4,
        _ => 1.0,
    }
}

/// Instances a kind's draw can reach: kind k draws from k x SLOT.
const SLOT: u32 = 16384;

/// How far ahead of the eye a kind's box is centred, as a share of its `radius`.
pub const SHIFT: f32 = 0.6;

/// The share of the particles that fade in or out together as the density changes (each at its own place in it): at
/// EASE_SECS a whole change, each particle takes 3 s.
const BAND: f32 = 0.3;

/// Seconds for the particles to come in after we step outdoors (or the sky comes back), and to go as it goes.
pub const OUTDOORS_SECS: f32 = 3.0;

/// The camera's motion as the particles take it (units and radians a second): it follows the frames' own with these
/// time constants, rising (seconds) as well as falling, so a one-frame jolt (a camera snap, collision pushing the eye)
/// barely counts, and a turn fades the particles out over a few tenths of a second rather than in a frame.
const MOTION_RISE: f32 = 0.3;
const MOTION_FALL: f32 = 0.5;
const MOTION_MAX: [f32; 2] = [30.0, 6.0];

/// Seconds the box's centre takes to follow the camera's forward (it sits ahead of the eye): a turn moves it
/// slowly, so particles cross its fading shell slowly.
const AIM_SECS: f32 = 1.5;

/// The wind's direction veers this far each way (radians) over WIND_VEER_SECS, and gusts by this share over
/// WIND_GUST_SECS: both slow and smooth.
const WIND_VEER: f64 = 0.35;
const WIND_VEER_SECS: f64 = 90.0;
const WIND_GUST: f64 = 0.15;
const WIND_GUST_SECS: f64 = 23.0;

/// One kind's state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KindState {
    /// How many of `count` show, 0..1 (eased).
    pub density: f32,
    /// Light 0 .. heavy 1 (eased).
    pub heavy: f32,
    /// Where the kind has drifted to (units), wrapped to its box.
    pub drift: DVec3,
}

/// The particles' state, followed every world frame whether they are on or not (a change of setting or weather finds
/// them where they are).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    pub kinds: [KindState; KINDS],
    /// Seconds run.
    pub clock: f64,
    /// The zone it is for, whose number also sets the wind's direction.
    pub zone: Option<u16>,
    /// The camera's motion (units and radians a second, eased both ways: MOTION_RISE, MOTION_FALL).
    pub motion: [f32; 2],
    last_view: Option<(Vec3, Vec3)>,
    /// The way the box's centre lies from the eye (the camera's forward, eased over AIM_SECS).
    pub aim: Vec3,
    /// How much is outdoors (a sun or moon in the frame), 0..1, eased over OUTDOORS_SECS.
    pub outdoors: f32,
    /// The light the zone gives the lit kinds (gamma space).
    pub light: [f32; 3],
}

/// Where the particles are seen from this frame.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    pub forward: Vec3,
    /// A sun or moon in the frame (scenefx::Frame::sun): outdoors.
    pub outdoors: bool,
}

/// What the settings turn on: Weather Particles 0 off, 1 Subtle, 2 Strong, and the kinds (bit n kind n).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Want {
    pub strength: u32,
    pub kinds: u32,
}

impl Want {
    pub fn any(&self) -> bool {
        self.strength != 0 && self.kinds & ALL != 0
    }
}

impl Air {
    /// `dt` seconds on in the weather `tag` names in `zone`, as `want` has the settings, seen from `view`. Every change
    /// eases: a new zone too starts with none and brings its weather's in over EASE_SECS.
    pub fn step(&mut self, tag: &str, zone: Option<u16>, want: Want, dt: f32, view: View) {
        let dt = dt.clamp(0.0, 0.5);
        let now = kind_of_tag(tag);
        let new_zone = zone != self.zone;
        self.zone = zone;
        let rate = dt / EASE_SECS;
        for (k, s) in self.kinds.iter_mut().enumerate() {
            let look = &LOOKS[k];
            let (target, heavy) = match now {
                Some((n, h)) if n == k && want.kinds & (1 << k) != 0 => {
                    (strength_share(want.strength) * (look.light_share + (1.0 - look.light_share) * h), Some(h))
                }
                _ => (0.0, None),
            };
            if new_zone {
                // The last zone's particles stay behind; this one's come in.
                s.density = 0.0;
                if let Some(h) = heavy {
                    s.heavy = h;
                }
            }
            s.density =
                if s.density < target { (s.density + rate).min(target) } else { (s.density - rate).max(target) };
            if let Some(h) = heavy {
                s.heavy = if s.heavy < h { (s.heavy + rate).min(h) } else { (s.heavy - rate).max(h) };
            }
        }
        let out = dt / OUTDOORS_SECS;
        self.outdoors = if new_zone { 0.0 } else { self.outdoors };
        self.outdoors = if view.outdoors { (self.outdoors + out).min(1.0) } else { (self.outdoors - out).max(0.0) };
        self.clock += f64::from(dt);
        let wind = self.wind();
        for (k, s) in self.kinds.iter_mut().enumerate() {
            let side = 2.0 * f64::from(LOOKS[k].radius);
            let v = velocity(k, s.heavy, wind).as_dvec3();
            s.drift = (s.drift + v * f64::from(dt)).rem_euclid(DVec3::splat(side));
        }
        // How fast the camera moves and turns (the particles fade while they sweep across the screen), and where the
        // box's centre lies.
        let forward = view.forward.try_normalize().unwrap_or(Vec3::Z);
        if new_zone || self.aim == Vec3::ZERO {
            self.aim = forward;
        } else {
            let k = 1.0 - (-dt / AIM_SECS).exp();
            self.aim = self.aim.lerp(forward, k).try_normalize().unwrap_or(forward);
        }
        if new_zone {
            self.motion = [0.0; 2];
        } else if let Some((e0, f0)) = self.last_view.filter(|_| dt > 1e-4) {
            let turn = f0.angle_between(forward);
            let turn = if turn.is_finite() { turn } else { 0.0 };
            self.motion = motion_after(self.motion, view.eye.distance(e0) / dt, turn / dt, dt);
        }
        self.last_view = Some((view.eye, forward));
    }

    /// The wind this moment (units a second along x and z, before each kind's share): a direction of the zone's own,
    /// veering slowly, gusting slowly.
    fn wind(&self) -> [f32; 2] {
        let t = self.clock;
        let base = f64::from(self.zone.unwrap_or(0)) * 2.399_963;
        let a = base + WIND_VEER * (t * std::f64::consts::TAU / WIND_VEER_SECS).sin();
        let g = 1.0 + WIND_GUST * (t * std::f64::consts::TAU / WIND_GUST_SECS).sin();
        [(a.cos() * g) as f32, (a.sin() * g) as f32]
    }

    /// Whether any kind shows now (outdoors or not).
    pub fn shows(&self) -> bool {
        self.kinds.iter().any(|k| k.density > 0.0)
    }

    /// The kinds (all) showing in full, the wind still: zone-shot's frames (FFXI_WEATHER_PARTICLES).
    pub fn full(kind: usize, heavy: f32, clock: f64) -> Self {
        let mut a = Self { clock, light: [1.0; 3], outdoors: 1.0, ..Default::default() };
        a.kinds[kind] = KindState {
            density: LOOKS[kind].light_share + (1.0 - LOOKS[kind].light_share) * heavy,
            heavy,
            drift: DVec3::ZERO,
        };
        a
    }
}

/// The camera's motion after a frame `dt` seconds on (`prev` lately, `speed` and `turn` this frame's, capped):
/// followed with MOTION_RISE going up and MOTION_FALL coming down.
fn motion_after(prev: [f32; 2], speed: f32, turn: f32, dt: f32) -> [f32; 2] {
    let follow = |p: f32, x: f32, cap: f32| {
        let x = if x.is_finite() { x.min(cap) } else { cap };
        let tau = if x > p { MOTION_RISE } else { MOTION_FALL };
        p + (x - p) * (1.0 - (-dt / tau).exp())
    };
    [follow(prev[0], speed, MOTION_MAX[0]), follow(prev[1], turn, MOTION_MAX[1])]
}

/// Kind `k`'s velocity this moment at `heavy` in `wind` (units a second; y down).
fn velocity(k: usize, heavy: f32, wind: [f32; 2]) -> Vec3 {
    let l = &LOOKS[k];
    let mix = |p: [f32; 2]| p[0] + (p[1] - p[0]) * heavy;
    let w = mix(l.wind);
    Vec3::new(wind[0] * w, mix(l.fall), wind[1] * w)
}

/// The uniform's floats: the frame's part, then each kind's.
const HEAD: usize = 16 + 4 * 6;
const PER_KIND: usize = 4 * 7;
pub const UNIFORM_FLOATS: usize = HEAD + PER_KIND * KINDS;

/// The pass's uniform and each kind's instance count for `frame` drawn at `size` (pixels), or None when there is
/// nothing to draw: no kind showing, or indoors (no sun or moon in the frame, eased: Air::outdoors).
pub fn uniform(frame: &Frame, size: [u32; 2], air: &Air) -> Option<([f32; UNIFORM_FLOATS], [u32; KINDS])> {
    if !air.shows() || air.outdoors <= 0.0 {
        return None;
    }
    let vp = frame.view_proj;
    let inv = vp.inverse();
    let eye = frame.eye;
    // The camera's axes from the frame's own view: right, up (screen up) and forward, in world units.
    let at = |x: f32, y: f32| inv.project_point3(Vec3::new(x, y, 0.5));
    let centre = at(0.0, 0.0);
    let fwd = (centre - eye).try_normalize().unwrap_or(Vec3::Z);
    let right = (at(1.0, 0.0) - centre).try_normalize().unwrap_or(Vec3::X);
    let up = (at(0.0, 1.0) - centre).try_normalize().unwrap_or(Vec3::NEG_Y);
    // Pixels a unit across at one unit ahead: one unit up at ten ahead, projected.
    let p = eye + fwd * 10.0;
    let dy = (vp.project_point3(p + up).y - vp.project_point3(p).y).abs();
    let focal = dy * 10.0 * size[1] as f32 * 0.5;
    let (fog_start, fog_end) = frame.fog.map_or((1.0e5, 2.0e5), |f| (f.start, f.end));
    let mut u = [0.0f32; UNIFORM_FLOATS];
    u[..16].copy_from_slice(&vp.to_cols_array());
    u[16..20].copy_from_slice(&[eye.x, eye.y, eye.z, focal]);
    u[20..24].copy_from_slice(&[size[0] as f32, size[1] as f32, air.motion[0], air.motion[1]]);
    u[24..28].copy_from_slice(&[right.x, right.y, right.z, fog_start]);
    u[28..32].copy_from_slice(&[up.x, up.y, up.z, fog_end]);
    u[32..36].copy_from_slice(&[fwd.x, fwd.y, fwd.z, air.outdoors]);
    let aim = if air.aim == Vec3::ZERO { fwd } else { air.aim };
    u[36..40].copy_from_slice(&[aim.x, aim.y, aim.z, 0.0]);
    let wind = air.wind();
    let mut counts = [0u32; KINDS];
    for (k, s) in air.kinds.iter().enumerate() {
        let l = &LOOKS[k];
        let o = HEAD + k * PER_KIND;
        let side = 2.0 * f64::from(l.radius);
        // Where the box starts this frame: the drift less the box's centre ahead of the eye, wrapped (in f64: the eye
        // can be far out).
        let centre = (eye + aim * (SHIFT * l.radius)).as_dvec3();
        let base = (s.drift - centre).rem_euclid(DVec3::splat(side));
        let cycles = (air.clock / f64::from(l.life)).rem_euclid(1024.0);
        u[o..o + 4].copy_from_slice(&[base.x as f32, base.y as f32, base.z as f32, cycles as f32]);
        let v = velocity(k, s.heavy, wind);
        u[o + 4..o + 8].copy_from_slice(&[v.x, v.y, v.z, s.density]);
        let lerp = |a: [f32; 3], b: [f32; 3]| {
            let light = |i: usize| air.light[i] + (1.0 - air.light[i]) * l.glow;
            [0, 1, 2].map(|i| (a[i] + (b[i] - a[i]) * s.heavy) * light(i))
        };
        let c = lerp(l.colour[0], l.colour[1]);
        u[o + 8..o + 12].copy_from_slice(&[c[0], c[1], c[2], l.cover]);
        let c2 = lerp(l.spread[0], l.spread[1]);
        u[o + 12..o + 16].copy_from_slice(&[c2[0], c2[1], c2[2], l.glow]);
        u[o + 16..o + 20].copy_from_slice(&[l.size, l.life, l.fade, l.radius]);
        u[o + 20..o + 24].copy_from_slice(&[l.wobble, l.wobble_rate, l.streaks, l.streak_len]);
        let lit = air.light.iter().fold(0.0f32, |a, b| a.max(*b));
        u[o + 24..o + 28].copy_from_slice(&[l.count as f32, l.spin, lit, SHIFT * l.radius]);
        if s.density > 0.0 {
            let n = (s.density * (1.0 + BAND)).min(1.0) * l.count as f32;
            counts[k] = (n.ceil() as u32).min(l.count).min(SLOT);
        }
    }
    Some((u, counts))
}

/// The light the lit kinds take from the zone's: its ambient and half its sun or moon, a little brighter than
/// retail's actors (the particles are small), never quite black.
pub fn light_of(l: &crate::dat::weather::Lighting) -> [f32; 3] {
    let c = (l.ambient + l.diffuse * 0.5) * 1.4;
    c.clamp(Vec3::splat(0.12), Vec3::ONE).to_array()
}

const WGSL: &str = r#"
struct Kind {
    // xyz: where the kind's box starts this frame (its drift less the box's centre, wrapped); w: its life cycles run
    // (mod 1024).
    base: vec4<f32>,
    // xyz: its velocity (units a second); w: how many of the most show, 0..1.
    vel: vec4<f32>,
    // rgb: its colour as lit; a: how much its middle covers.
    colour: vec4<f32>,
    // rgb: the other end of its colours; a: 1 gives its own light.
    colour2: vec4<f32>,
    // x: size (units across), y: life (seconds), z: fade in and out (seconds), w: half the box's side (units).
    shape: vec4<f32>,
    // x: sway (units), y: sway rate (radians a second), z: the share drawn as streaks, w: their length (units).
    sway: vec4<f32>,
    // x: the most drawn; y: turns a second (a leaf), 0 round; z: the zone's light (a streak's brightness); w: how far
    // ahead of the eye the box is centred (units).
    extra: vec4<f32>,
};
struct U {
    view_proj: mat4x4<f32>,
    // xyz: the eye; w: pixels a unit across at one unit ahead.
    eye: vec4<f32>,
    // xy: the target's size; z: the camera's speed (units a second), w: its turning (radians a second).
    screen: vec4<f32>,
    // xyz: the camera's right; w: retail's fog start (view depth).
    right: vec4<f32>,
    // xyz: the camera's up; w: retail's fog end.
    up: vec4<f32>,
    // xyz: the camera's forward; w: how much is outdoors, 0..1.
    fwd: vec4<f32>,
    // xyz: the way the boxes' centres lie from the eye (the forward, eased).
    aim: vec4<f32>,
    kinds: array<Kind, 6>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var depth: texture_2d<f32>;

const SLOT: u32 = 16384u;
const BAND: f32 = 0.3;
// The least a particle is drawn across (pixels).
const MIN_PX: f32 = 2.5;
// Closer than NEAR.x it is gone, from NEAR.y it is whole (units).
const NEAR: vec2<f32> = vec2<f32>(0.6, 1.8);
// Sweeping across the screen faster than SWEEP.x it starts to fade, by SWEEP.y it is gone (radians a second).
const SWEEP: vec2<f32> = vec2<f32>(0.5, 1.5);
// A wind streak's cover against a particle's.
const STREAK_COVER: f32 = 0.22;

fn hash(x: u32) -> u32 {
    var h = x * 0x8da6b343u;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return h ^ (h >> 15u);
}

fn unit(h: u32) -> f32 {
    return f32(h & 0xffffu) / 65535.0;
}

struct VOut {
    @builtin(position) pos: vec4<f32>,
    // The corner, -1..1 each way.
    @location(0) q: vec2<f32>,
    // rgb: colour x cover; a: cover over what is behind (0 for light added).
    @location(1) @interpolate(flat) col: vec4<f32>,
    // 0 round, 1 streak, 2 leaf.
    @location(2) @interpolate(flat) shape: u32,
};

@vertex fn vs_air(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    var o: VOut;
    o.pos = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    o.q = vec2<f32>(0.0);
    o.col = vec4<f32>(0.0);
    o.shape = 0u;
    let k = ii / SLOT;
    let i = ii % SLOT;
    let kd = u.kinds[k];
    let most = kd.extra.x;
    let band = BAND * most;
    // Particle i shows once the density passes it, coming in over the band.
    let dens = clamp((kd.vel.w * (most + band) - f32(i)) / band, 0.0, 1.0);
    if (dens <= 0.0) { return o; }
    let seed = hash(i * 7u + k * 0x9e3779b9u);
    let life = kd.shape.y;
    let phase = kd.base.w + unit(seed);
    let cycle = u32(floor(phase)) & 1023u;
    let age = fract(phase) * life;
    // A new place each life.
    let h1 = hash(seed ^ (cycle * 0x85ebca6bu));
    let h2 = hash(h1 + 0x68e31da4u);
    let h3 = hash(h2 + 0xb5297a4du);
    let r = kd.shape.w;
    let start = (vec3<f32>(unit(h1), unit(h1 >> 16u), unit(h2)) * 2.0 - 1.0) * r;
    // Its own way: a little faster or slower than the rest, and a slow sway.
    let own = 0.4 * (unit(h2 >> 16u) - 0.5);
    let w = kd.sway.y * (0.7 + 0.6 * unit(h3));
    let ph = 6.2831853 * vec3<f32>(unit(h3 >> 16u), unit(h1 ^ h3), unit(h2 ^ h3));
    let sway =
        kd.sway.x * vec3<f32>(sin(w * age + ph.x), 0.35 * sin(1.37 * w * age + ph.y), cos(0.83 * w * age + ph.z));
    let p = start + kd.base.xyz + kd.vel.xyz * own * age + sway;
    // Wrapped into the box around its centre ahead of the eye; `off` from the eye.
    let in_box = p - 2.0 * r * floor((p + r) / (2.0 * r));
    let off = in_box + u.aim.xyz * kd.extra.w;
    let dist = length(off);
    let ahead = dot(off, u.fwd.xyz);
    if (ahead < 0.05) { return o; }
    // Faded toward the camera's plane rather than cut there (a streak's quad reaches past its middle).
    var a = smoothstep(0.05, 0.6, ahead) * u.fwd.w;
    // Faded: in and out over its life, well inside the box's faces, close to the camera, in retail's fog, and while
    // it sweeps across the screen fast.
    let fade = min(kd.shape.z, life * 0.5);
    a *= dens * smoothstep(0.0, fade, age) * smoothstep(0.0, fade, life - age);
    a *= 1.0 - smoothstep(0.5 * r, 0.95 * r, length(in_box));
    a *= smoothstep(NEAR.x, NEAR.y, dist);
    a *= clamp((u.up.w - ahead) / max(u.up.w - u.right.w, 1e-3), 0.0, 1.0);
    let sweep = u.screen.w + (u.screen.z + length(kd.vel.xyz)) / max(dist, 0.5);
    a *= 1.0 - smoothstep(SWEEP.x, SWEEP.y, sweep);
    if (a <= 0.0) { return o; }
    let streak = unit(h3 ^ 0x51ed270bu) < kd.sway.z;
    var half_w = 0.5 * kd.shape.x;
    var half_l = half_w;
    var cover = kd.colour.a;
    // Never under MIN_PX across: a smaller one is drawn that wide, its cover spread thinner.
    let px = 2.0 * half_w * u.eye.w / ahead;
    if (px < MIN_PX) {
        let g = MIN_PX / px;
        half_w *= g;
        half_l *= g;
        a /= g * g;
    }
    var ax = u.right.xyz;
    var ay = u.up.xyz;
    var shape = 0u;
    let speed = length(kd.vel.xyz);
    if (streak && speed <= 1e-3) { return o; }
    if (streak) {
        // Long and thin along the wind, its face to the camera.
        let along = kd.vel.xyz / speed;
        // Fading out as the wind lines up with the eye's ray (it would shrink to a dot), never turning round.
        let side = cross(along, off / max(dist, 1e-3));
        let side_len = length(side);
        a *= smoothstep(0.1, 0.35, side_len);
        if (a <= 0.0) { return o; }
        ax = along;
        ay = side / side_len;
        half_l = max(half_l, 0.5 * kd.sway.w);
        cover *= STREAK_COVER;
        shape = 1u;
    } else if (kd.extra.y > 0.0) {
        // A leaf: an oval turning slowly as it tumbles.
        let turn = 6.2831853 * kd.extra.y * (0.6 + 0.8 * unit(h1 ^ 0x2545f491u)) * age + ph.x;
        let c = cos(turn);
        let s = sin(turn);
        let rx = ax * c + ay * s;
        let ry = ay * c - ax * s;
        ax = rx;
        ay = ry;
        shape = 2u;
    }
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let corner = corners[vi % 6u];
    let world = u.eye.xyz + off + ax * (corner.x * half_l) + ay * (corner.y * half_w);
    var rgb = mix(kd.colour.rgb, kd.colour2.rgb, unit(h2 ^ 0x27d4eb2fu));
    if (shape == 1u) {
        rgb = vec3<f32>(0.92 * kd.extra.z);
    }
    let c = min(cover * a, 1.0);
    o.pos = u.view_proj * vec4<f32>(world, 1.0);
    o.q = corner;
    o.col = vec4<f32>(rgb * c, c * (1.0 - kd.colour2.a));
    o.shape = shape;
    return o;
}

@fragment fn fs_air(i: VOut) -> @location(0) vec4<f32> {
    // Behind the scenery: hidden.
    let scene = textureLoad(depth, vec2<i32>(i.pos.xy), 0).x;
    if (i.pos.z >= scene) { discard; }
    var q = i.q;
    if (i.shape == 2u) { q.y = q.y / 0.55; }
    var m: f32;
    if (i.shape == 1u) {
        // Soft along its length, thin across.
        m = (1.0 - q.x * q.x) * (1.0 - q.y * q.y);
    } else {
        let d = dot(q, q);
        if (d >= 1.0) { discard; }
        m = (1.0 - d) * (1.0 - d);
    }
    return i.col * m;
}
"#;

pub struct WeatherFx {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    group: super::BindCache<wgpu::TextureView>,
}

impl WeatherFx {
    /// `scene`: the scene target's format.
    pub fn new(gpu: &Gpu, scene: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("weather particles"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("weather particles"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("weather particles"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        // Premultiplied over what is there (a glowing kind adds its light with no cover); the scene's alpha kept.
        let blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: super::scenefx::ADD.alpha,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("weather particles"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_air"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_air"),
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
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("weather particles"),
            size: (UNIFORM_FLOATS * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { layout, pipeline, uniform, group: Default::default() }
    }

    /// The particles over `scene` (`size` pixels) by its `depth`, when any show.
    pub fn draw(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        size: [u32; 2],
        frame: &Frame,
        air: &Air,
    ) {
        let Some((u, counts)) = uniform(frame, size, air) else { return };
        super::Put::put(&gpu.queue, &self.uniform, 0, bytemuck::cast_slice(&u));
        let g = self.group.get(depth.clone(), || {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("weather particles"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                ],
            })
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("weather particles"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: scene,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &g, &[]);
        for (k, n) in counts.iter().enumerate() {
            if *n > 0 {
                let first = k as u32 * SLOT;
                pass.draw(0..6, first..first + n);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weathers_bring_their_kinds() {
        let tag = |t: &str| crate::dat::weather::WEATHER_TAGS.iter().position(|x| *x == t).unwrap() as u16;
        for (t, k, h) in [
            ("dryw", 0, 0.0),
            ("heat", 0, 1.0),
            ("dust", 1, 0.0),
            ("sand", 1, 1.0),
            ("wind", 2, 0.0),
            ("stom", 2, 1.0),
            ("snow", 3, 0.0),
            ("bliz", 3, 1.0),
            ("aura", 4, 0.0),
            ("ligt", 4, 1.0),
            ("fogd", 5, 0.0),
            ("dark", 5, 1.0),
        ] {
            assert_eq!(kind_of(tag(t)), Some((k, h)), "{t}");
        }
        for t in ["fine", "suny", "clod", "mist", "rain", "squl", "thdr", "bolt"] {
            assert_eq!(kind_of(tag(t)), None, "{t}");
        }
        assert!(LOOKS.iter().all(|l| l.count <= SLOT));
    }

    const STRONG: Want = Want { strength: 2, kinds: ALL };

    fn snow(heavy: bool) -> &'static str {
        if heavy { "bliz" } else { "snow" }
    }

    const OUT: View = View { eye: Vec3::ZERO, forward: Vec3::Z, outdoors: true };

    #[test]
    fn everything_eases() {
        let mut a = Air::default();
        // A new zone in snow: none at first, all there after EASE_SECS.
        a.step(snow(false), Some(100), STRONG, 1.0 / 60.0, OUT);
        assert!(a.kinds[3].density < 0.01 && a.outdoors < 0.01, "{:?}", a.kinds[3]);
        for _ in 0..40 {
            a.step(snow(false), Some(100), STRONG, 0.5, OUT);
        }
        assert_eq!((a.kinds[3].density, a.outdoors), (LOOKS[3].light_share, 1.0));
        // The blizzard comes in over EASE_SECS.
        a.step(snow(true), Some(100), STRONG, 0.5, OUT);
        assert!((a.kinds[3].heavy - 0.05).abs() < 1e-5 && a.kinds[3].density < 0.51, "{:?}", a.kinds[3]);
        for _ in 0..40 {
            a.step(snow(true), Some(100), STRONG, 0.5, OUT);
        }
        assert_eq!((a.kinds[3].density, a.kinds[3].heavy), (1.0, 1.0));
        // Indoors: the particles go over OUTDOORS_SECS, the snow kept for when we step out.
        a.step(snow(true), Some(100), STRONG, 0.5, View { outdoors: false, ..OUT });
        assert!((a.outdoors - (1.0 - 0.5 / OUTDOORS_SECS)).abs() < 1e-5);
        // Fine weather: they go over EASE_SECS, the heavy kept as they fade.
        a.step("fine", Some(100), STRONG, 0.5, OUT);
        assert!(a.kinds[3].density > 0.9 && a.kinds[3].heavy == 1.0);
        for _ in 0..30 {
            a.step("fine", Some(100), STRONG, 0.5, OUT);
        }
        assert!(!a.shows());
        // A kind turned off, or the setting, eases out the same way.
        for _ in 0..40 {
            a.step(snow(false), Some(101), Want { strength: 1, kinds: ALL }, 0.5, OUT);
        }
        assert!((a.kinds[3].density - 0.4 * LOOKS[3].light_share).abs() < 1e-6);
        a.step(snow(false), Some(101), Want { strength: 1, kinds: ALL & !(1 << 3) }, 0.5, OUT);
        assert!(a.shows() && a.kinds[3].density < 0.4 * LOOKS[3].light_share);
        a.step(snow(false), Some(101), Want { strength: 0, kinds: ALL }, 20.0 * EASE_SECS, OUT);
        assert!(a.shows(), "dt is capped: no jump");
        // Retail's second tag table names the same weathers.
        assert_eq!(kind_of_tag("sno1"), Some((3, 0.0)));
    }

    /// A one-frame jolt of the camera barely moves the motion; a turn held brings it up over a few tenths.
    #[test]
    fn motion_rises_slowly() {
        let m = motion_after([0.0; 2], 30.0, 6.0, 1.0 / 60.0);
        assert!(m[0] < 2.0 && m[1] < 0.35, "{m:?}");
        let mut m = [0.0; 2];
        for _ in 0..18 {
            m = motion_after(m, 0.0, 2.0, 1.0 / 60.0);
        }
        assert!(m[1] > 1.0 && m[1] < 1.5, "{m:?}");
        assert_eq!(motion_after([0.0; 2], f32::NAN, f32::INFINITY, 0.01)[1], 6.0 * (1.0 - (-0.01f32 / 0.3).exp()));
    }

    #[test]
    fn drift_wraps_and_stays_small() {
        let mut a = Air::default();
        for _ in 0..100_000 {
            a.step(snow(true), Some(5), STRONG, 0.05, OUT);
        }
        let side = 2.0 * f64::from(LOOKS[3].radius);
        let d = a.kinds[3].drift;
        assert!(d.min_element() >= 0.0 && d.max_element() < side, "{d:?}");
    }

    fn frame(eye: Vec3, target: Vec3) -> Frame {
        let c = crate::render::Camera { jitter: glam::Vec2::ZERO, eye, target, up: Vec3::NEG_Y, fov_y: 0.8 };
        Frame {
            view_proj: c.view_proj(16.0 / 9.0),
            eye,
            target,
            fog: None,
            sun: Some(super::super::scenefx::SunFrame { dir: [0.0, 1.0, 0.0], color: [1.0; 3], moon: false }),
            shade: 0.0,
        }
    }

    #[test]
    fn nothing_indoors_or_without_weather() {
        let f = frame(Vec3::ZERO, Vec3::Z);
        assert!(uniform(&f, [64, 36], &Air::default()).is_none());
        let a = Air::full(3, 1.0, 1.0);
        assert!(uniform(&f, [64, 36], &Air { outdoors: 0.0, ..a }).is_none());
        let (u, n) = uniform(&f, [64, 36], &a).unwrap();
        assert_eq!(n, [0, 0, 0, LOOKS[3].count, 0, 0]);
        // Pixels a unit across one unit ahead: 18 / tan(0.4).
        assert!((u[19] - 18.0 / 0.4f32.tan()).abs() < 0.05, "{}", u[19]);
        // The far eye's wrap is done in f64: the box's start stays inside the box.
        let far = frame(Vec3::new(30_000.123, -50.0, -12_345.678), Vec3::new(30_000.0, -50.0, 0.0));
        let (u, _) = uniform(&far, [64, 36], &a).unwrap();
        let o = HEAD + 3 * PER_KIND;
        let side = 2.0 * LOOKS[3].radius;
        assert!(u[o..o + 3].iter().all(|x| (0.0..side).contains(x)), "{:?}", &u[o..o + 3]);
    }

    /// WCAG 2.3.1's general flash counted on one pixel's light over time (relative luminance, linear): a change
    /// counts once the light has moved 0.1 from its last extreme the other way while the darker is under 0.8 (as
    /// render/reflect.rs counts the water's). Returns the changes.
    fn changes(light: &[f32]) -> u32 {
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

    /// The count catches a strobe: 5 flashes a second of a white dot over grey, none for a slow fade.
    #[test]
    fn counts_a_strobe() {
        let fps = 75;
        let strobe: Vec<f32> =
            (0..fps * 2).map(|f| if (f * 10 / fps) % 2 == 0 { luminance([0.9; 3]) } else { 0.2 }).collect();
        assert_eq!(changes(&strobe), 19);
        let fade: Vec<f32> = (0..fps * 2).map(|f| (f as f32 / (fps * 2) as f32).powf(2.2)).collect();
        assert_eq!(changes(&fade), 1);
    }

    fn luminance(c: [f32; 3]) -> f32 {
        let l = |x: f32| x.clamp(0.0, 1.0).powf(2.2);
        0.2126 * l(c[0]) + 0.7152 * l(c[1]) + 0.0722 * l(c[2])
    }

    /// No pixel flashes (photosensitive epilepsy): the pass's own frames on the GPU, 75 a second for 6 seconds, for
    /// every kind light and heavy at Strong in full daylight, the camera standing, running (6 units a second), and
    /// turning (1.6 and 3 radians a second). Each frame is drawn over black and over white, which gives it over any
    /// grey; each pixel is counted over dark, middling and bright grey as WCAG 2.3.1's general flash: at most one a
    /// second on average and at most three in any second.
    #[test]
    fn no_pixel_flashes() {
        let Ok(gpu) = Gpu::headless() else { return };
        let fx = WeatherFx::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        let size = [160u32, 90];
        let (fps, secs) = (75usize, 6usize);
        let frames = fps * secs;
        // Depth: all sky (nothing hides the particles).
        let dt = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            dt.as_image_copy(),
            bytemuck::cast_slice(&vec![1.0f32; (size[0] * size[1]) as usize]),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * 4), rows_per_image: Some(size[1]) },
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
        let depth = dt.create_view(&Default::default());
        let (black, black_view) = super::super::scenefx::test_util::filled(&gpu, size, |_, _| [0, 0, 0, 255]);
        let (white, white_view) = super::super::scenefx::test_util::filled(&gpu, size, |_, _| [255, 255, 255, 255]);
        let row = (size[0] * 4).div_ceil(256) * 256;
        let frame_bytes = u64::from(row * size[1]);
        let pixels = (size[0] * size[1]) as usize;
        // (speed, turn): standing, running, turning.
        let cams = [(0.0f32, 0.0f32), (6.0, 0.0), (0.0, 1.6), (0.0, 3.0)];
        let mut drawn_any = false;
        for kind in 0..KINDS {
            for heavy in [0.0f32, 1.0] {
                for (speed, turn) in cams {
                    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                        label: None,
                        size: frame_bytes * 2 * frames as u64,
                        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                        mapped_at_creation: false,
                    });
                    let number = [4u16, 8, 10, 12, 16, 18][kind] + heavy as u16;
                    assert_eq!(kind_of(number), Some((kind, heavy)));
                    let mut air = Air { light: [1.0; 3], ..Default::default() };
                    let cam_at = |t: f32| {
                        let eye = Vec3::new(0.0, -1.6, speed * t);
                        let a = turn * t;
                        (eye, eye + Vec3::new(a.sin(), 0.15, a.cos()))
                    };
                    // In the weather a while first (it eases in), the camera still.
                    let tag = crate::dat::weather::weather_tag(number);
                    let (eye, target) = cam_at(0.0);
                    for _ in 0..(EASE_SECS * 1.5) as usize * fps {
                        let view = View { eye, forward: target - eye, outdoors: true };
                        air.step(tag, Some(100), STRONG, 1.0 / fps as f32, view);
                    }
                    for f in 0..frames {
                        let t = f as f32 / fps as f32;
                        let (eye, target) = cam_at(t);
                        let view = View { eye, forward: target - eye, outdoors: true };
                        air.step(tag, Some(100), STRONG, 1.0 / fps as f32, view);
                        let fr = frame(eye, target);
                        let mut enc = gpu.device.create_command_encoder(&Default::default());
                        for (k, (tex, view)) in [(&black, &black_view), (&white, &white_view)].into_iter().enumerate() {
                            let v = if k == 0 { 0u8 } else { 255 };
                            // Reset the target, then the particles over it.
                            gpu.queue.write_texture(
                                tex.as_image_copy(),
                                &vec![v; (size[0] * size[1] * 4) as usize],
                                wgpu::TexelCopyBufferLayout {
                                    offset: 0,
                                    bytes_per_row: Some(size[0] * 4),
                                    rows_per_image: Some(size[1]),
                                },
                                wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                            );
                            fx.draw(&gpu, &mut enc, view, &depth, size, &fr, &air);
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
                            // Each target's write and draw go in order.
                            gpu.queue.submit([std::mem::replace(
                                &mut enc,
                                gpu.device.create_command_encoder(&Default::default()),
                            )
                            .finish()]);
                        }
                    }
                    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                    gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
                    let d = buf.slice(..).get_mapped_range().unwrap();
                    let at = |f: usize, k: usize, p: usize| -> [f32; 3] {
                        let (x, y) = (p % size[0] as usize, p / size[0] as usize);
                        let o = frame_bytes as usize * (2 * f + k) + y * row as usize + x * 4;
                        [0, 1, 2].map(|c| f32::from(d[o + c]) / 255.0)
                    };
                    let mut worst = (0.0f32, 0u32, 0.0f32, 0usize);
                    for p in 0..pixels {
                        // Over black: what the particles add; over white less that: what of the scene they leave.
                        let mut add = Vec::with_capacity(frames);
                        let mut keep = Vec::with_capacity(frames);
                        for f in 0..frames {
                            let (b, w) = (at(f, 0, p), at(f, 1, p));
                            drawn_any |= b.iter().any(|x| *x > 0.0);
                            add.push(b);
                            keep.push([0, 1, 2].map(|c| w[c] - b[c]));
                        }
                        for grey in [0.15f32, 0.5, 0.85] {
                            let light: Vec<f32> = (0..frames)
                                .map(|f| luminance([0, 1, 2].map(|c| grey * keep[f][c] + add[f][c])))
                                .collect();
                            let total = changes(&light);
                            let mut most = 0;
                            for s in 0..secs {
                                most = most.max(changes(&light[s * fps..((s + 1) * fps + 1).min(frames)]));
                            }
                            let rate = total as f32 / 2.0 / secs as f32;
                            if rate > worst.0 || most > worst.1 {
                                worst = (rate.max(worst.0), most.max(worst.1), grey, p);
                            }
                        }
                    }
                    if std::env::var_os("FFXI_FLASH_REPORT").is_some() {
                        eprintln!(
                            "{} heavy {heavy}, moving {speed}, turning {turn}: {} a second, {} changes in one second",
                            LOOKS[kind].name, worst.0, worst.1
                        );
                    }
                    assert!(
                        worst.0 <= 1.0 && worst.1 <= 6,
                        "{} heavy {heavy}: {} flashes a second, {} changes in one second (grey {}, pixel {}), \
                         moving {speed}, turning {turn}",
                        LOOKS[kind].name,
                        worst.0,
                        worst.1,
                        worst.2,
                        worst.3
                    );
                }
            }
        }
        assert!(drawn_any, "the particles show");
    }
}
