//! Photo mode (ours; nothing retail has): a free camera apart from the game's, turned on by a mod (the bundled Photo
//! Mode's `//photo`). While it is on, the movement inputs fly it, the camera inputs and the mouse drag turn it, the
//! character stands, and shots (saved poses) play back along a smooth path. Client-only: nothing is sent, and the
//! game camera keeps running under it, so it is where it was when photo mode ends. Off on its own when an event
//! starts, on zoning, at K.O., in the Mog House layout and the garden, when fishing, and when its mod is unloaded.

use super::World;
use crate::render::Camera;
use glam::Vec3;

/// How far the eye may go from the character: the zone around us is loaded, and the view stays near where we stand.
pub const RANGE: f32 = 50.0;
/// The zoom (focal length, as the game camera's: 192 / tan(fov / 2)): wider and narrower than the game's 242..900.
pub const FOCAL: (f32, f32) = (100.0, 1600.0);
/// Pitch within 86 degrees of level, so the view never turns over.
pub const PITCH_MAX: f32 = 1.5;
/// Roll within 45 degrees either way.
pub const ROLL_MAX: f32 = std::f32::consts::FRAC_PI_4;
/// Flying speed (units a second) at speed 1; the strafe-lock key (Shift / B held) flies at a quarter.
const FLY: f32 = 8.0;
const SLOW: f32 = 0.25;
/// Key and stick turning per tick at full input: the game camera's yaw rate, and the pitch at the same angle.
const TURN: f32 = super::camera::YAW_RATE;
/// A wheel notch zooms by a tenth.
const WHEEL: f32 = 1.1;
/// A shot's travel time to the next (seconds).
pub const SECS: (f32, f32) = (0.5, 60.0);
pub const SECS_DEFAULT: f32 = 4.0;
/// At most this many shots.
pub const MAX_SHOTS: usize = 64;

/// Where the photo camera stands and how it looks: yaw as ours (atan2(x, z) of the view), pitch up positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub focal: f32,
}

impl Pose {
    /// The view direction (Y is down).
    pub fn dir(&self) -> Vec3 {
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(self.yaw.sin() * cp, -sp, self.yaw.cos() * cp)
    }

    /// The pose of a game camera.
    pub fn of(c: &Camera, roll: f32) -> Self {
        let d = (c.target - c.eye).normalize_or(Vec3::Z);
        Self {
            eye: c.eye,
            yaw: d.x.atan2(d.z),
            pitch: (-d.y).clamp(-1.0, 1.0).asin().clamp(-PITCH_MAX, PITCH_MAX),
            roll: roll.clamp(-ROLL_MAX, ROLL_MAX),
            focal: crate::dat::title::focal_of(c.fov_y).clamp(FOCAL.0, FOCAL.1),
        }
    }

    pub fn camera(&self) -> Camera {
        let target = self.eye + self.dir();
        let up = if self.roll == 0.0 { Vec3::NEG_Y } else { crate::dat::title::up_of(self.eye, target, self.roll) };
        Camera { jitter: glam::Vec2::ZERO, eye: self.eye, target, up, fov_y: crate::dat::title::fov_y(self.focal) }
    }

    /// Kept in range: pitch, roll and zoom in their limits and the eye within RANGE of `anchor`.
    fn clamp(&mut self, anchor: Vec3) {
        self.pitch = self.pitch.clamp(-PITCH_MAX, PITCH_MAX);
        self.roll = self.roll.clamp(-ROLL_MAX, ROLL_MAX);
        self.focal = self.focal.clamp(FOCAL.0, FOCAL.1);
        let off = self.eye - anchor;
        if off.length() > RANGE {
            self.eye = anchor + off.normalize() * RANGE;
        }
    }
}

/// A saved pose and the seconds the camera takes from it to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub pose: Pose,
    pub secs: f32,
}

/// Playback: seconds since the start, and whether it goes round from the last shot to the first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub at: f32,
    pub looped: bool,
}

pub struct Photo {
    /// The mod that turned it on: it ends when that mod is unloaded.
    pub owner: String,
    pub pose: Pose,
    /// The flying speed's scale.
    pub speed: f32,
    pub shots: Vec<Shot>,
    pub play: Option<Play>,
}

/// One frame's input for the photo camera.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fly {
    /// Movement axes 4 / 5 (right, back) and the camera axes 6 / 7 as the game camera takes them.
    pub mv: (f32, f32),
    pub look: (f32, f32),
    /// Up (+) and down.
    pub rise: f32,
    /// Wheel notches, in (+) or out.
    pub wheel: f32,
    pub slow: bool,
}

impl Fly {
    fn any(&self) -> bool {
        self.mv != (0.0, 0.0) || self.look != (0.0, 0.0) || self.rise != 0.0 || self.wheel != 0.0
    }
}

/// What a mod asked of photo mode (render.set_photo and the rest), applied after the mod phase.
#[derive(Clone, Debug, PartialEq)]
pub enum Req {
    Start,
    Stop,
    /// Pose fields given (yaw, pitch and roll in radians), and the speed.
    Set {
        eye: Option<Vec3>,
        yaw: Option<f32>,
        pitch: Option<f32>,
        roll: Option<f32>,
        focal: Option<f32>,
        speed: Option<f32>,
    },
    Shots(Vec<Shot>),
    /// Play from shot n (0-based), looped or not; None stops.
    Play(Option<(usize, bool)>),
}

/// Whether photo mode may run now: in the field, alive, no event or talk, not laying out the Mog House, in the garden
/// or fishing (the movement keys work the rod).
fn allowed(w: &World) -> bool {
    w.in_scene()
        && w.zoning_since.is_none()
        && !w.dead()
        && !super::event::active(w)
        && w.control_lock.is_none()
        && w.layout.is_none()
        && w.garden.is_none()
        && !super::fishing::locked(w)
}

/// A mod's request, from `owner`. Only the mod that turned photo mode on may change it; any mod may end it.
pub fn apply(w: &mut World, owner: &str, req: Req) {
    if req == Req::Stop {
        w.photo = None;
        return;
    }
    if req == Req::Start {
        if w.photo.is_none() && allowed(w) {
            let c = super::rig_camera(w).or_else(|| super::event::camera(w)).unwrap_or_else(|| super::camera::view(w));
            let pose = Pose::of(&c, w.camst.roll);
            w.photo = Some(Photo { owner: owner.into(), pose, speed: 1.0, shots: Vec::new(), play: None });
            // The character stands from here: no autorun or /follow carries it off unseen.
            (w.autorun, w.follow, w.mouse_look) = (false, None, false);
        }
        return;
    }
    let anchor = super::drawn_pos(w);
    let Some(p) = w.photo.as_mut().filter(|p| p.owner == owner) else { return };
    match req {
        Req::Set { eye, yaw, pitch, roll, focal, speed } => {
            let q = &mut p.pose;
            q.eye = eye.filter(|e| e.is_finite()).unwrap_or(q.eye);
            q.yaw = yaw.filter(|v| v.is_finite()).unwrap_or(q.yaw);
            q.pitch = pitch.filter(|v| v.is_finite()).unwrap_or(q.pitch);
            q.roll = roll.filter(|v| v.is_finite()).unwrap_or(q.roll);
            q.focal = focal.filter(|v| v.is_finite()).unwrap_or(q.focal);
            q.clamp(anchor);
            if let Some(s) = speed.filter(|v| v.is_finite()) {
                p.speed = s.clamp(0.1, 5.0);
            }
            p.play = None;
        }
        Req::Shots(mut shots) => {
            shots.retain(|s| {
                s.pose.eye.is_finite()
                    && [s.pose.yaw, s.pose.pitch, s.pose.roll, s.pose.focal].iter().all(|v| v.is_finite())
            });
            shots.truncate(MAX_SHOTS);
            for s in &mut shots {
                s.pose.clamp(anchor);
                s.secs = if s.secs.is_finite() { s.secs.clamp(SECS.0, SECS.1) } else { SECS_DEFAULT };
            }
            p.shots = shots;
            p.play = None;
        }
        Req::Play(None) => p.play = None,
        Req::Play(Some((from, looped))) => {
            if from < p.shots.len() {
                let at = p.shots[..from].iter().map(|s| s.secs).sum();
                p.play = Some(Play { at, looped });
                if let Some(q) = sample(&p.shots, at, looped) {
                    p.pose = q;
                }
            }
        }
        Req::Start | Req::Stop => {}
    }
}

/// Each frame: photo mode ends when it may no longer run; otherwise the input flies the camera, or playback moves it
/// (input stops playback).
pub fn step(w: &mut World, inp: &Fly, dt: f32) {
    if w.photo.is_none() {
        return;
    }
    if !allowed(w) {
        w.photo = None;
        return;
    }
    let anchor = super::drawn_pos(w);
    let Some(p) = w.photo.as_mut() else { return };
    if inp.any() {
        p.play = None;
    }
    if let Some(play) = p.play.as_mut() {
        play.at += dt;
        let (at, looped) = (play.at, play.looped);
        let total = length(&p.shots, looped);
        if !looped && at >= total {
            p.play = None;
        } else if looped && total > 0.0 && at >= total {
            p.play = Some(Play { at: at % total, looped });
        }
        let at = p.play.map_or(total, |q| q.at);
        if let Some(q) = sample(&p.shots, at, looped) {
            p.pose = q;
        }
        return;
    }
    let ticks = dt * 60.0;
    let q = &mut p.pose;
    q.yaw -= inp.look.0 * TURN * ticks;
    q.pitch += inp.look.1 * TURN * ticks;
    let (s, c) = q.yaw.sin_cos();
    let right = Vec3::new(c, 0.0, -s);
    let mut v = right * inp.mv.0 - q.dir() * inp.mv.1 + Vec3::NEG_Y * inp.rise;
    if v.length() > 1.0 {
        v = v.normalize();
    }
    q.eye += v * FLY * p.speed * if inp.slow { SLOW } else { 1.0 } * dt;
    if inp.wheel != 0.0 {
        q.focal *= WHEEL.powf(inp.wheel);
    }
    q.clamp(anchor);
}

/// A mouse drag (as the game camera's drag gives it: yaw radians, the eye's rise): turns the view.
pub fn look(w: &mut World, yaw: f32, pitch: f32) {
    if let Some(p) = w.photo.as_mut() {
        p.play = None;
        p.pose.yaw += yaw;
        p.pose.pitch = (p.pose.pitch + pitch).clamp(-PITCH_MAX, PITCH_MAX);
    }
}

/// The photo camera, while photo mode is on.
pub fn camera(w: &World) -> Option<Camera> {
    w.photo.as_ref().map(|p| p.pose.camera())
}

/// Ends photo mode when its mod is no longer loaded.
pub fn release(w: &mut World, loaded: &std::collections::HashSet<String>) {
    if w.photo.as_ref().is_some_and(|p| !loaded.contains(&p.owner)) {
        w.photo = None;
    }
}

/// How long playback runs: each shot's time to the next (and the last's back to the first when looped).
pub fn length(shots: &[Shot], looped: bool) -> f32 {
    match shots.len() {
        0 | 1 => 0.0,
        n => shots[..if looped { n } else { n - 1 }].iter().map(|s| s.secs).sum(),
    }
}

/// Uniform Catmull-Rom between b and c (a before, d after) at u in 0..1.
fn catmull(a: f32, b: f32, c: f32, d: f32, u: f32) -> f32 {
    let (u2, u3) = (u * u, u * u * u);
    0.5 * (2.0 * b + (c - a) * u + (2.0 * a - 5.0 * b + 4.0 * c - d) * u2 + (3.0 * b - a - 3.0 * c + d) * u3)
}

/// Eases: from rest to the path's own speed (a start), from it to rest (an end), and both (a single leg). Each meets
/// the path's speed where it joins a plain leg, so the camera never jerks between shots.
fn ease_in(u: f32) -> f32 {
    u * u * (2.0 - u)
}

fn ease_out(u: f32) -> f32 {
    1.0 - ease_in(1.0 - u)
}

fn smooth(u: f32) -> f32 {
    u * u * (3.0 - 2.0 * u)
}

/// The pose `at` seconds into playback: a smooth path through the shots (eye, turn, zoom alike), starting and ending
/// at rest; looped, it goes round without stopping. Yaw takes the short way between shots.
pub fn sample(shots: &[Shot], at: f32, looped: bool) -> Option<Pose> {
    let n = shots.len();
    let first = shots.first()?;
    if n == 1 {
        return Some(first.pose);
    }
    let legs = if looped { n } else { n - 1 };
    let mut t = at.max(0.0);
    let mut i = 0;
    while i + 1 < legs && t >= shots[i].secs {
        t -= shots[i].secs;
        i += 1;
    }
    let u = (t / shots[i].secs.max(1e-3)).clamp(0.0, 1.0);
    let u = match (looped, legs, i) {
        (true, ..) => u,
        (false, 1, _) => smooth(u),
        (false, _, 0) => ease_in(u),
        (false, l, i) if i + 1 == l => ease_out(u),
        _ => u,
    };
    // The four poses around leg i (clamped at the ends, wrapped when looped), yaw unwrapped from shot i's.
    let at_k = |k: isize| -> Pose {
        let j = if looped { k.rem_euclid(n as isize) as usize } else { k.clamp(0, n as isize - 1) as usize };
        shots[j].pose
    };
    let i = i as isize;
    let ps = [at_k(i - 1), at_k(i), at_k(i + 1), at_k(i + 2)];
    let mut yaws = [ps[1].yaw; 4];
    for k in [0usize, 2, 3] {
        let from = if k == 0 { 1 } else { k - 1 };
        let d =
            (ps[k].yaw - yaws[from] + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        yaws[k] = yaws[from] + d;
    }
    let cm = |f: &dyn Fn(&Pose) -> f32| catmull(f(&ps[0]), f(&ps[1]), f(&ps[2]), f(&ps[3]), u);
    Some(Pose {
        eye: Vec3::new(cm(&|p| p.eye.x), cm(&|p| p.eye.y), cm(&|p| p.eye.z)),
        yaw: catmull(yaws[0], yaws[1], yaws[2], yaws[3], u),
        pitch: cm(&|p| p.pitch).clamp(-PITCH_MAX, PITCH_MAX),
        roll: cm(&|p| p.roll).clamp(-ROLL_MAX, ROLL_MAX),
        // Zoom in log space: a doubling takes as long either way.
        focal: cm(&|p| p.focal.ln()).exp().clamp(FOCAL.0, FOCAL.1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(x: f32, yaw: f32) -> Pose {
        Pose { eye: Vec3::new(x, -2.0, 0.0), yaw, pitch: 0.0, roll: 0.0, focal: 350.0 }
    }

    fn shot(x: f32, yaw: f32, secs: f32) -> Shot {
        Shot { pose: pose(x, yaw), secs }
    }

    /// A game camera's pose gives the same camera back.
    #[test]
    fn pose_round_trips_a_camera() {
        let c = Camera {
            jitter: glam::Vec2::ZERO,
            eye: Vec3::new(1.0, -3.0, 2.0),
            target: Vec3::new(4.0, -2.0, 6.0),
            up: Vec3::NEG_Y,
            fov_y: crate::dat::title::fov_y(350.0),
        };
        let back = Pose::of(&c, 0.0).camera();
        assert!((back.eye - c.eye).length() < 1e-5);
        assert!((back.target - back.eye).normalize().dot((c.target - c.eye).normalize()) > 0.99999);
        assert!((back.fov_y - c.fov_y).abs() < 1e-5);
    }

    /// Playback passes through every shot at its time, starts and ends there, and stays put after the end.
    #[test]
    fn playback_hits_each_shot() {
        let shots = [shot(0.0, 0.0, 2.0), shot(10.0, 1.0, 3.0), shot(20.0, 2.0, 4.0)];
        for (at, want) in [(0.0, 0.0), (2.0, 10.0), (5.0, 20.0), (9.0, 20.0)] {
            let p = sample(&shots, at, false).unwrap();
            assert!((p.eye.x - want).abs() < 1e-4, "at {at}: {}", p.eye.x);
        }
        assert_eq!(length(&shots, false), 5.0);
        assert_eq!(length(&shots, true), 9.0);
    }

    /// It starts and stops at rest, and never jumps: no step between frames at 60 fps is far off the path's speed.
    #[test]
    fn playback_is_smooth() {
        let shots = [shot(0.0, 0.0, 2.0), shot(10.0, 0.0, 2.0), shot(20.0, 0.0, 2.0), shot(30.0, 0.0, 2.0)];
        let x = |t: f32| sample(&shots, t, false).unwrap().eye.x;
        let dt = 1.0 / 60.0;
        assert!(x(dt) - x(0.0) < 0.01, "starts at rest");
        assert!(x(6.0) - x(6.0 - dt) < 0.01, "ends at rest");
        let mut last = 0.0;
        let mut t = dt;
        while t <= 6.0 {
            let v = (x(t) - x(t - dt)) / dt;
            assert!((-1e-3..8.0).contains(&v), "speed {v} at {t}");
            assert!((v - last).abs() < 0.3, "jerk at {t}: {last} -> {v}");
            last = v;
            t += dt;
        }
    }

    /// Yaw goes the short way round: from just under +pi to just over -pi is a small turn.
    #[test]
    fn yaw_takes_the_short_way() {
        let shots = [shot(0.0, 3.0, 2.0), shot(1.0, -3.0, 2.0)];
        let mid = sample(&shots, 1.0, false).unwrap();
        let d = (mid.yaw - std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
        assert!(!(0.2..std::f32::consts::TAU - 0.2).contains(&d), "mid yaw {}", mid.yaw);
    }

    /// Looped, the last shot leads back to the first.
    #[test]
    fn loop_returns_to_the_first_shot() {
        let shots = [shot(0.0, 0.0, 1.0), shot(10.0, 0.0, 1.0)];
        let p = sample(&shots, 1.5, true).unwrap();
        assert!(p.eye.x > 0.0 && p.eye.x < 10.0);
        assert!((sample(&shots, 2.0, true).unwrap().eye.x - 0.0).abs() < 1e-4);
    }

    /// The eye stays within range of the character, and the view never turns over.
    #[test]
    fn pose_is_clamped() {
        let mut p = pose(100.0, 0.0);
        p.pitch = 3.0;
        p.focal = 10.0;
        p.clamp(Vec3::ZERO);
        assert!(p.eye.length() <= RANGE + 1e-3);
        assert_eq!(p.pitch, PITCH_MAX);
        assert_eq!(p.focal, FOCAL.0);
    }
}
