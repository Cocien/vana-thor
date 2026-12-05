//! Dynamic shadows (ours, not retail; Enhanced Graphics > Shadows, config `shadows`: 1 Low, 2 Medium, 3 High): the
//! zone's scenery drawn into cached depth maps from the zone's sun, around the camera's target, and the
//! characters into one more map drawn every frame from the same direction. The scenery and actor shaders (zone.wgsl
//! `sun_lit`) take the darker of the two, and darken only the sun's direct term: FFXI paints its shade into the vertex
//! colours, which the ambient term keeps, so nothing is darkened twice. So a character shades itself (a hat's brim
//! over its face), other characters and the ground, and the scenery shades the characters.
//!
//! The scenery's maps are cached: the scenery barely moves, so a cascade is drawn again only when the camera's target
//! has moved a part of its side away or what is shown changed (a sub-area, a hidden link); a voyage's moving world is
//! drawn each frame. The sun moves smoothly between draws: each cascade keeps two keyframe maps (two layers of one
//! texture), one from the sun where it was and one from where it will be a small turn later, drawn ahead, and the
//! shaders mix the two by how far the sun has come between them (`follow`); when it reaches the second, the first is
//! drawn again a turn further on. So a shadow creeps with the sun instead of stepping every few seconds, at one map a
//! step as before. Low is one cascade; Medium and High a sharp near cascade inside a wide one. The characters' map
//! covers CHAR_HALF around the target, at a size by level (char_size). At Medium and High our own character (and its
//! mount) is drawn into a small map of its own instead (near_size), a few times finer, for its self-shadow close up; the
//! characters' map then holds only what of it reaches past that map (near_square), and the shaders take the darker
//! of the two. At night's change-over the shaders' strength is
//! 0 and every term is retail's.
//!
//! Indoors (a fixed light, as in every Mog House) the room's light gives no direct term to take and the scenery casts
//! nothing (its shade is all painted in): only the characters' map is drawn, from the room light's direction, and it
//! takes a flat part of the surface's light instead (zone.wgsl `room_lit`, INDOOR_STRENGTH).

use super::Gpu;
use glam::{Mat4, Vec2, Vec3, Vec4};

/// Each cascade's map size in texels.
pub const SIZE: u32 = 2048;
/// How far the light's eye sits back from the target, and the depth range it covers (Depth32Float: precise enough).
const BACK: f32 = 400.0;
const DEPTH: f32 = 800.0;
/// The lowest the sun's elevation is taken as, in degrees: a sun near the horizon would lay every shadow across the
/// whole map (and the cascades) and catch every bump of the coarse terrain.
const MIN_ELEVATION: f32 = 25.0;
/// A cascade is drawn again once the target has moved this part of its half side from the map's centre.
const RECENTRE: f32 = 0.25;
/// The sun's turn between the widest cascade's two keyframes (radians; 0.2 degrees, about 1.9 s at the sun's pace). A
/// shadow edge moves from one keyframe's place to the next's by fading across (the shaders mix the two maps), so a
/// finer cascade takes a finer turn (`turn`), its fade as many of its texels wide as the wide one's.
const TURN: f32 = 0.2 * std::f32::consts::PI / 180.0;
/// The finest turn any cascade takes (0.06 degrees, about 0.58 s): each keyframe can change a pixel (a thin caster's
/// texels drawn anew) once as the maps mix across, so this keeps that under two changes, one flash, a second.
const MIN_TURN: f32 = 0.06 * std::f32::consts::PI / 180.0;
/// The half side TURN is for (High's far cascade).
const TURN_HALF: f32 = 80.0;

/// The sun's turn between keyframes for a cascade of half side `half`: TURN scaled to its texels, MIN_TURN at least.
/// High's near cascade (20) follows the sun every 0.06 degrees, Low's (40) every 0.1, High's far one (80) every 0.2.
pub fn turn(half: f32) -> f32 {
    (TURN * half / TURN_HALF).max(MIN_TURN)
}
/// The least the camera's eye may move from where a cascade was drawn before it is drawn again (an orbit about the
/// target: the LOD bands and the camera list's reach go by the eye); a cascade allows its recentring step if larger,
/// so following the player in a straight line redraws the far map no more often than its recentring does.
const EYE_STEP: f32 = 4.0;
/// The most a shadow takes off the sun's direct term (a little of it is kept: the sky's light, which the game's
/// ambient term does not carry).
pub const STRENGTH: f32 = 0.85;
/// Indoors (a fixed-light environment whose light has no colour, as in every Mog House: straight down, black) the room
/// gives no direct term to take, so the characters' shadow falls from the room's lamp (RoomLight) and takes this part of
/// the surface's light (gamma space): retail's silhouette's (MODULATE2X of diffuse 0x40 into ZERO / INVSRCCOLOR,
/// render/shadow.rs vs_ground, which keeps half the light), as it is the one shadow there (no lamp shadow beside it).
pub const INDOOR_STRENGTH: f32 = 128.0 / 255.0;
/// Each normal offset against acne, in map texels.
const OFFSET_TEXELS: f32 = 1.5;
/// The characters' map: half its side in world units (32 x 32 around the camera's target's `pivot`; characters beyond it keep
/// retail's shadows, `covers`), and how far the light's eye sits back from the target and the depth range it covers.
pub const CHAR_HALF: f32 = 16.0;
const CHAR_BACK: f32 = 150.0;
/// The sun's turn the characters' map follows it by (render/mod.rs char_light, radians): 0.15 degrees, about 1.4 s at
/// the sun's pace, so a pixel its texels shade changes at most once in that time (under one flash a second), and a
/// shadow's step stays under a texel of the map for a character's height at a high sun.
pub const CHAR_TURN: f32 = 0.15 * std::f32::consts::PI / 180.0;
/// How far the camera's target may move from the characters' map's centre before it is centred again (`pivot`): the
/// map reaches at least CHAR_HALF less this past the target.
const PIVOT_REACH: f32 = 2.5;
/// The sun's disc across (tan of half a degree): the characters' shadows' penumbra widens by this much of the way from
/// the caster to the shade (zone.wgsl chars_lit_sheared).
const SUN_SPREAD: f32 = 0.0093;
const CHAR_DEPTH: f32 = 300.0;
/// The characters' map's least normal offset, in world units: a body's mesh is a few sides to a limb, so at High's
/// 0.8 cm texels a texel-sized offset shaded its own faces in facets (steps and streaks under a Galka's shoulder plate,
/// a hard-edged patch about a Hume's mouth); 4 cm hid a hat brim's shadow on the face.
const CHAR_MIN_OFFSET: f32 = 0.02;
/// Our own character's near map: half its side for a body of some radius (near_half), that radius with room for
/// swung arms and weapons, at least NEAR_MIN, in steps so it doesn't change size as the body turns. One too large for
/// NEAR_MAX takes none (the characters' map is as fine there).
const NEAR_ROOM: f32 = 1.5;
const NEAR_MIN: f32 = 2.0;
const NEAR_MAX: f32 = 6.0;
const NEAR_STEP: f32 = 0.25;
/// The least the near map's taps lie apart, in world units (1.5 of High's texels): closer, the few faces of an upper arm
/// turning from the sun under smooth normals that don't showed in stripes.
const NEAR_SPREAD: f32 = 0.003;
/// How far (characters' map texels) inside the near map's edge the characters' map starts to hold the near casters, so
/// the two overlap by more than its taps reach.
const NEAR_OVERLAP: f32 = 2.0;
/// The matrix buffer's slots (256 bytes each) for the characters' map and our own character's near one: after the two
/// cascades' two keyframes each (slot 2 x cascade + layer).
const CHAR_SLOT: u64 = 4;
const NEAR_SLOT: u64 = 5;

/// The characters' map size in texels at a level: 1024 Low (3.1 cm a texel), 2048 Medium, 4096 High (0.8 cm).
pub fn char_size(level: u32) -> u32 {
    match level {
        0 | 1 => 1024,
        2 => 2048,
        _ => 4096,
    }
}

/// The near map's size in texels at a level (0 = none): 1024 Medium (0.4 cm a texel about a Hume), 2048 High (0.2 cm).
pub fn near_size(level: u32) -> u32 {
    match level {
        0 | 1 => 0,
        2 => 1024,
        _ => 2048,
    }
}

/// Half the near map's side for a body of `radius` about its centre; None where it would be too large.
pub fn near_half(radius: f32) -> Option<f32> {
    let half = ((radius * NEAR_ROOM / NEAR_STEP).ceil() * NEAR_STEP).max(NEAR_MIN);
    (radius.is_finite() && half <= NEAR_MAX).then_some(half)
}

/// The centre of a body's box corners (world) and its radius about it; None without corners.
pub fn focus(corners: impl Iterator<Item = Vec3> + Clone) -> Option<(Vec3, f32)> {
    let (lo, hi) = corners.clone().map(|c| (c, c)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
    let c = (lo + hi) / 2.0;
    Some((c, corners.map(|p| p.distance(c)).fold(0.0, f32::max)))
}

/// The cascades' half sides in world units at a level (config `shadows`: 0 Retail, 1 Low, 2 Medium, 3 High).
pub fn halves(level: u32) -> &'static [f32] {
    match level {
        0 => &[],
        1 => &[40.0],
        _ => &[20.0, 80.0],
    }
}

/// The direction the zone's light travels for the maps, its elevation held at MIN_ELEVATION or above. The world's y
/// points down, so a light shining down travels toward +y; one travelling up (below the horizon) casts none.
pub fn direction(dir: Vec3) -> Option<Vec3> {
    let d = dir.try_normalize()?;
    if d.y <= 0.0 {
        return None;
    }
    let h = (d.x * d.x + d.z * d.z).sqrt();
    if h < 1e-4 {
        return Some(Vec3::Y);
    }
    let min = MIN_ELEVATION.to_radians().tan();
    if d.y / h < min {
        return Vec3::new(d.x, min * h, d.z).try_normalize();
    }
    Some(d)
}

/// The sun's direction for the characters' map: `held` (the one it was last drawn from) until the sun at `d` has turned
/// CHAR_TURN from it, then `d`.
pub fn held_sun(held: Option<Vec3>, d: Vec3) -> Vec3 {
    held.filter(|h| h.angle_between(d) < CHAR_TURN).unwrap_or(d)
}

/// The light's view for a direction (`d` from direction()).
fn light_view(d: Vec3) -> Mat4 {
    let up = if d.x.abs() < 1e-3 && d.z.abs() < 1e-3 { Vec3::Z } else { Vec3::Y };
    glam::camera::rh::view::look_at_mat4(Vec3::ZERO, d, up)
}

/// The cascade's view-projection (orthographic, depth 0..1) for light direction `d`, centred on `target` snapped to
/// whole texels of a `half`-side map, and that centre in light space (x, y). Snapping keeps the edges from shimmering
/// when the map is drawn again elsewhere.
pub fn matrix(d: Vec3, target: Vec3, half: f32) -> (Mat4, Vec2) {
    ortho(d, Vec3::ZERO, target, half, SIZE, BACK, DEPTH)
}

/// The characters' map's centre for a camera target: `held` (the one it was last drawn about) until the target is
/// PIVOT_REACH from it, then the target. The map is drawn every frame from the sun as it moves and its light view
/// turns about its centre, so its texels sweep across the world as far as the centre is from it each turn. About the
/// world's origin (hundreds of units off in a zone, as the cascades turn) a thin cut-out caster's texels (a
/// decoration's needles and strands) went on and off every frame or two, its shade flickering many times a second
/// where it should creep; about a point held near the casters the grid barely moves with the sun, and holding it while
/// the target moves a little (a step, an idle sway) keeps the texels from crawling; past PIVOT_REACH it moves once.
pub fn pivot(held: Option<Vec3>, target: Vec3) -> Vec3 {
    held.filter(|h| h.distance(target) < PIVOT_REACH).unwrap_or(target)
}

/// The characters' map's view-projection for light direction `d` (direction()'s, the cascades'), centred and
/// turning about `centre` (`pivot`'s).
pub fn char_matrix(d: Vec3, centre: Vec3, size: u32) -> Mat4 {
    ortho(d, centre, centre, CHAR_HALF, size, CHAR_BACK, CHAR_DEPTH).0
}

/// The near map's view-projection: as char_matrix, `half` a side around `centre` itself (it holds our own character,
/// moving with it, so its grid moving with it crawls nothing).
pub fn near_matrix(d: Vec3, centre: Vec3, half: f32, size: u32) -> Mat4 {
    ortho(d, centre, centre, half, size, CHAR_BACK, CHAR_DEPTH).0
}

/// The near map's square (`near`, the same light's) in the characters' map (`size` a side, matrix `chars`) as a scissor
/// rect (x, y, width, height), NEAR_OVERLAP inside its edge: the near casters are erased there, so what they reach past
/// the near map still casts while inside it only the sharper map holds them. None where the two don't meet.
pub fn near_square(chars: Mat4, near: Mat4, size: u32) -> Option<[u32; 4]> {
    let m = chars * near.inverse();
    let (a, b) = (m.project_point3(Vec3::new(-1.0, 1.0, 0.0)), m.project_point3(Vec3::new(1.0, -1.0, 0.0)));
    let px = |v: f32| (v * 0.5 + 0.5) * size as f32;
    let low = |v: f32| (v + NEAR_OVERLAP).ceil().clamp(0.0, size as f32) as u32;
    let high = |v: f32| (v - NEAR_OVERLAP).floor().clamp(0.0, size as f32) as u32;
    let (x0, y0, x1, y1) = (low(px(a.x)), low(px(-a.y)), high(px(b.x)), high(px(-b.y)));
    (x0 < x1 && y0 < y1).then(|| [x0, y0, x1 - x0, y1 - y0])
}

/// The orthographic view-projection (see `matrix`), the light's view turning about `at` (the centre snaps to whole
/// texels from there).
fn ortho(d: Vec3, at: Vec3, target: Vec3, half: f32, size: u32, back: f32, depth: f32) -> (Mat4, Vec2) {
    let view = light_view(d) * Mat4::from_translation(-at);
    let texel = 2.0 * half / size.max(1) as f32;
    let t = view.transform_point3(target);
    let c = Vec2::new((t.x / texel).round() * texel, (t.y / texel).round() * texel);
    let (l, r, b, tp) = (c.x - half, c.x + half, c.y - half, c.y + half);
    let (zn, zf) = (-(t.z + back), -(t.z + back) + depth);
    let proj = Mat4::from_cols(
        Vec4::new(2.0 / (r - l), 0.0, 0.0, 0.0),
        Vec4::new(0.0, 2.0 / (tp - b), 0.0, 0.0),
        Vec4::new(0.0, 0.0, -1.0 / (zf - zn), 0.0),
        Vec4::new(-(r + l) / (r - l), -(tp + b) / (tp - b), -zn / (zf - zn), 1.0),
    );
    (proj * view, c)
}

/// One keyframe map: the light's direction it was drawn from (direction()'s), its centre in that light's space and
/// its matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub dir: Vec3,
    pub centre: Vec2,
    pub vp: Mat4,
}

/// A cascade's cached state: its two keyframes by layer, `from` the layer the shaders mix from and the other the one
/// they mix toward (None until drawn), how far the sun has come between them (`t`, 0..1), the sun's turn from one
/// keyframe to the next (zero until it has been seen moving) and the camera's eye it was drawn from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub keys: [Option<Key>; 2],
    pub from: usize,
    pub t: f32,
    pub step: Vec3,
    pub eye: Vec3,
}

impl Drawn {
    /// The keyframe the shaders mix from.
    pub fn first(&self) -> Key {
        self.keys[self.from].expect("a drawn cascade has its first keyframe")
    }
}

/// What a cascade's keyframes do for light direction `d` (follow()).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Follow {
    /// Kept, the sun `t` of the way from the first keyframe to the second.
    Keep(f32),
    /// The second keyframe drawn (the sun's turn now known, `step`), with the first kept.
    Ahead(Vec3),
    /// The sun reached the second keyframe: it becomes the first and the next is drawn a step on.
    Next,
    /// Drawn again from `d` (a jump, the sun turning back or off its path), keeping `step` as the turn ahead.
    Again(Vec3),
}

/// How a cascade's keyframes follow the sun to light direction `d`, `turn` apart (`turn()`). The sun's path is learnt
/// from its own motion: once it has moved a sixteenth of a step from the first keyframe, the second is drawn a whole
/// turn on that way, and each next one a step beyond the last (the path bends too slowly for a step to stray from it).
pub fn follow(c: &Drawn, d: Vec3, turn: f32) -> Follow {
    let f = c.first().dir;
    let m = d - f;
    if c.step == Vec3::ZERO {
        return if m.length() > turn {
            Follow::Again(Vec3::ZERO)
        } else if m.length() >= turn / 16.0 {
            Follow::Ahead(m.normalize() * turn)
        } else {
            Follow::Keep(0.0)
        };
    }
    let Some(g) = c.keys[1 - c.from] else { return Follow::Ahead(c.step) };
    let e = g.dir - f;
    let t = m.dot(e) / e.length_squared().max(1e-12);
    if (m - e * t).length() > turn / 2.0 || t < -0.5 {
        Follow::Again(Vec3::ZERO)
    } else if t >= 2.0 {
        Follow::Again(e)
    } else if t >= 1.0 {
        Follow::Next
    } else {
        Follow::Keep(t.max(0.0))
    }
}

/// A keyframe's direction a step on, held as direction() holds the sun's (its least elevation).
fn held(dir: Vec3) -> Vec3 {
    direction(dir).unwrap_or_else(|| dir.normalize())
}

/// Which keyframe maps to draw again this frame (cascade, layer) for light direction `d` (direction()'s) and the
/// camera's `target` and `eye`, given what each cascade was drawn for; `all` (a voyage, a change in what is shown)
/// draws every cascade's first keyframe again from `d`, as does the target moving a part of a cascade's side or the
/// eye its step. Otherwise a cascade follows the sun (follow): at most one map each a frame. Each one drawn takes
/// its new state.
pub fn plan(
    drawn: &mut [Option<Drawn>],
    halves: &[f32],
    d: Vec3,
    target: Vec3,
    eye: Vec3,
    all: bool,
) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (k, (slot, &half)) in drawn.iter_mut().zip(halves).enumerate() {
        let key = |dir: Vec3| {
            let (vp, centre) = matrix(dir, target, half);
            Key { dir, centre, vp }
        };
        let Some(c) = slot else {
            *slot = Some(Drawn { keys: [Some(key(d)), None], from: 0, t: 0.0, step: Vec3::ZERO, eye });
            out.push((k, 0));
            continue;
        };
        let f = c.first();
        let t = light_view(f.dir).transform_point3(target);
        let step = RECENTRE * half;
        let moved = all
            || (Vec2::new(t.x, t.y) - f.centre).abs().max_element() > step
            || c.eye.distance(eye) > step.max(EYE_STEP);
        let mut ahead = |c: &mut Drawn, layer: usize, dir: Vec3| {
            c.keys[layer] = Some(key(dir));
            out.push((k, layer));
        };
        let again = if moved { Follow::Again(c.step) } else { follow(c, d, turn(half)) };
        match again {
            Follow::Keep(t) => c.t = t,
            Follow::Ahead(s) => {
                c.step = s;
                ahead(c, 1 - c.from, held(f.dir + s));
            }
            Follow::Next => {
                let g = c.keys[1 - c.from].expect("Next follows a second keyframe").dir;
                let s = g - f.dir;
                c.step = s;
                c.from = 1 - c.from;
                ahead(c, 1 - c.from, held(g + s));
            }
            Follow::Again(s) => {
                c.step = s;
                c.from = 1 - c.from;
                c.keys[1 - c.from] = None;
                c.eye = eye;
                c.t = 0.0;
                ahead(c, c.from, d);
                continue;
            }
        }
        if !matches!(again, Follow::Keep(_)) {
            let (f, g) = (c.first().dir, c.keys[1 - c.from].map_or(c.first().dir, |g| g.dir));
            let e = g - f;
            c.t = ((d - f).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0);
        }
    }
    out
}

/// Whether an actor at `pos` with a box of `radius` lies wholly inside the characters' map `light_vp` covers
/// (char_matrix); the client keeps retail's shadow for the others. Near the edge the map's shadow has faded before
/// retail's comes back, so the two barely overlap.
pub fn covers(light_vp: Mat4, pos: Vec3, radius: f32) -> bool {
    let p = light_vp.project_point3(pos);
    let r = radius / CHAR_HALF;
    p.x.abs() + r < 1.0 && p.y.abs() + r < 1.0 && p.z > 0.0 && p.z < 1.0
}

/// A room light's travel direction with retail's silhouette rule (FUN_10033080, render/shadow.rs): a light under 60
/// degrees is held at 40.9 (y = sin(pi / 3) of the level length), so shadows keep the game's length. The world's y
/// points down (a light toward -y is above), so a light shining down travels toward +y.
pub fn sun_direction(dir: Vec3) -> Option<Vec3> {
    let d = dir.try_normalize()?;
    let h = (d.x * d.x + d.z * d.z).sqrt();
    if h < 1e-4 {
        return Some(Vec3::Y);
    }
    if d.y <= 0.0 || d.y.atan2(h) < 60f32.to_radians() {
        return Vec3::new(d.x, 0.866_025_4 * h, d.z).try_normalize();
    }
    Some(d)
}

/// The way to the light retail's silhouette falls from (FUN_100c94a0, render/shadow.rs `prep`) for a character at `at`
/// whose floor takes `floor` (table slot + 1, 0 none): of those of `lights` in range, the one weighing most by
/// 1 / (d^2 Att2) with Att2 = 1 / intensity (1 when unlit), else back against the zone's actor light `actor_dir`
/// (the direction it travels). One under the level (y down) is held at retail's (0.45, -0.9, 0).
pub fn toward_light(lights: &[super::lampshadow::Light], floor: [u8; 4], at: Vec3, actor_dir: Vec3) -> Vec3 {
    let mut best = 0.0;
    let mut to = Vec3::NEG_Y;
    for &s in floor.iter().filter(|s| **s != 0) {
        let Some(l) = lights.iter().find(|l| l.slot + 1 == s as u32) else { continue };
        let d = l.pos - at;
        let d2 = d.length_squared();
        if d2.sqrt() > l.range {
            continue;
        }
        let att2 = if l.intensity > 0.0 { 1.0 / l.intensity } else { 1.0 };
        let wt = 1.0 / (d2 * att2).max(1e-4);
        if wt > best {
            best = wt;
            to = d;
        }
    }
    if best == 0.0 && actor_dir.length_squared() > 0.0 {
        to = -actor_dir;
    }
    if to.y > 0.0 { Vec3::new(0.45, -0.9, 0.0) } else { to }
}

/// The room's light for the characters' map indoors, as retail's silhouette eases toward its light (FUN_10033080,
/// render/shadow.rs `prep`): the raw way to the light eased 0.04 a tick, held to 60 degrees, and the way used eased
/// again. So walking about a room the shadow turns from the room's lamp as retail's, never two of them, and never pops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomLight {
    raw: Vec3,
    dir: Vec3,
}

impl RoomLight {
    /// Settled on the way to the light `to` (toward_light), as on arriving.
    pub fn new(to: Vec3) -> Self {
        let raw = if to.length_squared() > 0.0 { to } else { Vec3::NEG_Y };
        Self { raw, dir: Self::nudged(Self::held(raw)) }
    }

    /// `ticks` (1/60 s) on toward `to`.
    pub fn step(&mut self, to: Vec3, ticks: f32) {
        let t = (ticks.max(0.0) * 0.04).min(1.0);
        self.raw += (to - self.raw) * t;
        let l = Self::held(self.raw);
        self.dir = Self::nudged(self.dir + (l - self.dir) * t);
    }

    /// The direction the light travels, for char_matrix.
    pub fn travel(&self) -> Vec3 {
        -self.dir
    }

    /// Retail's 60 degree rule on a way to the light (any length).
    fn held(l: Vec3) -> Vec3 {
        -sun_direction(-l).unwrap_or(Vec3::Y)
    }

    /// Retail's nudge of the way used off straight down (|x|, |z| < 0.01), unit length.
    fn nudged(l: Vec3) -> Vec3 {
        let l = if l.x.abs() < 0.01 && l.z.abs() < 0.01 { Vec3::new(0.01, l.y, l.z) } else { l };
        l.normalize()
    }
}

/// One character's room light indoors (RoomLight), kept per character as retail keeps a light state per silhouette
/// caster (render/shadow.rs `state`): each one's shadow falls from the lamp as seen from where it stands, so another
/// character walking about never turns it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomCaster {
    pub light: RoomLight,
    /// Whether its floor has had a point light to fall from.
    lamp_seen: bool,
}

impl RoomCaster {
    /// `this` `ticks` (1/60 s) on for a character at `at` on a floor taking `floor` (toward_light); a new one, `ticks`
    /// None, or the first time a lamp is found settles on its light. The room's lights and the floor come a moment
    /// after the room (the effects' first readback), so the shadow settles on the lamp instead of swinging over from
    /// the room's light.
    pub fn step(
        this: Option<Self>,
        lights: &[super::lampshadow::Light],
        floor: [u8; 4],
        at: Vec3,
        actor_dir: Vec3,
        ticks: Option<f32>,
    ) -> Self {
        let to = toward_light(lights, floor, at, actor_dir);
        let lamp = floor.iter().any(|&s| s != 0 && lights.iter().any(|l| l.slot + 1 == s as u32));
        match (this, ticks) {
            (Some(mut c), Some(t)) if c.lamp_seen || !lamp => {
                c.light.step(to, t);
                c
            }
            (c, _) => Self { light: RoomLight::new(to), lamp_seen: lamp || c.is_some_and(|c| c.lamp_seen) },
        }
    }
}

/// Indoors, the shear that casts a character along its own light `mine` though the characters' map is drawn along
/// `map` (both the directions they travel, falling: y > 0): each point moved across by its height over its floor at
/// `floor_y`, so that along `map` it lands on that floor where along `mine` it would. As (k.x, k.z, floor_y, 0) for the
/// pose's room row (zone.wgsl room_sheared); all zero when the two agree.
pub fn room_shear(map: Vec3, mine: Vec3, floor_y: f32) -> [f32; 4] {
    if mine == map || map.y <= 0.0 || mine.y <= 0.0 {
        return [0.0; 4];
    }
    let k = mine / mine.y - map / map.y;
    [k.x, k.z, floor_y, 0.0]
}

/// Point `p` through room_shear's `s`, as zone.wgsl room_sheared (the tests' copy).
#[cfg(test)]
fn room_sheared(p: Vec3, s: [f32; 4]) -> Vec3 {
    p + Vec3::new(s[0], 0.0, s[1]) * (s[2] - p.y)
}

/// How much of the shadow shows at Vana'diel `minute`: none at 6:00 and 18:00, when the light changes between sun
/// and moon, rising to full over the 45 minutes either side, so the change of direction is never seen.
pub fn twilight(minute: f32) -> f32 {
    let m = minute.rem_euclid(1440.0);
    let gap = |at: f32| {
        let d = (m - at).abs();
        d.min(1440.0 - d)
    };
    let f = |d: f32| {
        let t = (d / 45.0).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    f(gap(360.0)) * f(gap(1080.0))
}

/// How far under the horizon (the height of its direction) a light's last light ends (`two_lights`): about 3 degrees.
const DUSK: f32 = 0.05;

/// The two lights of bump mapping off (weather::Lighting::two) for the shader, each colour's w what the ground leaves of
/// it (applied after the windowed boost, which is not smooth: a colour under 0.8 is raised, one over it is not).
/// Retail lights the scenery with both the sun and the moon whatever their height, so at dawn the sun still under the
/// horizon lights the cliffs; the map holds the other light's shadows, which left those cliffs bright and unshadowed.
/// With Dynamic shadows on (`ground`; never a room's own data light), the ground shadows them all: a light fades out
/// over DUSK under the horizon.
pub fn two_lights(two: [Vec3; 4], ground: bool) -> [[f32; 4]; 4] {
    let left = |dir: Vec3| {
        let t = if ground { ((dir.y + DUSK) / DUSK).clamp(0.0, 1.0) } else { 1.0 };
        t * t * (3.0 - 2.0 * t)
    };
    let (sun, moon) = (left(two[0]), left(two[2]));
    [two[0].extend(1.0), two[1].extend(sun), two[2].extend(1.0), two[3].extend(moon)].map(|v| v.to_array())
}

/// The shaders' strength for a light of this colour at this twilight level (`twilight`): none for a dim light
/// (night, dusk).
pub fn strength(diffuse: Vec3, level: f32) -> f32 {
    let lum = diffuse.dot(Vec3::new(0.299, 0.587, 0.114));
    STRENGTH * ((lum - 0.05) / 0.25).clamp(0.0, 1.0) * level.clamp(0.0, 1.0)
}

/// Enhanced Graphics' Night Shadows Moonlit (config `night_shadows` 1): the share of the shadows' strength the moon
/// keeps. A moon bright enough to cast reaches full strength in `strength` (most towns' night light is luma 0.5 to
/// 0.6, over its 0.3), so without it the moon's shadows are as dark as the noon sun's.
pub const MOONLIT_SHARE: f32 = 0.6;

/// Moonlit's lamp fill: a shadow is gone where the lamps' light on a surface reaches this part of the light the
/// shadow takes (zone.wgsl lamp_fill), fading in from none without lamplight.
pub const FILL: f32 = 0.5;

/// Whether the zone's light at Vana'diel `minute` is the moon (18:00 to 6:00). The shadows' strength is 0 at the
/// change (`twilight`), so what turns on with it never steps.
pub fn night(minute: f32) -> bool {
    let m = minute.rem_euclid(1440.0);
    !(360.0..1080.0).contains(&m)
}

/// The share of the shadows' strength kept at night by Night Shadows `level` (0 As Day, 1 Moonlit); 1 by day.
pub fn night_share(level: u32, night: bool) -> f32 {
    if night && level > 0 { MOONLIT_SHARE } else { 1.0 }
}

/// How much of a point the world shadows cover, for the passes laid over the frame after the scenery (retail's
/// shadows, render/shadow.rs): zone.wgsl world_lit's taps, cascade blend and edge
/// fade without its strength, 0 lit (or the shadows off) to 1 wholly in a building's or tree's shade. The includer
/// declares `wsh: WorldShadowU`, `wsh_map0`, `wsh_map1` (texture_depth_2d_array, a cascade's two keyframes) and
/// `wsh_cmp` (sampler_comparison) at its own bindings.
pub const COVER_WGSL: &str = r#"
struct WorldShadowU {
    vp0: mat4x4<f32>,
    vp1: mat4x4<f32>,
    info: vec4<f32>,
    misc: vec4<f32>,
    cvp: mat4x4<f32>,
    chars: vec4<f32>,
    vp0b: mat4x4<f32>,
    vp1b: mat4x4<f32>,
    keys: vec4<f32>,
    nvp: mat4x4<f32>,
    near: vec4<f32>,
    fill: vec4<f32>,
};

fn world_pcf0(lp: vec3<f32>, layer: i32) -> f32 {
    let uv = vec2<f32>(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
    let t = 0.75 * wsh.misc.x;
    return 0.25 * (textureSampleCompareLevel(wsh_map0, wsh_cmp, uv + vec2<f32>(-t, -t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map0, wsh_cmp, uv + vec2<f32>(t, -t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map0, wsh_cmp, uv + vec2<f32>(-t, t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map0, wsh_cmp, uv + vec2<f32>(t, t), layer, lp.z));
}

fn world_pcf1(lp: vec3<f32>, layer: i32) -> f32 {
    let uv = vec2<f32>(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
    let t = 0.75 * wsh.misc.x;
    return 0.25 * (textureSampleCompareLevel(wsh_map1, wsh_cmp, uv + vec2<f32>(-t, -t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map1, wsh_cmp, uv + vec2<f32>(t, -t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map1, wsh_cmp, uv + vec2<f32>(-t, t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map1, wsh_cmp, uv + vec2<f32>(t, t), layer, lp.z));
}

// A cascade's lookup of point `q` through its keyframes, mixed by the sun's progress: x the lit share (`out` where
// the point lies outside the map), y its reach (max |x|, |y| in the map).
fn world_key0(q: vec3<f32>, out: f32) -> vec2<f32> {
    let layer = i32(wsh.keys.z);
    let a = wsh.vp0 * vec4<f32>(q, 1.0);
    var r = vec2<f32>(out, max(abs(a.x), abs(a.y)));
    if (r.y < 1.0 && a.z > 0.0 && a.z < 1.0) {
        r.x = world_pcf0(a.xyz, layer);
    }
    if (wsh.keys.x > 0.0) {
        let b = wsh.vp0b * vec4<f32>(q, 1.0);
        var rb = vec2<f32>(out, max(abs(b.x), abs(b.y)));
        if (rb.y < 1.0 && b.z > 0.0 && b.z < 1.0) {
            rb.x = world_pcf0(b.xyz, 1 - layer);
        }
        r = mix(r, rb, wsh.keys.x);
    }
    return r;
}

fn world_key1(q: vec3<f32>, out: f32) -> vec2<f32> {
    let layer = i32(wsh.keys.w);
    let a = wsh.vp1 * vec4<f32>(q, 1.0);
    var r = vec2<f32>(out, max(abs(a.x), abs(a.y)));
    if (r.y < 1.0 && a.z > 0.0 && a.z < 1.0) {
        r.x = world_pcf1(a.xyz, layer);
    }
    if (wsh.keys.y > 0.0) {
        let b = wsh.vp1b * vec4<f32>(q, 1.0);
        var rb = vec2<f32>(out, max(abs(b.x), abs(b.y)));
        if (rb.y < 1.0 && b.z > 0.0 && b.z < 1.0) {
            rb.x = world_pcf1(b.xyz, 1 - layer);
        }
        r = mix(r, rb, wsh.keys.y);
    }
    return r;
}

fn world_near(vp: mat4x4<f32>, layer: i32, q: vec3<f32>, far: f32) -> f32 {
    let a = vp * vec4<f32>(q, 1.0);
    let k = smoothstep(0.85, 0.98, max(abs(a.x), abs(a.y)));
    var near = far;
    if (k < 1.0 && a.z > 0.0 && a.z < 1.0) {
        near = world_pcf0(a.xyz, layer);
    }
    return mix(near, far, k);
}

fn world_cover(p: vec3<f32>, n: vec3<f32>) -> f32 {
    if (wsh.info.x <= 0.0) {
        return 0.0;
    }
    let q0 = p + n * wsh.info.z;
    var s = 1.0;
    var fade = 1.0;
    if (wsh.info.y < 1.5) {
        let r0 = world_key0(q0, 1.0);
        s = r0.x;
        fade = 1.0 - smoothstep(0.8, 0.98, r0.y);
    } else {
        let r1 = world_key1(p + n * wsh.info.w, 1.0);
        let layer = i32(wsh.keys.z);
        s = world_near(wsh.vp0, layer, q0, r1.x);
        if (wsh.keys.x > 0.0) {
            s = mix(s, world_near(wsh.vp0b, 1 - layer, q0, r1.x), wsh.keys.x);
        }
        fade = 1.0 - smoothstep(0.8, 0.98, r1.y);
    }
    return (1.0 - s) * fade;
}
"#;

/// zone.wgsl's WorldShadowU.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Params {
    vp0: [[f32; 4]; 4],
    vp1: [[f32; 4]; 4],
    info: [f32; 4],
    misc: [f32; 4],
    cvp: [[f32; 4]; 4],
    chars: [f32; 4],
    vp0b: [[f32; 4]; 4],
    vp1b: [[f32; 4]; 4],
    keys: [f32; 4],
    nvp: [[f32; 4]; 4],
    near: [f32; 4],
    /// Lamp fill (Night Shadows Moonlit at night): x 1 on, y FILL. z: a screen pixel's size at one unit from the eye in
    /// the characters' map's uv (with_pixel; 0 none), which widens its taps where a pixel covers more than they do; w:
    /// the penumbra's width in that uv a unit from its caster (with_pixel; 0 none).
    fill: [f32; 4],
    /// Cloud shadows (render/clouds.rs Sky::shadow): x strength (0 = off), y noise units per world unit, zw the
    /// noise's offset; then the field's level, edge width, overcast deck and slow change.
    cloud: [f32; 4],
    cloud_shape: [f32; 4],
    /// x: a pixel's angle (radians), for the far ground's blur; y: the field's mean shade (clouds::shadow_mean).
    cloud_view: [f32; 4],
}

impl Params {
    /// The cascades' matrices and half sides at `strength` (0 = off), cast by a light travelling along `dir`, and the
    /// characters' map (its matrix, size, strength and whether a room's fixed light casts it; None = off).
    pub fn new(cascades: &[(Mat4, f32)], strength: f32, dir: Vec3, chars: Option<(Mat4, u32, f32, bool)>) -> Self {
        let dir = dir.normalize_or_zero();
        let vp = |k: usize| cascades.get(k).map_or(Mat4::IDENTITY, |c| c.0).to_cols_array_2d();
        let off = |k: usize| cascades.get(k).map_or(0.0, |c| OFFSET_TEXELS * 2.0 * c.1 / SIZE as f32);
        let on = !cascades.is_empty() && strength > 0.0;
        let (cvp, chars) = match chars.filter(|c| c.2 > 0.0) {
            Some((m, size, st, room)) => {
                let size = size.max(1) as f32;
                let texel = 2.0 * CHAR_HALF / size;
                let offset = (OFFSET_TEXELS * texel).max(CHAR_MIN_OFFSET);
                (m, [st, offset, if room { 1.0 } else { 0.0 }, 0.75 / size])
            }
            None => (Mat4::IDENTITY, [0.0; 4]),
        };
        Self {
            vp0: vp(0),
            vp1: vp(1),
            info: [if on { strength } else { 0.0 }, cascades.len() as f32, off(0), off(1)],
            misc: [1.0 / SIZE as f32, dir.x, dir.y, dir.z],
            cvp: cvp.to_cols_array_2d(),
            chars,
            vp0b: vp(0),
            vp1b: vp(1),
            keys: [0.0; 4],
            nvp: Mat4::IDENTITY.to_cols_array_2d(),
            near: [0.0; 4],
            fill: [0.0; 4],
            cloud: [0.0; 4],
            cloud_shape: [0.0; 4],
            cloud_view: [0.0; 4],
        }
    }

    /// The cloud shadows (clouds::Sky::shadow, then a pixel's angle) where the scenery's shadows are on; None = off.
    pub fn with_cloud(mut self, cloud: Option<[[f32; 4]; 3]>) -> Self {
        if let Some([c, shape, view]) = cloud.filter(|_| self.info[0] > 0.0) {
            (self.cloud, self.cloud_shape, self.cloud_view) = (c, shape, view);
        }
        self
    }

    /// The lamps fill the shadows (zone.wgsl lamp_fill) when `on`.
    pub fn with_fill(mut self, on: bool) -> Self {
        (self.fill[0], self.fill[1]) = if on { (1.0, FILL) } else { (0.0, 0.0) };
        self
    }

    /// A screen pixel's size at one unit from the eye (world units; 0 unknown) for the characters' map's taps
    /// (zone.wgsl chars_lit_sheared): where a pixel covers more of the map than its taps reach, they spread over it,
    /// so thin cut-out casters (a decoration's needles, garlands and lace) shade it by how much of it they cover
    /// instead of dotting it with whichever texels the taps happen to hit (speckles that crawl as anything moves).
    pub fn with_pixel(mut self, pixel: f32) -> Self {
        (self.fill[2], self.fill[3]) = if self.chars[0] > 0.0 {
            (pixel.max(0.0) / (2.0 * CHAR_HALF), SUN_SPREAD / (2.0 * CHAR_HALF))
        } else {
            (0.0, 0.0)
        };
        self
    }

    /// Our own character's near map (its matrix, half side and size) beside the characters' map; None = off.
    pub fn with_near(mut self, near: Option<(Mat4, f32, u32)>) -> Self {
        if let Some((m, half, size)) = near.filter(|_| self.chars[0] > 0.0) {
            let size = size.max(1) as f32;
            self.nvp = m.to_cols_array_2d();
            let texel = 2.0 * half / size;
            let offset = (OFFSET_TEXELS * texel).max(CHAR_MIN_OFFSET);
            self.near = [1.0, offset, 0.0, (0.75 * texel).max(NEAR_SPREAD) / (2.0 * half)];
        }
        self
    }

    /// Each cascade's second keyframe (its matrix), the sun's progress toward it (0 = the first alone) and the layer
    /// of its first: zone.wgsl world_lit mixes the two.
    pub fn keyed(mut self, keys: &[(Mat4, f32, usize)]) -> Self {
        for (k, &(vp, t, from)) in keys.iter().enumerate().take(2) {
            let vp = vp.to_cols_array_2d();
            if k == 0 {
                self.vp0b = vp;
            } else {
                self.vp1b = vp;
            }
            self.keys[k] = t;
            self.keys[2 + k] = from as f32;
        }
        self
    }
}

/// The globals' world shadow bindings (zone.wgsl bindings 6..9, 11 and 14) as they stand when the shadows are off: a
/// zero uniform, a 1 x 1 map of two layers for both cascades and a 1 x 1 map for the characters' and the near one. The scenery's own depth
/// pass binds these too (its map can't be bound while drawn into).
pub struct Off {
    pub uniform: wgpu::Buffer,
    pub map: wgpu::TextureView,
    pub maps: wgpu::TextureView,
    pub cmp: wgpu::Sampler,
    /// The cloud shadows' noise until the sky clouds make theirs (1 x 1, never read: their strength is 0), and the
    /// repeating sampler they read it with.
    pub cloud: wgpu::TextureView,
    pub cloud_samp: wgpu::Sampler,
}

impl Off {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("world shadow (off)"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        // Mapped at creation: zeroed.
        uniform.unmap();
        let maps = keyframes(device, 1, "world shadow (off)").0;
        let cloud = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("cloud shadow (off)"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let cloud_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cloud shadow"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Self {
            uniform,
            map: map(device, 1, "world shadow (off)"),
            maps,
            cmp: compare_sampler(device),
            cloud,
            cloud_samp,
        }
    }
}

/// The globals layout's world shadow entries (bindings 6..9, 11 the characters' map and 14 the near one).
pub fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 8] {
    let depth = |binding, view_dimension| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension,
            multisampled: false,
        },
        count: None,
    };
    let array = wgpu::TextureViewDimension::D2Array;
    [
        wgpu::BindGroupLayoutEntry {
            binding: 6,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64),
            },
            count: None,
        },
        depth(7, array),
        depth(8, array),
        wgpu::BindGroupLayoutEntry {
            binding: 9,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
            count: None,
        },
        depth(11, wgpu::TextureViewDimension::D2),
        depth(14, wgpu::TextureViewDimension::D2),
        // Cloud shadows: the sky clouds' noise (render/clouds.rs) and a repeating sampler for it.
        wgpu::BindGroupLayoutEntry {
            binding: 16,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 17,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ]
}

fn map(device: &wgpu::Device, size: u32, label: &str) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// A cascade's two keyframe maps: two layers of one texture, the array view the shaders sample and each layer's view
/// a depth pass draws into.
fn keyframes(device: &wgpu::Device, size: u32, label: &str) -> (wgpu::TextureView, [wgpu::TextureView; 2]) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 2 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: super::DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let all = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let layer = |k| {
        texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: k,
            array_layer_count: Some(1),
            ..Default::default()
        })
    };
    (all, [layer(0), layer(1)])
}

/// Lit where the point is no deeper than the map (LessEqual), filtered over the four texels.
fn compare_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("world shadow compare"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    })
}

/// The Dynamic shadows at a level: the cascades' maps, the characters' map, the shaders' uniform, the depth passes'
/// matrices (group 3 of the silhouette layout, 256 bytes a map: the cascades' keyframes, then the characters' at
/// CHAR_SLOT and the near one's at NEAR_SLOT) and the cache (behind a lock: the renderer draws through `&self`).
pub struct WorldShadow {
    pub level: u32,
    /// Each cascade's two keyframes as the shaders sample them, and each layer as a depth pass draws it.
    pub maps: Vec<wgpu::TextureView>,
    pub layers: Vec<[wgpu::TextureView; 2]>,
    /// The characters' map, drawn every frame (char_size(level) a side).
    pub chars: wgpu::TextureView,
    pub char_size: u32,
    /// Our own character's near map and its size (near_size(level) a side; None at Low).
    pub near: Option<(wgpu::TextureView, u32)>,
    pub uniform: wgpu::Buffer,
    pub matrix: wgpu::Buffer,
    pub matrix_group: wgpu::BindGroup,
    state: std::sync::Mutex<State>,
}

#[derive(Default)]
struct State {
    drawn: Vec<Option<Drawn>>,
    /// What was shown when the maps were drawn (ZoneRenderer::shown_key); a change draws them all again.
    shown: u64,
    /// Whether door parts were moving at the last frame: their final pose is drawn once more after they stop.
    moving: bool,
    /// The last frame's strength and how many cascades it drew (the diagnostics and the benchmark).
    strength: f32,
    redrawn: usize,
    /// This frame's characters' map (matrix, strength, cast by a room's fixed light), set before `set` writes the
    /// uniform.
    chars: Option<(Mat4, f32, bool)>,
    /// This frame's near map (matrix, half side), None while it is off.
    near: Option<(Mat4, f32)>,
    /// Whether the lamps fill the shadows this frame (Night Shadows Moonlit at night).
    fill: bool,
    /// A screen pixel's size at one unit from the eye this frame (world units), for `set`'s uniform.
    pixel: f32,
    /// This frame's cloud shadows (clouds::Sky::shadow), None while they are off.
    cloud: Option<[[f32; 4]; 3]>,
}

impl WorldShadow {
    pub fn new(gpu: &Gpu, sil_layout: &wgpu::BindGroupLayout, level: u32) -> Self {
        let device = &gpu.device;
        let n = halves(level).len();
        let (maps, layers) = (0..n)
            .map(|k| keyframes(device, SIZE, if k == 0 { "world shadow near" } else { "world shadow far" }))
            .unzip();
        let char_size = char_size(level).min(gpu.max_texture_2d);
        let chars = map(device, char_size, "character shadow");
        let near_size = near_size(level).min(gpu.max_texture_2d);
        let near = (near_size > 0).then(|| (map(device, near_size, "near character shadow"), near_size));
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("world shadow"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        uniform.unmap();
        let matrix = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("world shadow matrices"),
            size: 256 * (NEAR_SLOT + 1),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let matrix_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("world shadow matrices"),
            layout: sil_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &matrix,
                    offset: 0,
                    size: wgpu::BufferSize::new(64),
                }),
            }],
        });
        let state = State { drawn: vec![None; n], ..Default::default() };
        let state = std::sync::Mutex::new(state);
        Self { level, maps, layers, chars, char_size, near, uniform, matrix, matrix_group, state }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The second cascade's map, or the first's where there is one only (the shader never reads it then).
    pub fn far(&self) -> &wgpu::TextureView {
        self.maps.last().unwrap_or(&self.maps[0])
    }

    /// The keyframe maps to draw this frame (cascade, layer, matrix) for light direction `d` around `target`: plan()'s,
    /// every cascade's when `all`, what is shown (`shown`) changed, door parts are `moving` or just stopped. Their
    /// matrices are written for the depth pass (at `slot`).
    #[allow(clippy::too_many_arguments)]
    pub fn stale(
        &self,
        gpu: &Gpu,
        d: Vec3,
        target: Vec3,
        eye: Vec3,
        all: bool,
        shown: u64,
        moving: bool,
    ) -> Vec<(usize, usize, Mat4)> {
        let mut s = self.state();
        let all = all || s.shown != shown || moving || s.moving;
        s.shown = shown;
        s.moving = moving;
        let out: Vec<(usize, usize, Mat4)> = plan(&mut s.drawn, halves(self.level), d, target, eye, all)
            .into_iter()
            .filter_map(|(k, j)| Some((k, j, s.drawn[k]?.keys[j]?.vp)))
            .collect();
        for &(k, j, vp) in &out {
            let at = Self::slot(k, j) as u64;
            super::Put::put(&gpu.queue, &self.matrix, at, bytemuck::cast_slice(&vp.to_cols_array()));
        }
        s.redrawn = out.len();
        out
    }

    /// Whether every cascade has been drawn (a map the shaders can keep reading while a sub-area uploads).
    pub fn drawn(&self) -> bool {
        self.state().drawn.iter().all(Option::is_some)
    }

    /// The characters' map for this frame: its matrix written for the depth pass (at `char_offset`), and with its
    /// strength and whether a room's fixed light casts it, for `set`'s uniform; None leaves it off.
    pub fn set_chars(&self, gpu: &Gpu, chars: Option<(Mat4, f32, bool)>) {
        if let Some((m, _, _)) = chars {
            super::Put::put(
                &gpu.queue,
                &self.matrix,
                Self::char_offset() as u64,
                bytemuck::cast_slice(&m.to_cols_array()),
            );
        }
        self.state().chars = chars;
    }

    /// Our own character's near map for this frame (its matrix, written for the depth pass at `near_offset`, and half
    /// side), for `set`'s uniform; None leaves it off.
    pub fn set_near(&self, gpu: &Gpu, near: Option<(Mat4, f32)>) {
        if let Some((m, _)) = near {
            super::Put::put(
                &gpu.queue,
                &self.matrix,
                Self::near_offset() as u64,
                bytemuck::cast_slice(&m.to_cols_array()),
            );
        }
        self.state().near = near;
    }

    /// Whether the lamps fill the shadows this frame (Night Shadows Moonlit at night), for `set`'s uniform.
    pub fn set_fill(&self, on: bool) {
        self.state().fill = on;
    }

    /// The size of a screen pixel at one unit from the eye this frame (Params::with_pixel), for `set`'s uniform.
    pub fn set_pixel(&self, pixel: f32) {
        self.state().pixel = pixel;
    }

    /// This frame's cloud shadows (clouds::Sky::shadow, then a pixel's angle), for `set`'s uniform; None leaves them
    /// off.
    pub fn set_cloud(&self, cloud: Option<[[f32; 4]; 3]>) {
        self.state().cloud = cloud;
    }

    /// A keyframe map's dynamic offset into the matrices' group (cascade `k`, layer `j`).
    pub fn slot(k: usize, j: usize) -> u32 {
        256 * (2 * k + j) as u32
    }

    /// The characters' map's dynamic offset into the matrices' group.
    pub fn char_offset() -> u32 {
        (256 * CHAR_SLOT) as u32
    }

    /// The near map's dynamic offset into the matrices' group.
    pub fn near_offset() -> u32 {
        (256 * NEAR_SLOT) as u32
    }

    /// Writes the shaders' uniform for this frame at `strength` (0 = off), the light travelling along `dir`, with the
    /// characters' maps `set_chars` and `set_near` left.
    pub fn set(&self, gpu: &Gpu, strength: f32, dir: Vec3) {
        let mut s = self.state();
        let cascades: Vec<(Mat4, f32)> =
            s.drawn.iter().zip(halves(self.level)).map_while(|(d, &h)| d.map(|d| (d.first().vp, h))).collect();
        // The second keyframe once drawn, else the first alone.
        let keys: Vec<(Mat4, f32, usize)> = s
            .drawn
            .iter()
            .flatten()
            .map(|d| match d.keys[1 - d.from] {
                Some(g) => (g.vp, d.t, d.from),
                None => (d.first().vp, 0.0, d.from),
            })
            .collect();
        let strength = if cascades.len() == self.maps.len() { strength } else { 0.0 };
        if strength <= 0.0 {
            s.redrawn = 0;
        }
        s.strength = strength;
        let chars = s.chars.map(|(m, st, room)| (m, self.char_size, st, room));
        let near = s.near.zip(self.near.as_ref()).map(|((m, half), (_, size))| (m, half, *size));
        super::Put::put(
            &gpu.queue,
            &self.uniform,
            0,
            bytemuck::bytes_of(
                &Params::new(&cascades, strength, dir, chars)
                    .keyed(&keys)
                    .with_near(near)
                    .with_fill(s.fill)
                    .with_pixel(s.pixel)
                    .with_cloud(s.cloud),
            ),
        );
    }

    /// This frame's strength and the cascades it drew.
    pub fn stats(&self) -> (f32, usize) {
        let s = self.state();
        (s.strength, s.redrawn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_holds_a_low_sun() {
        // Below the horizon (travelling up): none.
        assert!(direction(Vec3::new(1.0, -0.2, 0.0)).is_none());
        assert!(direction(Vec3::ZERO).is_none());
        assert_eq!(direction(Vec3::new(0.0, 3.0, 0.0)), Some(Vec3::Y));
        let low = direction(Vec3::new(1.0, 0.05, 0.0)).unwrap();
        assert!((low.y.atan2(low.x).to_degrees() - MIN_ELEVATION).abs() < 0.01, "{low}");
        let high = Vec3::new(0.3, 1.0, 0.1).normalize();
        assert!((direction(high).unwrap() - high).length() < 1e-6);
    }

    #[test]
    fn matrix_frames_the_target() {
        let d = direction(Vec3::new(0.4, 1.0, -0.2)).unwrap();
        let target = Vec3::new(-120.0, 8.0, 300.0);
        let (vp, _) = matrix(d, target, 40.0);
        let c = vp.project_point3(target);
        assert!(c.x.abs() < 0.01 && c.y.abs() < 0.01 && c.z > 0.0 && c.z < 1.0, "{c}");
        // A point toward the light is nearer.
        assert!(vp.project_point3(target - d * 10.0).z < c.z);
        // 40 units across the light lands at the map's edge.
        let side = light_view(d).inverse().transform_vector3(Vec3::X);
        assert!((vp.project_point3(target + side * 40.0).x - 1.0).abs() < 0.01);
    }

    /// The characters' map: the level's size, centred on the target and CHAR_HALF to its edge across the light, the
    /// same light view as the cascades' (so both fall the same way), and its uniform part on only with a strength.
    #[test]
    fn char_map_frames_the_target() {
        assert_eq!([0, 1, 2, 3, 9].map(char_size), [1024, 1024, 2048, 4096, 4096]);
        let d = direction(Vec3::new(0.4, 1.0, -0.2)).unwrap();
        let target = Vec3::new(-120.0, 8.0, 300.0);
        let m = char_matrix(d, target, 2048);
        let c = m.project_point3(target);
        assert!(c.x.abs() < 0.01 && c.y.abs() < 0.01 && c.z > 0.0 && c.z < 1.0, "{c}");
        // A caster a body's height above the target, toward the light, is nearer the light.
        assert!(m.project_point3(target - d * 2.0).z < c.z);
        let side = light_view(d).inverse().transform_vector3(Vec3::X);
        assert!((m.project_point3(target + side * CHAR_HALF).x - 1.0).abs() < 0.01);
        // The cascades' light view: a point off the target lands on the same side in both.
        let (w, _) = matrix(d, target, 40.0);
        let p = target + side * 4.0 + Vec3::Z * 3.0;
        let (a, b) = (m.project_point3(p), w.project_point3(p));
        assert!(a.x.signum() == b.x.signum() && a.y.signum() == b.y.signum(), "{a} {b}");
        let on = Params::new(&[(w, 40.0)], 0.85, d, Some((m, 2048, 0.6, false)));
        assert_eq!(on.cvp, m.to_cols_array_2d());
        assert_eq!((on.chars[0], on.chars[2]), (0.6, 0.0));
        // Cast by a room's fixed light: the shaders' flat indoor part (zone.wgsl room_lit), the rest alike.
        let room = Params::new(&[], 0.0, d, Some((m, 2048, 0.6, true)));
        assert_eq!((room.info[0], room.chars[0], room.chars[2]), (0.0, 0.6, 1.0));
        assert_eq!((room.chars[1], room.chars[3]), (on.chars[1], on.chars[3]));
        // At least CHAR_MIN_OFFSET however fine the map (High's); Medium's and Low's texels go past it.
        assert!((on.chars[1] - OFFSET_TEXELS * 2.0 * CHAR_HALF / 2048.0).abs() < 1e-6);
        assert!((on.chars[3] - 0.75 / 2048.0).abs() < 1e-7);
        let high = Params::new(&[(w, 40.0)], 0.85, d, Some((m, 4096, 0.6, false)));
        assert_eq!(high.chars[1], CHAR_MIN_OFFSET);
        let low = Params::new(&[(w, 40.0)], 0.85, d, Some((m, 1024, 0.6, false)));
        assert!((low.chars[1] - OFFSET_TEXELS * 2.0 * CHAR_HALF / 1024.0).abs() < 1e-6);
        assert!((low.chars[3] - 0.75 / 1024.0).abs() < 1e-7);
        // Off: zeros, which zone.wgsl chars_lit reads as lit.
        assert_eq!(Params::new(&[(w, 40.0)], 0.85, d, None).chars, [0.0; 4]);
    }

    /// The near map's side: the body's radius with room, in steps, none at Low, for a body without a box or a huge one.
    #[test]
    fn near_map_fits_the_body() {
        assert_eq!([0, 1, 2, 3, 9].map(near_size), [0, 0, 1024, 2048, 2048]);
        assert_eq!(near_half(0.2), Some(NEAR_MIN));
        assert_eq!(near_half(1.6), Some(2.5));
        assert_eq!(near_half(NEAR_MAX / NEAR_ROOM), Some(NEAR_MAX));
        for r in [NEAR_MAX, f32::NAN, f32::INFINITY] {
            assert_eq!(near_half(r), None, "{r}");
        }
        assert_eq!(focus(std::iter::empty()), None);
        // A box's centre and its corners' distance, however it is turned.
        let corner = |k: usize| Vec3::new([-1.0, 1.0][k & 1], [-2.0, 0.0][k >> 1 & 1], [-0.5, 0.5][k >> 2]);
        for yaw in [0.0, 0.7, 2.0] {
            let m = Mat4::from_translation(Vec3::new(5.0, 3.0, -4.0)) * Mat4::from_rotation_y(yaw);
            let (c, r) = focus((0..8).map(|k| m.transform_point3(corner(k)))).unwrap();
            assert!((c - Vec3::new(5.0, 2.0, -4.0)).length() < 1e-5, "{c}");
            assert!((r - 1.5).abs() < 1e-5, "{r}");
        }
        // Its uniform part: finer than the characters', off without it.
        let d = direction(Vec3::new(0.4, 1.0, -0.2)).unwrap();
        let (big, near) = (char_matrix(d, Vec3::ZERO, 2048), near_matrix(d, Vec3::ZERO, 2.0, 1024));
        let p = Params::new(&[], 0.0, d, Some((big, 2048, 0.6, false)));
        assert_eq!(p.near, [0.0; 4]);
        assert_eq!(p.with_near(None).near, [0.0; 4]);
        let on = p.with_near(Some((near, 2.0, 1024)));
        assert_eq!((on.nvp, on.near[0], on.near[1]), (near.to_cols_array_2d(), 1.0, CHAR_MIN_OFFSET));
        assert!((on.near[3] - NEAR_SPREAD / 4.0).abs() < 1e-7);
        assert!(on.near[3] * 4.0 < on.chars[3] * 2.0 * CHAR_HALF);
        // Nothing of it without the characters' map.
        assert_eq!(Params::new(&[], 0.0, d, None).with_near(Some((near, 2.0, 1024))).near, [0.0; 4]);
    }

    /// The characters' map keeps the near casters outside the near map alone: the erased square holds every texel well
    /// inside it and none outside, and there is none where the two don't meet.
    #[test]
    fn near_square_lies_inside_the_near_map() {
        let d = direction(Vec3::new(0.4, 1.0, -0.2)).unwrap();
        let (target, size) = (Vec3::new(-120.0, 8.0, 300.0), 256u32);
        let big = char_matrix(d, target, size);
        let side = light_view(d).inverse().transform_vector3(Vec3::X);
        let inv = big.inverse();
        // Centred, off centre, over the edge.
        for off in [0.0, 7.0, CHAR_HALF] {
            let near = near_matrix(d, target + side * off, 2.5, 1024);
            let [rx, ry, w, h] = near_square(big, near, size).expect("the two meet");
            let texel = 2.0 / size as f32;
            for y in 0..size {
                for x in 0..size {
                    let erased = x >= rx && x < rx + w && y >= ry && y < ry + h;
                    let ndc = Vec3::new((x as f32 + 0.5) * texel - 1.0, 1.0 - (y as f32 + 0.5) * texel, 0.5);
                    let n = near.project_point3(inv.project_point3(ndc));
                    let reach = n.x.abs().max(n.y.abs());
                    // The near map's side is 40 of this map's texels: its inner four fifths is past the overlap.
                    assert!(reach <= 1.0 || !erased, "off {off}: {x}, {y}");
                    assert!(reach >= 0.8 || erased, "off {off}: {x}, {y}");
                }
            }
        }
        assert_eq!(near_square(big, near_matrix(d, target + side * 40.0, 2.5, 1024), size), None);
    }

    /// The cascades each draw when theirs is stale: the target past a quarter of its half side, the eye past its step.
    #[test]
    fn plan_draws_only_when_stale() {
        let h = halves(2);
        let mut drawn = vec![None; h.len()];
        let d = direction(Vec3::new(0.3, 1.0, 0.2)).unwrap();
        let t = Vec3::new(10.0, 0.0, 10.0);
        let mut plan = |t: Vec3, eye: Vec3, all: bool| -> Vec<usize> {
            plan(&mut drawn, h, d, t, eye, all).into_iter().map(|(k, _)| k).collect()
        };
        assert_eq!(plan(t, t, false), vec![0, 1]);
        assert!(plan(t, t, false).is_empty());
        // A small step: nothing; past a quarter of the near half side (5 units), the near one only.
        assert!(plan(t + Vec3::new(2.0, 0.0, 0.0), t + Vec3::new(2.0, 0.0, 0.0), false).is_empty());
        assert_eq!(plan(t + Vec3::new(9.0, 0.0, 9.0), t + Vec3::new(9.0, 0.0, 9.0), false), vec![0]);
        // Past the far one's quarter (20 units) both.
        assert_eq!(plan(t + Vec3::new(40.0, 0.0, 40.0), t + Vec3::new(40.0, 0.0, 40.0), false), vec![0, 1]);
        let t = t + Vec3::new(40.0, 0.0, 40.0);
        assert_eq!(plan(t, t, true), vec![0, 1]);
        // Each cascade keeps the eye it was drawn from: a near-only redraw doesn't move the far one's, so an orbit
        // that takes the eye past the far map's step (20) from where it was drawn redraws it.
        let eye0 = t;
        assert_eq!(plan(t + Vec3::X * 8.0, eye0 + Vec3::X * 3.0, false), vec![0]);
        assert!(plan(t + Vec3::X * 8.0, eye0 + Vec3::X * 7.0, false).is_empty());
        assert_eq!(plan(t + Vec3::X * 8.0, eye0 + Vec3::new(7.0, 0.0, 21.0), false), vec![0, 1]);
    }

    /// Each cascade's keyframes are a turn apart in step with its texels: an edge fades across about as many of the
    /// cascade's texels as across the far cascade's, and at the sun's pace (0.25 degrees a game
    /// minute, 2.4 s) no cascade draws a keyframe more often than every half second (one flash a second at most).
    #[test]
    fn keyframe_turns_follow_the_texels() {
        let deg = |r: f32| r.to_degrees();
        assert!((deg(turn(80.0)) - 0.2).abs() < 1e-4);
        assert!((deg(turn(40.0)) - 0.1).abs() < 1e-4);
        assert!((deg(turn(20.0)) - 0.06).abs() < 1e-4);
        for &half in halves(1).iter().chain(halves(2)) {
            let secs = deg(turn(half)) / (0.25 / 2.4);
            assert!(secs >= 0.5, "{half}: a keyframe every {secs} s");
            // The fade in texels against the far cascade's (MIN_TURN holds the near one a little wider).
            let texels = |h: f32| turn(h) / (2.0 * h / SIZE as f32);
            assert!(texels(half) <= texels(80.0) * 1.25, "{half}");
        }
    }

    /// Smooth sun: the second keyframe is drawn once the sun is seen moving, the shaders' progress follows it (half way
    /// at half a step), the second becomes the first as the sun reaches it with one map drawn ahead, and a jump or a
    /// turn back draws the first again from the sun.
    #[test]
    fn keyframes_follow_the_sun() {
        let h = halves(1);
        let full = super::turn(h[0]);
        let mut drawn = vec![None; h.len()];
        // In the x / y plane, as the sun travels (weather.rs sun_moon): a turn about z is its path.
        let d0 = direction(Vec3::new(0.3, 1.0, 0.0)).unwrap();
        let turn = |deg: f32| Mat4::from_rotation_z(deg.to_radians()).transform_vector3(d0);
        let t = Vec3::new(10.0, 0.0, 10.0);
        let mut at = |deg: f32| {
            let out = plan(&mut drawn, h, turn(deg), t, t, false);
            (out, drawn[0].unwrap())
        };
        let step = full.to_degrees();
        assert_eq!(at(0.0).0, vec![(0, 0)]);
        // Under a sixteenth of a step: the first alone.
        let (out, c) = at(step / 32.0);
        assert!(out.is_empty() && c.t == 0.0 && c.keys[1].is_none());
        // Seen moving: the second drawn a whole step on, the progress from the motion so far.
        let (out, c) = at(step / 8.0);
        assert_eq!(out, vec![(0, 1)]);
        let g = c.keys[1].unwrap().dir;
        assert!((g.angle_between(d0) - full).abs() < full * 0.02, "{}", g.angle_between(d0));
        assert!((g.angle_between(turn(step)) < full * 0.02), "the second keyframe lies on the sun's path");
        assert!((c.t - 0.125).abs() < 0.02, "{}", c.t);
        let (out, c) = at(step / 2.0);
        assert!(out.is_empty());
        assert!((c.t - 0.5).abs() < 0.02, "half way: {}", c.t);
        // The sun reaches the second: it becomes the first, the next drawn into the old first's layer.
        let (out, c) = at(step * 1.25);
        assert_eq!((out, c.from), (vec![(0, 0)], 1));
        assert!((c.keys[0].unwrap().dir.angle_between(turn(step * 2.0))) < full * 0.05);
        assert!((c.t - 0.25).abs() < 0.05, "{}", c.t);
        // Many steps on, one map a step.
        let mut maps = 0;
        for k in 6..=40 {
            let (out, c) = at(step * k as f32 / 4.0);
            assert!(out.len() <= 1 && c.t >= 0.0 && c.t <= 1.0);
            maps += out.len();
        }
        assert_eq!(maps, 9);
        // A jump (the clock set, a zone's light after night): the first drawn again from the sun, nothing ahead.
        let (out, c) = at(30.0);
        assert_eq!(out.len(), 1);
        assert_eq!((c.t, c.keys[1 - c.from], c.step), (0.0, None, Vec3::ZERO));
        assert!(c.first().dir.angle_between(turn(30.0)) < 1e-6);
        // The sun turning back is learnt as it moves.
        assert!(at(30.0 - step / 32.0).0.is_empty());
        let (out, c) = at(30.0 - step / 4.0);
        assert_eq!(out.len(), 1);
        assert!(c.keys[1 - c.from].unwrap().dir.angle_between(turn(30.0 - step)) < full * 0.05);
        // Turning back past the first keyframe: drawn again from the sun.
        let (out, c) = at(30.0 + step);
        assert_eq!((out.len(), c.t, c.step), (1, 0.0, Vec3::ZERO));
    }

    /// A recentre draws the first keyframe again from the sun as it stands, and the next frame the second a step on
    /// (the sun's motion kept); the shaders' progress is 0 in between, so nothing jumps.
    #[test]
    fn recentre_keeps_the_suns_motion() {
        let h = halves(1);
        let full = super::turn(h[0]);
        let mut drawn = vec![None; h.len()];
        // In the x / y plane, as the sun travels (weather.rs sun_moon): a turn about z is its path.
        let d0 = direction(Vec3::new(0.3, 1.0, 0.0)).unwrap();
        let turn = |deg: f32| Mat4::from_rotation_z(deg.to_radians()).transform_vector3(d0);
        let step = full.to_degrees();
        let t = Vec3::new(10.0, 0.0, 10.0);
        plan(&mut drawn, h, turn(0.0), t, t, false);
        plan(&mut drawn, h, turn(step / 4.0), t, t, false);
        let s = drawn[0].unwrap().step;
        assert_ne!(s, Vec3::ZERO);
        let far = t + Vec3::X * 20.0;
        assert_eq!(plan(&mut drawn, h, turn(step / 2.0), far, far, false).len(), 1);
        let c = drawn[0].unwrap();
        assert_eq!((c.t, c.keys[1 - c.from], c.step), (0.0, None, s));
        assert_eq!(plan(&mut drawn, h, turn(step / 2.0), far, far, false).len(), 1);
        let c = drawn[0].unwrap();
        assert!(c.keys[1 - c.from].unwrap().dir.angle_between(turn(step * 1.5)) < full * 0.05);
        assert!(c.t < 0.01, "{}", c.t);
    }

    /// The silhouette layout's group 3 (the depth passes' matrices), as WorldShadow::new takes it.
    fn sil_layout(gpu: &Gpu) -> wgpu::BindGroupLayout {
        gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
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
        })
    }

    /// A keyframe layer cleared to one depth.
    fn clear(gpu: &Gpu, view: &wgpu::TextureView, depth: f32) {
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(depth), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        gpu.queue.submit([enc.finish()]);
    }

    /// COVER_WGSL world_cover at the world's origin (normal 0) through `ws`'s maps with uniform `p`, 0..255.
    fn cover_at(gpu: &Gpu, ws: &WorldShadow, p: Params) -> i32 {
        let src = format!(
            "{COVER_WGSL}
@group(0) @binding(6) var<uniform> wsh: WorldShadowU;
@group(0) @binding(7) var wsh_map0: texture_depth_2d_array;
@group(0) @binding(8) var wsh_map1: texture_depth_2d_array;
@group(0) @binding(9) var wsh_cmp: sampler_comparison;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {{
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}}
@fragment fn fs() -> @location(0) vec4<f32> {{
    return vec4<f32>(world_cover(vec3<f32>(0.0), vec3<f32>(0.0)));
}}"
        );
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(src.into()),
        });
        let [u, m0, m1, cmp, ..] = layout_entries();
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[u, m0, m1, cmp] });
        let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let off = Off::new(gpu);
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 6, resource: ws.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&ws.maps[0]) },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(ws.far()) },
                wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::Sampler(&off.cmp) },
            ],
        });
        super::super::Put::put(&gpu.queue, &ws.uniform, 0, bytemuck::bytes_of(&p));
        let (tex, view) = super::super::scenefx::test_util::filled(gpu, [1, 1], |_, _| [0; 4]);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        super::super::scenefx::pass(&mut enc, "cover", &view, false, &pipeline, &group);
        gpu.queue.submit([enc.finish()]);
        super::super::scenefx::test_util::read(gpu, &tex)[0][0] as i32
    }

    /// The shaders' lookup (COVER_WGSL world_cover, zone.wgsl world_lit's) mixes a cascade's two keyframes by the
    /// sun's progress: a point shaded in one and lit in the other is half covered half way, and each layer is read
    /// as the first keyframe's says.
    #[test]
    fn cover_mixes_the_keyframes() {
        let Ok(gpu) = Gpu::headless() else { return };
        let ws = WorldShadow::new(&gpu, &sil_layout(&gpu), 1);
        let d = direction(Vec3::new(0.3, 1.0, 0.0)).unwrap();
        let (vp, _) = matrix(d, Vec3::ZERO, 16.0);
        let at = vp.project_point3(Vec3::ZERO).z;
        // Layer 0 holds a caster just toward the light, layer 1 nothing.
        clear(&gpu, &ws.layers[0][0], at - 0.01);
        clear(&gpu, &ws.layers[0][1], 1.0);
        let cases = [(0.0, 0, 255), (0.5, 0, 128), (1.0, 0, 0), (0.0, 1, 0), (0.25, 1, 64), (1.0, 1, 255)];
        for (t, from, want) in cases {
            let got = cover_at(&gpu, &ws, Params::new(&[(vp, 16.0)], 1.0, d, None).keyed(&[(vp, t, from)]));
            assert!((got - want).abs() <= 2, "t {t} from layer {from}: {got}, want {want}");
        }
    }

    /// Medium / High: each near keyframe hands over to the far cascade by its own bounds, so when the second (drawn
    /// a few steps on from a moved target) takes over, the point's shade doesn't jump: all of the second's at
    /// progress 1 is what it gives as the first.
    #[test]
    fn near_hand_over_follows_each_keyframe() {
        let Ok(gpu) = Gpu::headless() else { return };
        let ws = WorldShadow::new(&gpu, &sil_layout(&gpu), 2);
        let d = direction(Vec3::new(0.3, 1.0, 0.0)).unwrap();
        let side = light_view(d).inverse().transform_vector3(Vec3::X);
        // The first near keyframe centred 18 units off (the origin in its hand-over band), the second on it.
        let (a, _) = matrix(d, side * 18.0, 20.0);
        let (b, _) = matrix(d, Vec3::ZERO, 20.0);
        let (far, _) = matrix(d, Vec3::ZERO, 80.0);
        // Near lit in both layers, far shaded in both.
        clear(&gpu, &ws.layers[0][0], 1.0);
        clear(&gpu, &ws.layers[0][1], 1.0);
        let fz = far.project_point3(Vec3::ZERO).z;
        clear(&gpu, &ws.layers[1][0], fz - 0.01);
        clear(&gpu, &ws.layers[1][1], fz - 0.01);
        let params = |first: Mat4, second: Mat4, t: f32, from: usize| {
            Params::new(&[(first, 20.0), (far, 80.0)], 1.0, d, None).keyed(&[(second, t, from), (far, 0.0, 0)])
        };
        let first_only = cover_at(&gpu, &ws, params(a, b, 0.0, 0));
        let before = cover_at(&gpu, &ws, params(a, b, 1.0, 0));
        let after = cover_at(&gpu, &ws, params(b, a, 0.0, 1));
        assert!(first_only > 20, "the first keyframe's band takes some of the far shade: {first_only}");
        assert!((before - after).abs() <= 2, "promotion: {before} then {after}");
        assert!(after <= 2, "the second keyframe, centred, is all near (lit): {after}");
    }

    /// The cache: drawn once, kept while nothing changes, the near one drawn again when the eye orbits past its step, all when parts
    /// move (and once more as they stop) or what is shown changes.
    #[test]
    fn stale_redraws_on_orbit_parts_and_shown() {
        let Ok(gpu) = Gpu::headless() else { return };
        let ws = WorldShadow::new(&gpu, &sil_layout(&gpu), 2);
        let d = direction(Vec3::new(0.3, 1.0, 0.2)).unwrap();
        let t = Vec3::ZERO;
        let eye = Vec3::new(0.0, -3.0, 6.0);
        let n = |eye: Vec3, shown: u64, moving: bool| ws.stale(&gpu, d, t, eye, false, shown, moving).len();
        assert!(!ws.drawn());
        assert_eq!(n(eye, 0, false), 2);
        assert!(ws.drawn());
        assert_eq!(n(eye, 0, false), 0);
        assert_eq!(n(eye + Vec3::X * 2.0, 0, false), 0);
        // An orbit of 8.5 units: past the near map's step (5), not the far one's (20).
        assert_eq!(n(Vec3::new(6.0, -3.0, 0.0), 0, false), 1);
        let eye = Vec3::new(6.0, -3.0, 0.0);
        assert_eq!((n(eye, 0, true), n(eye, 0, true), n(eye, 0, false), n(eye, 0, false)), (2, 2, 2, 0));
        assert_eq!((n(eye, 7, false), n(eye, 7, false)), (2, 0));
    }

    #[test]
    fn the_light_under_the_horizon_fades() {
        let lights = |minute: f32| {
            let (sun, moon) = crate::dat::weather::sun_moon(minute);
            [sun, Vec3::ONE, moon, Vec3::splat(0.5)]
        };
        // What is left of the sun and of the moon; the colours stay as they are.
        let left = |minute: f32| {
            let two = two_lights(lights(minute), true);
            assert_eq!((two[1][..3].to_vec(), two[3][..3].to_vec()), (vec![1.0; 3], vec![0.5; 3]));
            (two[1][3], two[3][3])
        };
        // Noon: the sun alone; midnight: the moon alone.
        assert_eq!(left(720.0), (1.0, 0.0));
        assert_eq!(left(0.0), (0.0, 1.0));
        // Dawn: the sun is all but gone ten minutes before it rises, whole once it has, and never jumps.
        assert!(left(350.0).0 < 0.1 && left(361.0).0 == 1.0);
        let mut last = left(330.0).0;
        for m in 3300..3700 {
            let x = left(m as f32 / 10.0).0;
            assert!(x >= last && x - last < 0.02, "{m}: {last} -> {x}");
            last = x;
        }
        // Dusk the same, and the moon's side: fading in as the sun goes.
        assert!(left(1079.0).0 == 1.0 && left(1090.0).0 < 0.1);
        assert!(left(1079.0).1 < 1.0 && left(1081.0).1 == 1.0);
        // Shadows Retail, or a room's data light: both as they are.
        for m in [0.0, 350.0, 720.0] {
            assert_eq!(two_lights(lights(m), false), lights(m).map(|v| v.extend(1.0).to_array()));
        }
    }

    /// The fade is none at 6:00 and 18:00, full 45 minutes either side and beyond, and halfway between, wrapping
    /// round midnight.
    #[test]
    fn twilight_fades_at_the_change() {
        for m in [360.0, 1080.0, 360.0 + 1440.0, 1080.0 - 1440.0] {
            assert!(twilight(m).abs() < 1e-6, "{m}");
        }
        for m in [720.0, 0.0, 1439.0, 360.0 + 45.0, 1080.0 - 45.0] {
            assert!((twilight(m) - 1.0).abs() < 1e-6, "{m}");
        }
        assert!((twilight(360.0 - 22.5) - 0.5).abs() < 1e-6);
        assert!((twilight(1080.0 + 22.5) - 0.5).abs() < 1e-6);
    }

    /// The characters' map holds its centre while the target moves less than PIVOT_REACH from it (a moved map would
    /// crawl its texels over still casters), then centres on the target once, so it reaches at least CHAR_HALF less
    /// that past the target whichever way (a slope's height too); turning with the sun it turns about that centre, so
    /// a caster near it moves a hair across the map where one turned about the world's origin swept many texels.
    #[test]
    fn char_map_turns_about_a_nearby_pivot() {
        let d = direction(Vec3::new(0.4, 1.0, -0.2)).unwrap();
        let target = Vec3::new(-199.0, -7.5, -69.4);
        assert_eq!(pivot(None, target), target);
        let held = pivot(Some(target), target + Vec3::new(1.2, -1.5, 1.0));
        assert_eq!(held, target);
        let moved = target + Vec3::new(1.5, -1.5, 1.5);
        assert_eq!(pivot(Some(target), moved), moved);
        let m = char_matrix(d, held, 4096);
        let (side, up) = {
            let inv = light_view(d).inverse();
            (inv.transform_vector3(Vec3::X), inv.transform_vector3(Vec3::Y))
        };
        let reach = CHAR_HALF - PIVOT_REACH;
        let near = target + Vec3::new(1.4, -1.4, 1.4);
        for p in [side, -side, up, -up] {
            let q = m.project_point3(near + p * reach);
            assert!(q.x.abs() < 1.0 && q.y.abs() < 1.0, "{q}");
        }
        // The sun turns one CHAR_TURN: a decoration's top 5 units above the target sweeps under two of High's texels
        // past the grid the map snaps to (light space about the pivot), where about the world's origin it swept dozens.
        let turned = direction(glam::Quat::from_rotation_y(CHAR_TURN) * Vec3::new(0.4, 1.0, -0.2)).unwrap();
        let top = target - Vec3::Y * 5.0;
        let texel = 2.0 * CHAR_HALF / 4096.0;
        let sweep = |at: Vec3| {
            let (p, q) = (light_view(d).transform_point3(top - at), light_view(turned).transform_point3(top - at));
            (p.truncate() - q.truncate()).length() / texel
        };
        let (ours, origin) = (sweep(held), sweep(Vec3::ZERO));
        assert!(ours < 2.0, "{ours}");
        assert!(origin > 20.0 * ours, "{origin} {ours}");
        // The near map turns about its own centre, its character.
        let n = near_matrix(d, target, 2.5, 1024);
        let c = n.project_point3(target);
        assert!(c.x.abs() < 1e-4 && c.y.abs() < 1e-4, "{c}");
    }

    /// The characters' map's sun moves in CHAR_TURN steps: held between them, at the sun's own pace (0.25 degrees a
    /// game minute, 2.4 s) no more than one step in a second.
    #[test]
    fn char_sun_steps_at_most_once_a_second() {
        let sun = |s: f32| {
            direction(glam::Quat::from_rotation_z(-(s * 0.25 / 2.4).to_radians()) * Vec3::new(0.3, 1.0, 0.1)).unwrap()
        };
        assert_eq!(held_sun(None, sun(0.0)), sun(0.0));
        let (mut held, mut steps) = (sun(0.0), Vec::new());
        for f in 1..=30 * 20 {
            let next = held_sun(Some(held), sun(f as f32 / 30.0));
            if next != held {
                steps.push(f);
            }
            held = next;
        }
        assert!(steps.len() >= 10, "{steps:?}");
        assert!(steps.windows(2).all(|w| w[1] - w[0] >= 30), "{steps:?}");
        assert!(held.angle_between(sun(20.0)) < CHAR_TURN);
    }

    /// The characters' map covers an actor wholly inside its square around the target, not one past its edge (or
    /// straddling it), and the room light's direction keeps retail's 60 degree rule.
    #[test]
    fn covers_inside_the_char_map() {
        let target = Vec3::new(-120.0, 8.0, 300.0);
        let d = direction(Vec3::new(0.0, 1.0, 0.0)).unwrap();
        let m = char_matrix(d, target, char_size(2));
        assert!(covers(m, target, 1.0));
        assert!(covers(m, target + Vec3::new(CHAR_HALF - 2.0, 0.0, 0.0), 1.0));
        assert!(!covers(m, target + Vec3::new(CHAR_HALF - 0.5, 0.0, 0.0), 1.0));
        assert!(!covers(m, target + Vec3::new(0.0, 0.0, CHAR_HALF + 1.0), 0.5));
        let low = sun_direction(Vec3::new(1.0, 0.1, 0.0)).unwrap();
        assert!((low.y.atan2(low.x).to_degrees() - 40.893).abs() < 0.01, "{low}");
        let high = Vec3::new(0.2, 1.0, 0.1).normalize();
        assert!((sun_direction(high).unwrap() - high).length() < 1e-6);
        assert_eq!(sun_direction(Vec3::new(0.0, -1.0, 0.0)), Some(Vec3::Y));
    }

    /// The Mog House's room light (0, -3.2, -0.1), range 11, in table slot 0: a character on a floor taking it is
    /// shadowed from it, one past its range or on a floor without it from the room's light straight down; walking
    /// across the room the shadow turns a little each tick and settles, never jumping.
    #[test]
    fn room_light_follows_the_lamp_as_retails_silhouette() {
        let lamp = crate::render::lampshadow::Light {
            slot: 0,
            pos: Vec3::new(0.0, -3.2, -0.1),
            range: 11.0,
            power: 5.0,
            intensity: 6.0,
        };
        let down = Vec3::Y;
        let at = Vec3::new(4.0, 0.0, 0.0);
        assert_eq!(toward_light(&[lamp], [1, 0, 0, 0], at, down), lamp.pos - at);
        assert_eq!(toward_light(&[lamp], [0, 0, 0, 0], at, down), Vec3::NEG_Y);
        assert_eq!(toward_light(&[lamp], [1, 0, 0, 0], Vec3::new(12.0, 0.0, 0.0), down), Vec3::NEG_Y);
        // A light under the level: retail's fixed way.
        assert_eq!(toward_light(&[], [0; 4], at, Vec3::NEG_Y), Vec3::new(0.45, -0.9, 0.0));

        // Settled 4 from the lamp: it falls away from the lamp; the lamp is at 38.7 degrees, under 60, so it is held at
        // retail's 40.9 (sun_direction).
        let r = RoomLight::new(toward_light(&[lamp], [1, 0, 0, 0], at, down));
        let t = r.travel();
        assert!(t.x > 0.0 && t.y > 0.0, "{t}");
        let h = (t.x * t.x + t.z * t.z).sqrt();
        assert!((t.y.atan2(h).to_degrees() - 40.893).abs() < 0.01, "{t}");
        // Under the lamp: almost straight down, nudged off it as retail's.
        let under = RoomLight::new(toward_light(&[lamp], [1, 0, 0, 0], Vec3::new(0.0, 0.0, -0.1), down));
        assert!(under.travel().y > 0.99, "{}", under.travel());

        // Walking from x 4 to x 12 (past the range, onto the room's light) at 60 fps, then standing: each frame's turn
        // is small, and it settles on the room's light.
        let mut r = r;
        let mut last = r.travel();
        let mut most = 0.0f32;
        for k in 0..480 {
            let p = Vec3::new(4.0 + 8.0 * (k as f32 / 120.0).min(1.0), 0.0, 0.0);
            r.step(toward_light(&[lamp], [1, 0, 0, 0], p, down), 1.0);
            most = most.max(r.travel().angle_between(last).to_degrees());
            last = r.travel();
        }
        assert!(most < 3.0, "turned {most} degrees in a frame");
        assert!(r.travel().angle_between(down).to_degrees() < 1.0, "{}", r.travel());
    }

    /// A character whose own light differs from the map's: sheared, its points land on its floor along the map's
    /// light where its own light would put them, its feet stay put, and one whose light is the map's is left alone.
    #[test]
    fn room_shear_casts_along_the_characters_own_light() {
        let map = RoomLight::new(Vec3::new(-2.0, -3.2, 0.0)).travel();
        let mine = RoomLight::new(Vec3::new(1.5, -3.2, 2.0)).travel();
        let floor = 0.4;
        let s = room_shear(map, mine, floor);
        let on_floor = |p: Vec3, d: Vec3| p + d * (floor - p.y) / d.y;
        for p in [Vec3::new(1.0, -1.2, 2.0), Vec3::new(-0.5, -0.3, 0.7), Vec3::new(3.0, floor, -1.0)] {
            let q = room_sheared(p, s);
            assert_eq!(q.y, p.y);
            assert!(on_floor(q, map).distance(on_floor(p, mine)) < 1e-5, "{p}");
        }
        assert_eq!(room_sheared(Vec3::new(3.0, floor, -1.0), s), Vec3::new(3.0, floor, -1.0));
        assert_eq!(room_shear(map, map, floor), [0.0; 4]);
    }

    /// Each character's room light from where it stands: a new one settles on its lamp, one standing still stays put
    /// whatever another does, and the first lamp found settles at once.
    #[test]
    fn room_casters_are_each_their_own() {
        let lamp = crate::render::lampshadow::Light {
            slot: 0,
            pos: Vec3::new(0.0, -3.2, -0.1),
            range: 11.0,
            power: 5.0,
            intensity: 6.0,
        };
        let down = Vec3::Y;
        let still = Vec3::new(-3.0, 0.0, 1.0);
        let mut moogle = RoomCaster::step(None, &[lamp], [1, 0, 0, 0], still, down, Some(1.0));
        assert_eq!(moogle.light, RoomLight::new(lamp.pos - still));
        let first = moogle.light.travel();
        let mut walker = RoomCaster::step(None, &[lamp], [1, 0, 0, 0], Vec3::new(4.0, 0.0, 0.0), down, Some(1.0));
        for k in 0..120 {
            let p = Vec3::new(4.0 - 8.0 * k as f32 / 120.0, 0.0, 2.0);
            walker = RoomCaster::step(Some(walker), &[lamp], [1, 0, 0, 0], p, down, Some(1.0));
            moogle = RoomCaster::step(Some(moogle), &[lamp], [1, 0, 0, 0], still, down, Some(1.0));
        }
        assert!(moogle.light.travel().angle_between(first) < 1e-5);
        assert!(walker.light.travel().angle_between(first) > 0.1);
        // Without a lamp yet, from the room's light; the lamp's first frame settles on it.
        let bare = RoomCaster::step(None, &[], [0; 4], still, down, Some(1.0));
        let lit = RoomCaster::step(Some(bare), &[lamp], [1, 0, 0, 0], still, down, Some(1.0));
        assert_eq!(lit.light, RoomLight::new(lamp.pos - still));
    }

    #[test]
    fn moonlit_by_night_only() {
        for (m, want) in [(0.0, true), (359.0, true), (360.0, false), (720.0, false), (1079.0, false), (1080.0, true)] {
            assert_eq!(night(m), want, "{m}");
        }
        assert_eq!(night_share(0, true), 1.0);
        assert_eq!(night_share(1, false), 1.0);
        assert_eq!(night_share(1, true), MOONLIT_SHARE);
        // The share turns on at the change, where the shadows are gone (twilight 0).
        assert!(twilight(1080.0).abs() < 1e-6 && twilight(360.0).abs() < 1e-6);
        let p = Params::new(&[], 1.0, Vec3::Y, None);
        assert_eq!(p.fill, [0.0; 4]);
        assert_eq!(p.with_fill(true).fill, [1.0, FILL, 0.0, 0.0]);
        assert_eq!(p.with_fill(false).fill, [0.0; 4]);
    }

    #[test]
    fn strength_off_when_dim_or_at_the_change() {
        assert_eq!(strength(Vec3::ONE, 0.0), 0.0);
        assert_eq!(strength(Vec3::ZERO, 1.0), 0.0);
        assert!((strength(Vec3::ONE, 1.0) - STRENGTH).abs() < 1e-6);
        let p = Params::new(&[], 1.0, Vec3::Y, None);
        assert_eq!(p.info[0], 0.0);
        assert_eq!(p.chars, [0.0; 4]);
        let p = Params::new(
            &[(Mat4::IDENTITY, 40.0)],
            0.5,
            Vec3::new(0.0, 2.0, 0.0),
            Some((Mat4::IDENTITY, 2048, 0.0, true)),
        );
        assert_eq!(p.chars, [0.0; 4]);
        assert_eq!(p.misc[1..], [0.0, 1.0, 0.0]);
        assert_eq!((p.info[0], p.info[1]), (0.5, 1.0));
        assert!((p.info[2] - 1.5 * 80.0 / SIZE as f32).abs() < 1e-6);
        // No second keyframe: the first alone.
        assert_eq!((p.vp0b, p.keys), (p.vp0, [0.0; 4]));
        let b = Mat4::from_translation(Vec3::X);
        let p = p.keyed(&[(b, 0.25, 1)]);
        assert_eq!((p.vp0b, p.keys), (b.to_cols_array_2d(), [0.25, 0.0, 1.0, 0.0]));
    }
}
