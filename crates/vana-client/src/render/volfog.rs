//! Volumetric fog (ours, not retail; Enhanced Graphics > Volumetric Fog, config `volumetric_fog`): light in the air.
//! Two things, one full-size pass after the height fog and before the light shafts:
//!
//! - Lamp halos: the air round each lamp glows in the lamp's colour (the zone's lamp glows, meshes textured
//!   "light...", and its data lights, kind 0x47 elements). Each halo is the closed-form in-scattering of an
//!   inverse-square light along the eye ray, cut where the scene's depth ends (a halo is never drawn through a wall in
//!   front of it) and windowed to nothing at its reach: no marching. Only the NEAREST lamps to the eye count, so a
//!   pixel's cost is bounded whatever the zone holds. Strong at night, faint by day; thicker in mist and rain.
//! - Drifting ground mist: a short march through a low layer a yalm above our character's feet (followed slowly),
//!   its density from a small tiling noise volume that drifts slowly on a wind of the zone's own. Thicker in fog
//!   weather and rain. Lit by the zone's fog colour this frame and, looking toward it, the sun or moon (the height
//!   fog's forward-scattering lobe).
//!
//! Retail's fog is left exactly as it is; with the setting off there is no pass, no texture and no pipeline.
//!
//! Photosensitivity: nothing here flashes. A halo's brightness is eased on the CPU over HALO_SECS, so a flickering or
//! pulsing light (and the once-a-second scan that reads them) can never make its halo flash; lamps coming into or
//! leaving the nearest set fade in and out, and fade with distance before they leave it. The weather's thickness eases
//! over WEATHER_SECS, the setting over SETTING_SECS, and the mist drifts at walking pace's tenth. The march's dither is
//! fixed to the pixel (never animated), so it does not shimmer. `tests::no_pixel_flashes` counts WCAG 2.3.1 flashes
//! per pixel on the pass's own GPU frames.

use super::Gpu;
use super::scenefx::{Frame, pipeline};
use glam::{DVec3, Vec3};

/// Halos drawn at most, and the lamps nearest the eye that are aimed at (the rest are fading out).
pub const MAX_HALOS: usize = 32;
pub const NEAREST: usize = 24;
/// Lamps farther than this from the eye have no halo; from FADE_FROM of it they fade out with distance.
pub const REACH: f32 = 48.0;
const FADE_FROM: f32 = 0.65;
/// Seconds a halo's brightness takes to follow its lamp (time constant), so it never flickers.
pub const HALO_SECS: f32 = 1.5;
/// Seconds the mist takes to follow a change of weather, and the setting to fade in or out.
pub const WEATHER_SECS: f32 = 20.0;
pub const SETTING_SECS: f32 = 1.5;
/// The camera's turning (radians a second) as the halos take it: followed rising over TURN_RISE seconds and falling
/// over TURN_FALL, so a one-frame snap barely counts. From SWEEP[0] the halos fade, by SWEEP[1] they are gone: a halo
/// swept across the screen fast would pass over a pixel more than once a second.
const TURN_RISE: f32 = 0.3;
const TURN_FALL: f32 = 0.5;
const SWEEP: [f32; 2] = [0.4, 1.1];
/// A halo leaving the nearest set (or dimming) falls at least this much a second (faster while many are fading out),
/// so it is gone within seconds and the halos drawn stay within MAX_HALOS.
const FALL_RATE: f32 = 0.6;
/// The mist's reference height: this far above our character's feet (yalms), followed over REF_SECS (time constant).
const REF_ABOVE: f32 = 1.0;
const REF_SECS: f32 = 0.5;
/// Two lamps (or a glow and a data light) closer than this are one halo.
const MERGE: f32 = 1.5;

/// The march's steps through the mist.
const STEPS: u32 = 12;
/// The noise volume's side (texels) and the yalms a texel spans across and up.
const NOISE: u32 = 32;
const TEXEL: [f32; 2] = [1.0, 0.5];
/// The mist's drift (yalms a second): along the zone's wind, and up through the noise (so the patches change shape as
/// they go).
const DRIFT: [f32; 2] = [0.4, 0.08];

/// (mist density a yalm at the layer's heart, the layer's height above the reference in yalms, the air's own glow
/// round a lamp, how far the mist reaches from the eye in yalms) at Subtle (1) and Strong (2).
pub fn params(strength: u32) -> [f32; 4] {
    match strength {
        0 => [0.0, 2.0, 0.0, 60.0],
        1 => [0.022, 2.0, 0.06, 60.0],
        _ => [0.045, 3.0, 0.11, 70.0],
    }
}

/// The params at an eased `level` (0 off .. 2 Strong), between the levels.
pub fn params_at(level: f32) -> [f32; 4] {
    let l = level.clamp(0.0, 2.0);
    let (a, b, t) = if l <= 1.0 { (params(0), params(1), l) } else { (params(1), params(2), l - 1.0) };
    [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// How much thicker the weather `tag` makes the mist (the halos take half of it): fog, rain, a storm.
pub fn thickness(tag: &str) -> f32 {
    match tag.get(..3).unwrap_or("") {
        "mis" => 3.0,
        "rai" | "squ" => 1.8,
        "bol" => 2.0,
        "thd" | "clo" => 1.25,
        _ => 1.0,
    }
}

/// A light a halo may glow round: where, its colour (gamma space, brightest channel 1), how bright (1 a plain lamp),
/// and its light's range (0: a glow's own, no data light).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub pos: Vec3,
    pub colour: [f32; 3],
    pub power: f32,
    pub range: f32,
}

impl Source {
    /// From a colour (BGRA, 0x80 = 1.0) at `power`.
    pub fn of(pos: Vec3, bgra: u32, power: f32, range: f32) -> Self {
        let [b, g, r, _] = bgra.to_le_bytes().map(|c| c as f32 / 128.0);
        let m = r.max(g).max(b);
        let colour = if m > 1e-3 { [r / m, g / m, b / m] } else { [1.0; 3] };
        Self { pos, colour, power: power.clamp(0.0, 2.0), range }
    }

    /// How far its halo reaches (yalms).
    pub fn reach(&self) -> f32 {
        if self.range > 0.0 { (self.range * 0.8).clamp(3.0, 7.0) } else { 5.0 }
    }
}

/// The sources merged: those within MERGE of an earlier one fold into it (the brighter one's colour and power).
/// Linear: each looks only at the merged ones in its own and the neighbouring cells of a MERGE grid.
pub fn merged(sources: impl IntoIterator<Item = Source>) -> Vec<Source> {
    let mut out: Vec<Source> = Vec::new();
    let mut grid: std::collections::HashMap<[i32; 3], Vec<usize>> = std::collections::HashMap::new();
    let cell = |p: Vec3| (p / MERGE).floor().as_ivec3().to_array();
    for s in sources {
        let c = cell(s.pos);
        let mut hit = None;
        'find: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for &i in grid.get(&[c[0] + dx, c[1] + dy, c[2] + dz]).into_iter().flatten() {
                        if out[i].pos.distance(s.pos) < MERGE {
                            hit = Some(i);
                            break 'find;
                        }
                    }
                }
            }
        }
        match hit {
            Some(i) => {
                let o = &mut out[i];
                if s.power > o.power {
                    *o = Source { pos: o.pos, range: o.range.max(s.range), ..s };
                } else {
                    o.range = o.range.max(s.range);
                }
            }
            None => {
                grid.entry(c).or_default().push(out.len());
                out.push(s);
            }
        }
    }
    out
}

/// One halo's state: its lamp, and how bright it shows now (eased toward its aim).
#[derive(Clone, Copy, Debug, PartialEq)]
struct HaloState {
    src: Source,
    now: f32,
    aim: f32,
}

/// The volume's state, followed every world frame while the setting is on or fading out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Volume {
    /// Seconds run (the mist's drift).
    pub clock: f64,
    pub zone: Option<u16>,
    /// The weather's thickness (thickness()), eased.
    pub thick: f32,
    /// The setting, eased: 0 off .. 2 Strong.
    pub level: f32,
    /// The mist's reference height (world y, down): REF_ABOVE over our character's feet, eased; None: the camera
    /// target's (zone-shot).
    pub reference: Option<f32>,
    /// The camera's turning (radians a second, eased: TURN_RISE, TURN_FALL) and its last forward.
    pub turn: f32,
    last_forward: Option<Vec3>,
    halos: Vec<HaloState>,
}

impl Volume {
    /// `dt` seconds on: the weather `tag` in `zone`, the setting `strength` (0 off), the lamps `sources` (merged),
    /// seen from `eye` looking along `forward`, our character's feet at height `feet` (world y; the mist lies round
    /// them, not round where the camera looks, which swings with its pitch). A new zone starts with its weather's
    /// thickness and no halo (they come in over HALO_SECS).
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        tag: &str,
        zone: Option<u16>,
        strength: u32,
        sources: &[Source],
        (eye, forward): (Vec3, Vec3),
        feet: f32,
        dt: f32,
    ) {
        let dt = dt.clamp(0.0, 0.5);
        let target = thickness(tag);
        let forward = forward.try_normalize().unwrap_or(Vec3::Z);
        if zone != self.zone {
            self.zone = zone;
            self.thick = target;
            self.halos.clear();
            self.turn = 0.0;
            self.last_forward = None;
            self.reference = None;
        }
        let want_ref = feet - REF_ABOVE;
        self.reference = Some(match self.reference {
            Some(r) if r.is_finite() => r + (want_ref - r) * (1.0 - (-dt / REF_SECS).exp()),
            _ => want_ref,
        });
        if let Some(f0) = self.last_forward.filter(|_| dt > 1e-4) {
            let a = f0.angle_between(forward);
            let rate = if a.is_finite() { (a / dt).min(10.0) } else { 0.0 };
            let tau = if rate > self.turn { TURN_RISE } else { TURN_FALL };
            self.turn += (rate - self.turn) * (1.0 - (-dt / tau).exp());
        }
        self.last_forward = Some(forward);
        let r = dt / WEATHER_SECS * 2.0;
        self.thick = if self.thick < target { (self.thick + r).min(target) } else { (self.thick - r).max(target) };
        let want = strength.min(2) as f32;
        let s = dt / SETTING_SECS;
        self.level = if self.level < want { (self.level + s).min(want) } else { (self.level - s).max(want) };
        self.clock += f64::from(dt);
        // The nearest lamps within reach, each aimed at its power less a fade with distance; the others aimed at 0.
        let mut near: Vec<(f32, usize)> = sources
            .iter()
            .enumerate()
            .map(|(i, s)| (s.pos.distance(eye), i))
            .filter(|(d, i)| *d < REACH && sources[*i].power > 0.0)
            .collect();
        if near.len() > NEAREST {
            near.select_nth_unstable_by(NEAREST - 1, |a, b| a.0.total_cmp(&b.0));
            near.truncate(NEAREST);
        }
        for h in &mut self.halos {
            h.aim = 0.0;
        }
        for (d, i) in near {
            let s = sources[i];
            let aim = s.power * (1.0 - smooth((d / REACH - FADE_FROM) / (1.0 - FADE_FROM)));
            match self.halos.iter_mut().find(|h| h.src.pos.distance(s.pos) < MERGE * 0.5) {
                // A lamp keeps the colour it came in with (glows pulse).
                Some(h) => {
                    h.aim = aim;
                    h.src.power = s.power;
                    h.src.range = s.range;
                }
                None => self.halos.push(HaloState { src: s, now: 0.0, aim }),
            }
        }
        let k = 1.0 - (-dt / HALO_SECS).exp();
        // Those fading out fall faster as they crowd the room MAX_HALOS leaves beside the nearest set's, so the cap
        // in halos() seldom has to leave one out.
        let aimed = self.halos.iter().filter(|h| h.aim > 0.0).count();
        let fading = self.halos.len() - aimed;
        let room = MAX_HALOS.saturating_sub(aimed).max(1);
        let fall = FALL_RATE * (2.0 * fading as f32 / room as f32).max(1.0);
        for h in &mut self.halos {
            let eased = h.now + (h.aim - h.now) * k;
            // Falling: at least `fall` a second, down to the aim (so one leaving reaches 0 within seconds).
            h.now = if h.aim < h.now { eased.min(h.now - fall * dt).max(h.aim) } else { eased };
        }
        self.halos.retain(|h| h.aim > 0.0 || h.now > 0.0);
    }

    /// Whether anything shows (the setting on, or fading out).
    pub fn shows(&self) -> bool {
        self.level > 0.0
    }

    /// The halos to draw (position, reach, colour x brightness now): those of the nearest lamps (at most NEAREST),
    /// then the brightest of those fading out, MAX_HALOS in all. A lamp coming in is never left out, so it shows from
    /// its first faint frame; one fading out is left out only past MAX_HALOS, when it is the faintest.
    pub fn halos(&self) -> Vec<([f32; 4], [f32; 3])> {
        let mut h: Vec<&HaloState> = self.halos.iter().filter(|h| h.now > 1e-3).collect();
        h.sort_by(|a, b| (b.aim > 0.0).cmp(&(a.aim > 0.0)).then(b.now.total_cmp(&a.now)));
        h.iter()
            .take(MAX_HALOS)
            .map(|h| {
                let p = h.src.pos;
                ([p.x, p.y, p.z, h.src.reach()], h.src.colour.map(|c| c * h.now))
            })
            .collect()
    }

    /// In full at `strength` in the weather `tag`, the halos at their lamps' power, the drift at `clock`: zone-shot's
    /// frames (FFXI_VOLUMETRIC_FOG).
    pub fn full(tag: &str, strength: u32, sources: &[Source], eye: Vec3, clock: f64) -> Self {
        let mut v = Self { clock, thick: thickness(tag), level: strength.min(2) as f32, ..Default::default() };
        v.zone = None;
        let mut near: Vec<&Source> = sources.iter().filter(|s| s.pos.distance(eye) < REACH && s.power > 0.0).collect();
        near.sort_by(|a, b| a.pos.distance(eye).total_cmp(&b.pos.distance(eye)));
        v.halos = near
            .into_iter()
            .take(NEAREST)
            .map(|s| {
                let d = s.pos.distance(eye);
                let aim = s.power * (1.0 - smooth((d / REACH - FADE_FROM) / (1.0 - FADE_FROM)));
                HaloState { src: *s, now: aim, aim }
            })
            .collect();
        v
    }

    /// The mist's drift this moment, in the noise volume's uv (its side 1), wrapped (f64: the clock runs on).
    fn drift(&self) -> DVec3 {
        let a = f64::from(self.zone.unwrap_or(0)) * 2.399_963;
        let [along, up] = DRIFT.map(f64::from);
        let v = DVec3::new(
            a.cos() * along / f64::from(TEXEL[0]),
            -up / f64::from(TEXEL[1]),
            a.sin() * along / f64::from(TEXEL[0]),
        );
        (v * self.clock / f64::from(NOISE)).rem_euclid(DVec3::ONE)
    }
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The sun's light in the mist: how much of its colour at its own direction, the lobe's g, and the moon's share
/// (render/fog.rs's).
const SUN_GLOW: f32 = 0.5;
const SUN_G: f32 = 0.6;
const MOON_SHARE: f32 = 0.3;
/// The most of the scene the mist covers.
const MOST: f32 = 0.6;
/// The halos' share by day (bloom::daylight 1), and the mist's outside fog weather (the sun burns it off).
const DAY_SHARE: f32 = 0.2;
const DAY_MIST: f32 = 0.5;
/// A halo's core softening (yalms): the light is never a point.
const SOFT: f32 = 0.8;

pub const UNIFORM_FLOATS: usize = 16 + 4 * 8 + 8 * MAX_HALOS;

/// The pass's uniform for `frame` and `vol`, or None with nothing to draw (no zone fog, the setting off).
pub fn uniform(frame: &Frame, vol: &Volume) -> Option<[f32; UNIFORM_FLOATS]> {
    let f = frame.fog?;
    if !vol.shows() {
        return None;
    }
    let [density, height, air, far] = params_at(vol.level);
    let halos = vol.halos();
    let mut u = [0.0f32; UNIFORM_FLOATS];
    u[..16].copy_from_slice(&frame.view_proj.inverse().to_cols_array());
    let reference = vol.reference.unwrap_or(frame.target.y);
    u[16..20].copy_from_slice(&[frame.eye.x, frame.eye.y, frame.eye.z, reference]);
    let day = super::bloom::daylight(frame);
    // By day the mist thins to DAY_MIST, unless the weather is fog or rain (thick 1.8 and up keeps it all).
    let burn = 1.0 - (1.0 - DAY_MIST) * day * (1.0 - ((vol.thick - 1.0) / 0.8).clamp(0.0, 1.0));
    u[20..24].copy_from_slice(&[density * vol.thick * burn, height, far, 0.0]);
    let d = vol.drift();
    let scale = [1.0 / (TEXEL[0] * NOISE as f32), 1.0 / (TEXEL[1] * NOISE as f32)];
    u[24..28].copy_from_slice(&[d.x as f32, d.y as f32, d.z as f32, 0.0]);
    u[28..32].copy_from_slice(&[scale[0], scale[1], scale[0], 0.0]);
    u[32..36].copy_from_slice(&[f.color[0], f.color[1], f.color[2], MOST]);
    if let Some(s) = frame.sun
        && let Some(toward) = (-Vec3::from(s.dir)).try_normalize()
        && toward.y < 0.0
    {
        let k = SUN_GLOW * if s.moon { MOON_SHARE } else { 1.0 };
        u[36..40].copy_from_slice(&[toward.x, toward.y, toward.z, 1.0]);
        u[40..44].copy_from_slice(&[s.color[0] * k, s.color[1] * k, s.color[2] * k, SUN_G]);
    }
    let night = 1.0 - (1.0 - DAY_SHARE) * day;
    let sweep = 1.0 - smooth((vol.turn - SWEEP[0]) / (SWEEP[1] - SWEEP[0]));
    // The halos' air: the setting's, thicker by half the weather's.
    let glow = air * night * sweep * (1.0 + (vol.thick - 1.0) * 0.5);
    u[44..48].copy_from_slice(&[halos.len() as f32, glow, SOFT, 0.0]);
    for (i, (a, c)) in halos.iter().enumerate() {
        let o = 48 + i * 8;
        u[o..o + 4].copy_from_slice(a);
        u[o + 4..o + 7].copy_from_slice(c);
    }
    Some(u)
}

const WGSL: &str = r#"
struct Halo {
    // xyz: the lamp; w: how far its halo reaches.
    at: vec4<f32>,
    // rgb: its colour x brightness.
    colour: vec4<f32>,
};
struct U {
    inv_view_proj: mat4x4<f32>,
    // xyz: the eye; w: the mist's reference height (world y, which points down).
    eye: vec4<f32>,
    // x: mist density a yalm at the layer's heart; y: the layer's height above the reference; z: how far it reaches.
    mist: vec4<f32>,
    // xyz: the mist's drift (the noise volume's uv).
    drift: vec4<f32>,
    // xyz: the volume's uv a yalm along x, y and z.
    scale: vec4<f32>,
    // rgb: the mist's colour (retail's fog colour); a: the most it covers.
    color: vec4<f32>,
    // xyz: toward the sun; w: 1 with a sun.
    sun: vec4<f32>,
    // rgb: the sun's colour x glow; a: the lobe's g.
    sun_color: vec4<f32>,
    // x: halos; y: the air's glow; z: a halo's core softening.
    halo: vec4<f32>,
    halos: array<Halo, MAX_HALOS>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var depth: texture_2d<f32>;
@group(0) @binding(2) var noise: texture_3d<f32>;
@group(0) @binding(3) var samp: sampler;
// The half-size result (fs_up), a stand-in while it is drawn (fs_vol).
@group(0) @binding(4) var half_tex: texture_2d<f32>;

// The light an inverse-square lamp at `c` scatters toward the eye along the ray o + t dir, t in 0..tmax: the integral
// of 1 / (d^2 + a^2) less its value at the reach r (so it falls to nothing there), over the part of the ray inside r.
fn halo(o: vec3<f32>, dir: vec3<f32>, tmax: f32, c: vec3<f32>, r: f32, a: f32) -> f32 {
    let oc = c - o;
    let b = dot(oc, dir);
    let h2 = max(dot(oc, oc) - b * b, 0.0);
    let r2 = r * r;
    if (h2 >= r2) { return 0.0; }
    let half = sqrt(r2 - h2);
    let t0 = max(b - half, 0.0);
    let t1 = min(b + half, tmax);
    if (t1 <= t0) { return 0.0; }
    let hh = sqrt(h2 + a * a);
    let i = (atan((t1 - b) / hh) - atan((t0 - b) / hh)) / hh - (t1 - t0) / (r2 + a * a);
    return max(i, 0.0);
}

// The mist's density at `q` (before the setting's): the layer's shape by height, the drifting noise.
fn mist_at(q: vec3<f32>) -> f32 {
    // Above the reference (y points down), thinning over the layer's height; far below it, fading out (a valley seen
    // from a cliff is not filled to the brim).
    let above = u.eye.w - q.y;
    let shape = exp(-max(above, 0.0) / u.mist.y) * (1.0 - smoothstep(6.0, 20.0, -above));
    if (shape < 0.01) { return 0.0; }
    let n = textureSampleLevel(noise, samp, q * u.scale.xyz + u.drift.xyz, 0.0).r;
    // Patches over a thinner floor: patchy, but never so patchy that a turn sweeps strong edges across the screen.
    return shape * (0.35 + 0.65 * smoothstep(0.3, 0.8, n));
}

// The pixel's fixed dither (interleaved gradient noise): never animated.
fn dither(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// The full-size pixel `q`'s depth, its view ray and how far along it the scene is (1e5: the sky).
struct Ray { dir: vec3<f32>, t_end: f32 };
fn ray_at(q: vec2<i32>) -> Ray {
    let full = vec2<f32>(textureDimensions(depth));
    let d = textureLoad(depth, q, 0).x;
    let sky = d >= 1.0;
    let uv = (vec2<f32>(q) + 0.5) / full;
    let h = u.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, select(d, 0.5, sky), 1.0);
    let p = h.xyz / h.w;
    var r: Ray;
    r.dir = normalize(p - u.eye.xyz);
    r.t_end = select(distance(p, u.eye.xyz), 1.0e5, sky);
    return r;
}

// The full-size pixel `q`'s depth in the view (the unprojection's w, which a perspective sets from depth alone), the
// sky far off.
fn view_depth(q: vec2<i32>) -> f32 {
    let d = textureLoad(depth, q, 0).x;
    let w = u.inv_view_proj[2].w * d + u.inv_view_proj[3].w;
    return select(1.0 / max(w, 1e-9), 1.0e5, d >= 1.0);
}

// The full-size pixel a half-size one stands for: the top left of its four (clamped at an odd edge).
fn rep(hp: vec2<i32>) -> vec2<i32> {
    return min(hp * 2, vec2<i32>(textureDimensions(depth)) - 1);
}

// Half size: the mist and the halos along the ray of the full-size pixel this one stands for. rgb: the light added
// (premultiplied), a: how much of the scene the mist covers.
@fragment fn fs_vol(i: VOut) -> @location(0) vec4<f32> {
    let hp = vec2<i32>(floor(i.pos.xy));
    let ray = ray_at(rep(hp));
    let o = u.eye.xyz;
    let dir = ray.dir;
    let t_end = ray.t_end;
    // The mist marched to its reach, thinning toward it and clear close to the eye.
    var alpha = 0.0;
    var light = vec3<f32>(0.0);
    var mean = 0.0;
    if (u.mist.x > 0.0) {
        var col = u.color.rgb;
        if (u.sun.w > 0.5) {
            let g = u.sun_color.a;
            let c = dot(dir, u.sun.xyz);
            let lobe = (1.0 - g) * (1.0 - g) * (1.0 - g) / pow(1.0 + g * g - 2.0 * g * c, 1.5);
            col = min(col + u.sun_color.rgb * lobe, vec3<f32>(1.0));
        }
        // Only where the ray is inside the layer: from 4.6 heights above the reference (exp < 0.01) to 20 below it.
        var t0 = 0.0;
        var t1 = min(t_end, u.mist.z);
        let top = u.eye.w - 4.6 * u.mist.y;
        let bottom = u.eye.w + 20.0;
        if (abs(dir.y) > 1e-5) {
            let ta = (top - o.y) / dir.y;
            let tb = (bottom - o.y) / dir.y;
            t0 = max(t0, min(ta, tb));
            t1 = min(t1, max(ta, tb));
        } else if (o.y < top || o.y > bottom) {
            t1 = 0.0;
        }
        let dt = max(t1 - t0, 0.0) / f32(STEPS);
        let j = dither(vec2<f32>(hp));
        var trans = 1.0;
        for (var k = 0u; k < STEPS; k++) {
            if (dt <= 0.0) { break; }
            let t = t0 + (f32(k) + j) * dt;
            let fade = smoothstep(0.0, 4.0, t) * (1.0 - smoothstep(u.mist.z * 0.6, u.mist.z, t));
            let dens = u.mist.x * mist_at(o + dir * t) * fade;
            mean += dens;
            let a = 1.0 - exp(-dens * dt);
            light += trans * a * col;
            trans *= 1.0 - a;
        }
        // The mean over the whole reach (the halos' air), not over the part marched.
        mean *= dt / max(min(t_end, u.mist.z), 1e-3);
        alpha = 1.0 - trans;
        if (alpha > u.color.a) {
            light *= u.color.a / alpha;
            alpha = u.color.a;
        }
    }
    // The halos, cut where the scene's depth ends, the air thicker where the mist is.
    var glow = vec3<f32>(0.0);
    let air = u.halo.y * (1.0 + mean / max(u.mist.x, 1e-4));
    for (var k = 0u; k < u32(u.halo.x); k++) {
        let hl = u.halos[k];
        glow += hl.colour.rgb * halo(o, dir, t_end, hl.at.xyz, hl.at.w, u.halo.z);
    }
    glow = 1.0 - exp(-glow * air);
    return vec4<f32>(light + glow * (1.0 - alpha), alpha);
}

// Full size: the half-size result read at its four nearest, each weighted by how close its pixel's distance is to
// this one's (a halo or the mist in front of a near edge does not bleed onto the far side of it).
@fragment fn fs_up(i: VOut) -> @location(0) vec4<f32> {
    let q = vec2<i32>(floor(i.pos.xy));
    let hs = vec2<i32>(textureDimensions(half_tex));
    let f = (vec2<f32>(q) + 0.5) * 0.5 - 0.5;
    let base = vec2<i32>(floor(f));
    let w = f - floor(f);
    var near: array<vec4<f32>, 4>;
    var most = 0.0;
    for (var k = 0; k < 4; k++) {
        near[k] = textureLoad(half_tex, clamp(base + vec2<i32>(k & 1, k >> 1u), vec2<i32>(0), hs - 1), 0);
        most = max(most, max(max(near[k].r, near[k].g), max(near[k].b, near[k].a)));
    }
    // Nothing there (no mist, no halo): the scene as it is.
    if (most < 1.0 / 1024.0) { discard; }
    let t = view_depth(q);
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2<i32>(k & 1, k >> 1u);
        let hp = clamp(base + o, vec2<i32>(0), hs - 1);
        let bw = select(1.0 - w.x, w.x, o.x == 1) * select(1.0 - w.y, w.y, o.y == 1);
        let tn = view_depth(rep(hp));
        let dw = 1.0 / (1.0 + abs(tn - t) / (0.05 * min(t, tn) + 0.1));
        let wk = bw * dw + 1e-4;
        sum += near[k] * wk;
        total += wk;
    }
    return sum / total;
}
"#;

/// The noise volume's texels: tiling value noise of three octaves (8, 4 and 2 texels a cell), 0..1.
pub fn noise_texels() -> Vec<u8> {
    let n = NOISE as usize;
    let hash = |x: u32| {
        let mut h = x.wrapping_mul(0x8da6_b343);
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
        h ^ (h >> 15)
    };
    let octave = |cells: usize, seed: u32, x: usize, y: usize, z: usize| -> f32 {
        let size = n / cells;
        let at = |cx: usize, cy: usize, cz: usize| {
            let (cx, cy, cz) = (cx % cells, cy % cells, cz % cells);
            (hash(seed ^ (cx + cells * (cy + cells * cz)) as u32) & 0xffff) as f32 / 65535.0
        };
        let f = |v: usize| {
            let t = (v % size) as f32 / size as f32;
            t * t * (3.0 - 2.0 * t)
        };
        let (cx, cy, cz) = (x / size, y / size, z / size);
        let (fx, fy, fz) = (f(x), f(y), f(z));
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let plane = |cz: usize| {
            lerp(lerp(at(cx, cy, cz), at(cx + 1, cy, cz), fx), lerp(at(cx, cy + 1, cz), at(cx + 1, cy + 1, cz), fx), fy)
        };
        lerp(plane(cz), plane(cz + 1), fz)
    };
    let mut out = Vec::with_capacity(n * n * n);
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let v = octave(n / 8, 0x51, x, y, z) * 0.57
                    + octave(n / 4, 0xa3, x, y, z) * 0.29
                    + octave(n / 2, 0x3c, x, y, z) * 0.14;
                out.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
    }
    out
}

pub struct VolFog {
    layout: wgpu::BindGroupLayout,
    march: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    noise: wgpu::TextureView,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    /// The scene size and the half-size target.
    size: [u32; 2],
    half: Option<wgpu::TextureView>,
    /// A 1 x 1 stand-in for the half-size slot while the march draws into it.
    no_half: wgpu::TextureView,
    /// The march's and the upsample's groups, by the depth view they read.
    groups: super::BindCache<wgpu::TextureView>,
    up_group: super::BindCache<wgpu::TextureView>,
}

impl VolFog {
    /// `scene`: the scene target's format.
    pub fn new(gpu: &Gpu, scene: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let tex = |binding, filterable, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("volumetric fog"),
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
                tex(1, false, wgpu::TextureViewDimension::D2),
                tex(2, true, wgpu::TextureViewDimension::D3),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                tex(4, false, wgpu::TextureViewDimension::D2),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("volumetric fog"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "const STEPS: u32 = {STEPS}u;\nconst MAX_HALOS: u32 = {MAX_HALOS}u;\n{}{WGSL}",
                    super::scenefx::VERTEX
                )
                .into(),
            ),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("volumetric fog"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        // Light added over the scene, which the mist covers by its alpha; the scene's alpha kept.
        let over = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: super::scenefx::ADD.alpha,
        };
        let size = wgpu::Extent3d { width: NOISE, height: NOISE, depth_or_array_layers: NOISE };
        let noise = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("volumetric fog noise"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            noise.as_image_copy(),
            &noise_texels(),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(NOISE), rows_per_image: Some(NOISE) },
            size,
        );
        let repeat = wgpu::AddressMode::Repeat;
        let format = super::scenefx::soft_format(&gpu.adapter);
        Self {
            march: pipeline(device, "volumetric fog march", &pl, &module, "fs_vol", format, None),
            up: pipeline(device, "volumetric fog apply", &pl, &module, "fs_up", scene, Some(over)),
            layout,
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("volumetric fog"),
                size: (UNIFORM_FLOATS * 4) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            noise: noise.create_view(&Default::default()),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("volumetric fog"),
                address_mode_u: repeat,
                address_mode_v: repeat,
                address_mode_w: repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            format,
            size: [0, 0],
            half: None,
            no_half: super::scenefx::target(device, "volumetric fog", [1, 1], format),
            groups: Default::default(),
            up_group: Default::default(),
        }
    }

    /// The half-size target for a scene of `size`, made on first use or a size change.
    pub fn resize(&mut self, gpu: &Gpu, size: [u32; 2]) {
        if self.size == size && self.half.is_some() {
            return;
        }
        self.size = size;
        let half = size.map(|v| v.div_ceil(2).max(1));
        self.half = Some(super::scenefx::target(&gpu.device, "volumetric fog", half, self.format));
        self.up_group.clear();
    }

    fn group(&self, gpu: &Gpu, depth: &wgpu::TextureView, half: &wgpu::TextureView) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("volumetric fog"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&self.noise) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(half) },
            ],
        })
    }

    /// The volume over `scene` by `depth` (the scene's, the size given to `resize`), when the frame has zone fog and
    /// the setting shows: marched at half size, then brought up to full size by depth.
    pub fn draw(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: &Frame,
        vol: &Volume,
    ) {
        let (Some(half), Some(u)) = (&self.half, uniform(frame, vol)) else { return };
        super::Put::put(&gpu.queue, &self.uniform, 0, bytemuck::cast_slice(&u));
        let g = self.groups.get(depth.clone(), || self.group(gpu, depth, &self.no_half));
        let up = self.up_group.get(depth.clone(), || self.group(gpu, depth, half));
        super::scenefx::pass(encoder, "volumetric fog march", half, false, &self.march, &g);
        super::scenefx::pass(encoder, "volumetric fog apply", scene, true, &self.up, &up);
    }
}

#[cfg(test)]
mod tests {
    use super::super::scenefx::test_util::{changes, filled, luminance};
    use super::super::scenefx::{FogFrame, Frame};
    use super::*;

    fn lamp(x: f32, z: f32, power: f32) -> Source {
        Source { pos: Vec3::new(x, -3.0, z), colour: [1.0, 0.7, 0.3], power, range: 6.0 }
    }

    fn frame(eye: Vec3, target: Vec3) -> Frame {
        let cam = crate::render::Camera { jitter: glam::Vec2::ZERO, eye, target, up: Vec3::NEG_Y, fov_y: 0.8 };
        Frame {
            view_proj: cam.view_proj(16.0 / 9.0),
            eye,
            target,
            fog: Some(FogFrame { color: [0.5; 3], start: 20.0, end: 200.0 }),
            sun: None,
            shade: 0.0,
        }
    }

    #[test]
    fn weather_thickens_the_mist() {
        assert_eq!(thickness("mist"), 3.0);
        assert_eq!(thickness("mis1"), 3.0);
        assert_eq!(thickness("rain"), 1.8);
        assert_eq!(thickness("squ1"), 1.8);
        assert_eq!(thickness("suny"), 1.0);
        assert_eq!(thickness(""), 1.0);
        assert_eq!(params_at(0.0)[0], 0.0);
        let mid = params_at(1.5);
        assert!(mid[0] > params(1)[0] && mid[0] < params(2)[0]);
    }

    /// Lamps standing together are one halo, the brighter one's; lamps apart stay apart.
    #[test]
    fn close_lamps_merge() {
        let m = merged([lamp(0.0, 0.0, 0.5), lamp(0.5, 0.5, 1.5), lamp(10.0, 0.0, 1.0), lamp(1.0, 1.0, 0.2)]);
        assert_eq!(m.len(), 2, "{m:?}");
        assert_eq!((m[0].pos, m[0].power), (Vec3::new(0.0, -3.0, 0.0), 1.5));
        assert_eq!(merged((0..500).map(|k| lamp(k as f32 * 2.0, 0.0, 1.0))).len(), 500);
    }

    /// Only the NEAREST lamps get a halo, and one fades out with distance before the reach.
    #[test]
    fn nearest_lamps_only() {
        let sources: Vec<Source> = (0..80).map(|k| lamp(0.0, k as f32 * 2.0, 1.0)).collect();
        let mut v = Volume::default();
        for _ in 0..600 {
            v.step("fine", Some(1), 2, &sources, (Vec3::ZERO, Vec3::Z), 0.0, 1.0 / 60.0);
        }
        let h = v.halos();
        assert_eq!(h.len(), NEAREST);
        assert!(h.iter().all(|(a, _)| a[2] < REACH), "{h:?}");
        let far = h.iter().find(|(a, _)| a[2] > REACH * 0.9).unwrap();
        let near = h.iter().find(|(a, _)| a[2] < 5.0).unwrap();
        assert!(far.1[0] < near.1[0] * 0.2, "{far:?} {near:?}");
    }

    /// A lamp that strobes (full, off, every frame) gives a halo that barely moves from frame to frame; one that
    /// comes on eases in over seconds.
    #[test]
    fn halos_ease() {
        let mut v = Volume::default();
        let mut last = 0.0f32;
        let mut most_step = 0.0f32;
        for f in 0..900 {
            let s = [lamp(0.0, 5.0, if f % 2 == 0 { 2.0 } else { 0.0 })];
            v.step("fine", Some(1), 2, &s, (Vec3::ZERO, Vec3::Z), 0.0, 1.0 / 75.0);
            let now = v.halos().first().map_or(0.0, |h| h.1[0]);
            if f > 0 {
                most_step = most_step.max((now - last).abs());
            }
            last = now;
        }
        assert!(most_step < 0.03, "{most_step}");
        let mut v = Volume::default();
        let s = [lamp(0.0, 5.0, 1.0)];
        v.step("fine", Some(1), 2, &s, (Vec3::ZERO, Vec3::Z), 0.0, 1.0 / 60.0);
        assert!(v.halos()[0].1[0] < 0.02);
        for _ in 0..60 {
            v.step("fine", Some(1), 2, &s, (Vec3::ZERO, Vec3::Z), 0.0, 1.0 / 60.0);
        }
        let one = v.halos()[0].1[0];
        assert!(one > 0.4 && one < 0.6, "{one}");
    }

    /// Lamps passed at a run come and go without a pop: a halo is drawn from its first faint frame, and one fading out
    /// is left out (past MAX_HALOS) only once it is under a tenth of its lamp's light: here a lamp every 1.6 yalms passed
    /// at 12 yalms a second, far more than any town has.
    #[test]
    fn passing_lamps_never_pop() {
        let sources: Vec<Source> = (0..400).map(|k| lamp(2.0, k as f32 * 1.6, 1.0)).collect();
        let mut v = Volume::default();
        let mut last: Vec<([f32; 4], [f32; 3])> = Vec::new();
        for f in 0..60 * 50 {
            let eye = Vec3::new(0.0, -1.6, f as f32 / 60.0 * 12.0);
            v.step("fine", Some(1), 2, &sources, (eye, Vec3::Z), 0.0, 1.0 / 60.0);
            let now = v.halos();
            assert!(now.len() <= MAX_HALOS);
            let shown = |set: &[([f32; 4], [f32; 3])], h: &([f32; 4], [f32; 3])| {
                set.iter().find(|x| x.0 == h.0).map_or(0.0, |x| x.1[0])
            };
            for h in now.iter().chain(&last) {
                let (a, b) = (shown(&last, h), shown(&now, h));
                assert!((a - b).abs() < 0.1, "frame {f}: a halo at {:?} went {a} -> {b}", h.0);
            }
            last = now;
        }
    }

    /// The setting fades in and out; with it off and faded nothing is drawn; a new zone takes its weather at once.
    #[test]
    fn setting_and_weather_ease() {
        let mut v = Volume::default();
        let fr = frame(Vec3::new(0.0, -1.6, 0.0), Vec3::new(0.0, -1.0, 10.0));
        assert!(uniform(&fr, &v).is_none());
        v.step("mist", Some(1), 2, &[], (Vec3::ZERO, Vec3::Z), 0.0, 0.5);
        assert_eq!(v.thick, 3.0);
        assert!(v.level > 0.0 && v.level < 1.0 && v.shows());
        assert!(uniform(&fr, &v).is_some());
        v.step("fine", Some(1), 0, &[], (Vec3::ZERO, Vec3::Z), 0.0, 0.5);
        assert!(v.thick < 3.0 && v.thick > 2.5, "{}", v.thick);
        for _ in 0..10 {
            v.step("fine", Some(1), 0, &[], (Vec3::ZERO, Vec3::Z), 0.0, 0.5);
        }
        assert!(!v.shows() && uniform(&fr, &v).is_none());
        let mut no_fog = fr;
        no_fog.fog = None;
        v.level = 2.0;
        assert!(uniform(&no_fog, &v).is_none());
    }

    fn depth(gpu: &Gpu, size: [u32; 2], d: f32) -> wgpu::TextureView {
        let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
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
            t.as_image_copy(),
            bytemuck::cast_slice(&vec![d; (size[0] * size[1]) as usize]),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * 4), rows_per_image: Some(size[1]) },
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
        t.create_view(&Default::default())
    }

    /// The pixel at the middle of a black scene after the volume of `v` seen in `fr` with every depth `d`.
    fn centre(gpu: &Gpu, fx: &VolFog, fr: &Frame, v: &Volume, d: f32) -> [u8; 4] {
        let size = [64u32, 36];
        let (tex, view) = filled(gpu, size, |_, _| [0, 0, 0, 255]);
        let dv = depth(gpu, size, d);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        fx.draw(gpu, &mut enc, &view, &dv, fr, v);
        gpu.queue.submit([enc.finish()]);
        super::super::scenefx::test_util::read(gpu, &tex)[(size[0] * size[1] / 2 + size[0] / 2) as usize]
    }

    /// Looking at a lamp: its halo glows in its colour over the sky; a wall right in front of the eye cuts it off.
    #[test]
    fn halo_glows_and_walls_cut_it() {
        let Ok(gpu) = Gpu::headless() else { return };
        let mut fx = VolFog::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        fx.resize(&gpu, [64, 36]);
        let eye = Vec3::new(0.0, -3.0, 0.0);
        let fr = frame(eye, Vec3::new(0.0, -3.0, 10.0));
        // No mist (fine weather, the eye far above its layer: the reference is the target's height).
        let mut fr_high = fr;
        fr_high.target.y = 100.0;
        let v = Volume::full("fine", 2, &[lamp(0.0, 8.0, 1.0)], eye, 0.0);
        let open = centre(&gpu, &fx, &fr_high, &v, 1.0);
        assert!(open[0] > 20 && open[0] > open[2], "{open:?}");
        // A wall 2 units ahead (its depth from the frame's projection).
        let d = fr.view_proj.project_point3(eye + Vec3::Z * 2.0).z;
        let walled = centre(&gpu, &fx, &fr_high, &v, d);
        assert!(walled[0] < open[0] / 3, "{walled:?} {open:?}");
        let none = Volume::full("fine", 2, &[], eye, 0.0);
        assert_eq!(centre(&gpu, &fx, &fr_high, &none, 1.0)[..3], [0, 0, 0]);
    }

    /// No pixel flashes (photosensitive epilepsy): the pass's own GPU frames, 75 a second for 6 seconds, at Strong in
    /// fog at night, with a row of lamps whose light strobes (each one full or off at random every frame), the camera
    /// standing, walking down the row (6 units a second) and turning (1.6 and 3 radians a second), over the sky and
    /// over a wall. Each frame is drawn over black and over white; each pixel is counted over dark, middling and
    /// bright grey as WCAG 2.3.1's general flash: at most one a second on average and three in any second.
    #[test]
    fn no_pixel_flashes() {
        let Ok(gpu) = Gpu::headless() else { return };
        let size = [160u32, 90];
        let mut fx = VolFog::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        fx.resize(&gpu, size);
        let (fps, secs) = (75usize, 6usize);
        let frames = fps * secs;
        let (black, black_view) = filled(&gpu, size, |_, _| [0, 0, 0, 255]);
        let (white, white_view) = filled(&gpu, size, |_, _| [255, 255, 255, 255]);
        let row = (size[0] * 4).div_ceil(256) * 256;
        let frame_bytes = u64::from(row * size[1]);
        let pixels = (size[0] * size[1]) as usize;
        let mut drawn_any = false;
        let mut seed = 0x1234_5678u32;
        let mut rand = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for d in [1.0f32, 0.999] {
            let depth = depth(&gpu, size, d);
            for (speed, turn) in [(0.0f32, 0.0f32), (6.0, 0.0), (0.0, 1.6), (0.0, 3.0)] {
                let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: frame_bytes * 2 * frames as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                let cam_at = |t: f32| {
                    let eye = Vec3::new(0.0, -1.6, speed * t);
                    let a = turn * t;
                    (eye, eye + Vec3::new(a.sin(), 0.3, a.cos()))
                };
                let mut v = Volume::default();
                let step = |v: &mut Volume, t: f32, rand: &mut dyn FnMut() -> u32| {
                    let lamps: Vec<Source> = (0..12)
                        .map(|k| {
                            lamp(if k % 2 == 0 { -3.0 } else { 3.0 }, 4.0 + k as f32 * 4.0, (rand() & 1) as f32 * 2.0)
                        })
                        .collect();
                    let (eye, target) = cam_at(t);
                    v.step("mist", Some(7), 2, &lamps, (eye, target - eye), 0.5, 1.0 / fps as f32);
                };
                // In the weather and the setting a while first (they ease in), the camera still.
                for _ in 0..fps * 4 {
                    step(&mut v, 0.0, &mut rand);
                }
                for f in 0..frames {
                    let t = f as f32 / fps as f32;
                    step(&mut v, t, &mut rand);
                    let (eye, target) = cam_at(t);
                    let fr = frame(eye, target);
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
                        fx.draw(&gpu, &mut enc, view, &depth, &fr, &v);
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
                let mut worst = (0.0f32, 0u32);
                for p in 0..pixels {
                    let mut add = Vec::with_capacity(frames);
                    let mut keep = Vec::with_capacity(frames);
                    for f in 0..frames {
                        let (b, w) = (at(f, 0, p), at(f, 1, p));
                        drawn_any |= b.iter().any(|x| *x > 0.05);
                        add.push(b);
                        keep.push([0, 1, 2].map(|c| w[c] - b[c]));
                    }
                    for grey in [0.15f32, 0.5, 0.85] {
                        let light: Vec<f32> =
                            (0..frames).map(|f| luminance([0, 1, 2].map(|c| grey * keep[f][c] + add[f][c]))).collect();
                        let rate = changes(&light) as f32 / 2.0 / secs as f32;
                        let most = (0..secs)
                            .map(|s| changes(&light[s * fps..((s + 1) * fps + 1).min(frames)]))
                            .max()
                            .unwrap_or(0);
                        worst = (worst.0.max(rate), worst.1.max(most));
                    }
                }
                if std::env::var_os("FFXI_FLASH_REPORT").is_some() {
                    eprintln!(
                        "depth {d}, moving {speed}, turning {turn}: {} a second, {} changes in one second",
                        worst.0, worst.1
                    );
                }
                assert!(
                    worst.0 <= 1.0 && worst.1 <= 6,
                    "depth {d}, moving {speed}, turning {turn}: {} flashes a second, {} changes in one second",
                    worst.0,
                    worst.1
                );
            }
        }
        assert!(drawn_any, "the volume shows");
    }
}
