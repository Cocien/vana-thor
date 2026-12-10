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
/// The focus distance (where the view's target point sits: depth of field focuses there, shadows centre on it).
pub const FOCUS: (f32, f32) = (0.5, 50.0);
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
    /// How far ahead the camera's target point is: the depth of field's focus.
    pub focus: f32,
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
            focus: c.eye.distance(c.target).clamp(FOCUS.0, FOCUS.1),
        }
    }

    pub fn camera(&self) -> Camera {
        let target = self.eye + self.dir() * self.focus;
        let up = if self.roll == 0.0 { Vec3::NEG_Y } else { crate::dat::title::up_of(self.eye, target, self.roll) };
        Camera { jitter: glam::Vec2::ZERO, eye: self.eye, target, up, fov_y: crate::dat::title::fov_y(self.focal) }
    }

    /// Pitch, roll and zoom in their limits, yaw within (-pi, pi].
    fn limit(&mut self) {
        self.yaw = std::f32::consts::PI - (std::f32::consts::PI - self.yaw).rem_euclid(std::f32::consts::TAU);
        self.pitch = self.pitch.clamp(-PITCH_MAX, PITCH_MAX);
        self.roll = self.roll.clamp(-ROLL_MAX, ROLL_MAX);
        self.focal = self.focal.clamp(FOCAL.0, FOCAL.1);
        self.focus = self.focus.clamp(FOCUS.0, FOCUS.1);
    }

    /// Limited, and the eye within RANGE of `anchor`.
    fn clamp(&mut self, anchor: Vec3) {
        self.limit();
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

/// Playback: seconds from the first shot, whether it goes round from the last shot to the first, the leg it started
/// on (eased from rest), and whether it has gone round yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub at: f32,
    pub looped: bool,
    pub from: usize,
    pub round: bool,
}

pub struct Photo {
    /// The mod that turned it on: it ends when that mod is unloaded.
    pub owner: String,
    pub pose: Pose,
    /// The flying speed's scale.
    pub speed: f32,
    pub shots: Vec<Shot>,
    pub play: Option<Play>,
    /// Local-only looks, drawn for us alone: a weather (its number, 0..19) and an hour (minute of the day) in place of
    /// the server's, and a depth of field strength (percent) in place of the setting's.
    pub weather: Option<u16>,
    pub minute: Option<u32>,
    /// What the mod asked for, eased into the two above (`look`) so nothing flashes: a weather change at most once a
    /// second, the hour swept at most six hours a second. The hour drawn as it sweeps, in minutes.
    pub weather_want: Option<u16>,
    pub minute_want: Option<u32>,
    pub weather_since: f32,
    pub minute_shown: Option<f32>,
    pub dof: Option<u32>,
    /// Our character's animation: held, and how far past the held moment it is shown (ticks).
    pub anim: Anim,
}

/// Our character's animation while held: the motion queues as they were at the hold, shown `at` ticks on.
#[derive(Default)]
pub struct Anim {
    pub paused: bool,
    pub at: f32,
    /// The queues at the hold, and the model they were taken on (a new look takes a new snapshot).
    pub snap: Option<(usize, super::actmotion::Queues)>,
}

/// The fewest seconds between two weather changes drawn (WCAG: under three flashes a second).
pub const WEATHER_GAP: f32 = 1.0;
/// How fast the hour drawn sweeps to a new one (minutes of the day a second).
pub const HOUR_SWEEP: f32 = 360.0;

/// How far past the held moment the animation can be moved (ticks: 4 seconds).
pub const ANIM_MAX: f32 = 240.0;
/// The weathers (0..19, the zone's weather numbers).
pub const WEATHERS: u16 = 20;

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
        focus: Option<f32>,
        speed: Option<f32>,
    },
    Shots(Vec<Shot>),
    /// Play from shot n (0-based), looped or not; None stops.
    Play(Option<(usize, bool)>),
    /// The local looks given (Some(None) gives the server's or the setting's back): weather number, minute of the
    /// day, depth of field percent.
    Look {
        weather: Option<Option<u16>>,
        minute: Option<Option<u32>>,
        dof: Option<Option<u32>>,
    },
    /// Our character's animation held or let go, and how far past the held moment it shows (seconds).
    Anim {
        paused: Option<bool>,
        at: Option<f32>,
    },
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
            w.photo = Some(Photo {
                owner: owner.into(),
                pose,
                speed: 1.0,
                shots: Vec::new(),
                play: None,
                weather: None,
                minute: None,
                weather_want: None,
                minute_want: None,
                weather_since: WEATHER_GAP,
                minute_shown: None,
                dof: None,
                anim: Anim::default(),
            });
            // The character stands from here: no autorun or /follow carries it off unseen.
            (w.autorun, w.follow, w.mouse_look) = (false, None, false);
        }
        return;
    }
    let anchor = super::drawn_pos(w);
    let Some(p) = w.photo.as_mut().filter(|p| p.owner == owner) else { return };
    match req {
        Req::Set { eye, yaw, pitch, roll, focal, focus, speed } => {
            // A pose field stops playback; the speed alone does not.
            if eye.is_some() || yaw.is_some() || pitch.is_some() || roll.is_some() || focal.is_some() || focus.is_some()
            {
                p.play = None;
            }
            let q = &mut p.pose;
            q.eye = eye.filter(|e| e.is_finite()).unwrap_or(q.eye);
            q.yaw = yaw.filter(|v| v.is_finite()).unwrap_or(q.yaw);
            q.pitch = pitch.filter(|v| v.is_finite()).unwrap_or(q.pitch);
            q.roll = roll.filter(|v| v.is_finite()).unwrap_or(q.roll);
            q.focal = focal.filter(|v| v.is_finite()).unwrap_or(q.focal);
            q.focus = focus.filter(|v| v.is_finite()).unwrap_or(q.focus);
            q.clamp(anchor);
            if let Some(s) = speed.filter(|v| v.is_finite()) {
                p.speed = s.clamp(0.1, 5.0);
            }
        }
        Req::Shots(mut shots) => {
            shots.retain(|s| {
                s.pose.eye.is_finite()
                    && [s.pose.yaw, s.pose.pitch, s.pose.roll, s.pose.focal, s.pose.focus].iter().all(|v| v.is_finite())
            });
            shots.truncate(MAX_SHOTS);
            // Kept as given (a zone's shots may lie beyond RANGE of where we stand now): the drawn eye is held in
            // range instead.
            for s in &mut shots {
                s.pose.limit();
                s.secs = if s.secs.is_finite() { s.secs.clamp(SECS.0, SECS.1) } else { SECS_DEFAULT };
            }
            p.shots = shots;
            p.play = None;
        }
        Req::Play(None) => p.play = None,
        Req::Play(Some((from, looped))) => {
            // Playback needs two shots; it starts at shot `from` (the last one, not looped: nowhere to go).
            let n = p.shots.len();
            if n >= 2 && from < n && (looped || from + 1 < n) {
                let at = p.shots[..from].iter().map(|s| s.secs).sum();
                let play = Play { at, looped, from, round: false };
                p.play = Some(play);
                if let Some(mut q) = sample(&p.shots, &play) {
                    q.clamp(anchor);
                    p.pose = q;
                }
            }
        }
        Req::Look { weather, minute, dof } => {
            if let Some(v) = weather {
                p.weather_want = v.filter(|n| *n < WEATHERS);
            }
            if let Some(v) = minute {
                p.minute_want = v.map(|m| m % 1440);
            }
            if let Some(v) = dof {
                p.dof = v.map(|d| d.min(100));
            }
        }
        Req::Anim { paused, at } => {
            if let Some(h) = paused {
                if !h {
                    p.anim = Anim::default();
                }
                p.anim.paused = h;
            }
            // The scrub point only means something while held.
            if let Some(t) = at.filter(|t| t.is_finite() && p.anim.paused) {
                p.anim.at = (t * 60.0).clamp(0.0, ANIM_MAX);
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
    let real = w.clock.map(|(t, at)| crate::dat::weather::vana_minute(t, at.elapsed().as_secs_f32()));
    let Some(p) = w.photo.as_mut() else { return };
    ease_looks(p, real, dt);
    if inp.any() {
        p.play = None;
    }
    if let Some(mut play) = p.play {
        play.at += dt;
        let total = length(&p.shots, play.looped);
        if total <= 0.0 {
            p.play = None;
            return;
        }
        if play.at >= total {
            if play.looped {
                (play.at, play.round) = (play.at % total, true);
            } else {
                play.at = total;
            }
        }
        if let Some(mut q) = sample(&p.shots, &play) {
            q.clamp(anchor);
            p.pose = q;
        }
        p.play = (play.looped || play.at < total).then_some(play);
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

/// The local looks drawn, eased toward what the mod asked (`real`: the server's minute of the day): the weather
/// changes at most once every WEATHER_GAP seconds, the hour sweeps the short way round at HOUR_SWEEP, and back to the
/// real hour before it is given back.
fn ease_looks(p: &mut Photo, real: Option<f32>, dt: f32) {
    p.weather_since += dt;
    if p.weather != p.weather_want && p.weather_since >= WEATHER_GAP {
        (p.weather, p.weather_since) = (p.weather_want, 0.0);
    }
    let Some(target) = p.minute_want.map(|m| m as f32).or(real) else {
        (p.minute, p.minute_shown) = (p.minute_want, None);
        return;
    };
    let Some(shown) = p.minute_shown.or(real).or(p.minute_want.map(|m| m as f32)) else { return };
    let d = (target - shown + 720.0).rem_euclid(1440.0) - 720.0;
    let step = HOUR_SWEEP * dt;
    if p.minute_want.is_none() && d.abs() <= step {
        (p.minute, p.minute_shown) = (None, None);
        return;
    }
    let next = (shown + d.clamp(-step, step)).rem_euclid(1440.0);
    (p.minute, p.minute_shown) = (Some(next as u32 % 1440), Some(next));
}

/// A mouse drag (as the game camera's drag gives it: yaw radians, the eye's rise): turns the view.
pub fn look(w: &mut World, yaw: f32, pitch: f32) {
    if let Some(p) = w.photo.as_mut() {
        p.play = None;
        p.pose.yaw += yaw;
        p.pose.pitch += pitch;
        p.pose.limit();
    }
}

/// The local hour, as an event's held clock is drawn (lighting, sky, the effects' day).
pub fn clock(w: &World) -> Option<super::event::HeldClock> {
    let minute = w.photo.as_ref()?.minute?;
    Some(super::event::HeldClock { day: None, minute, moon: false })
}

/// The weather drawn: photo mode's local one, else the event's or the server's.
pub fn weather(w: &World) -> u16 {
    w.photo.as_ref().and_then(|p| p.weather).unwrap_or_else(|| super::event::weather(w))
}

/// The depth of field strength drawn: photo mode's, else the setting's (`setting`); only on an adapter that runs
/// Enhanced Graphics.
pub fn dof(w: &World, setting: u32) -> u32 {
    match w.photo.as_ref().and_then(|p| p.dof) {
        Some(d) if crate::enhanced::Caps::running().enhanced => d,
        _ => setting,
    }
}

/// Each frame: the weather's effects (rain, snow, their sounds) follow photo mode's weather, and go back to the one in
/// force when it is given back or photo mode ends. `applied` is what was last set for photo mode.
///
/// The wet ground goes with it at once (it would take 30 s to soak and 90 to dry), and is put back as it was when the
/// server's weather comes back. Going back, the effects are set again only while they still show our weather: an
/// event that ended photo mode may have set or removed them since.
pub fn sync_weather(w: &mut World) {
    let want = w.photo.as_ref().and_then(|p| p.weather);
    if want == w.photo_fx {
        return;
    }
    let was = std::mem::replace(&mut w.photo_fx, want);
    match want {
        Some(n) => {
            if was.is_none() {
                w.photo_wet = Some((w.wetness.wet, w.wetness.fall));
            }
            let v = if crate::render::rain::rains(n) { 1.0 } else { 0.0 };
            (w.wetness.wet, w.wetness.fall) = (v, v);
            let tag = w.effects.weather_tag(n);
            w.effects.set_weather(tag, 1.0);
            // What the effects loaded: the zone may lack that weather's folder and load sunshine's.
            w.photo_fx_tag = w.effects.weather_now();
        }
        None => {
            if let Some((wet, fall)) = w.photo_wet.take() {
                (w.wetness.wet, w.wetness.fall) = (wet, fall);
            }
            let ours = w.photo_fx_tag.take().filter(|_| was.is_some());
            if ours.is_some() && w.effects.weather_now() == ours {
                let tag = w.effects.weather_tag(super::event::weather(w));
                w.effects.set_weather(tag, 1.0);
            }
        }
    }
}

/// Our character's motion queues while its animation is held: as at the hold, moved on to the scrub point.
/// `model` names the model the queues play on: on a new one (a look change) the hold starts afresh there. The
/// queue's end mark is cleared, so the frame does not take a counted motion as just ended every frame.
pub fn hold_anim(
    snap: &mut Option<(usize, super::actmotion::Queues)>,
    model: usize,
    at: f32,
    q: &mut super::actmotion::Queues,
) {
    if snap.as_ref().is_none_or(|s| s.0 != model) {
        *snap = Some((model, q.clone()));
    }
    let Some((_, s)) = snap.as_ref() else { return };
    *q = s.clone();
    if at > 0.0 {
        q.tick(at);
    }
    q.done = false;
}

/// The photo camera, while photo mode is on.
pub fn camera(w: &World) -> Option<Camera> {
    w.photo.as_ref().map(|p| p.pose.camera())
}

/// Ends photo mode when its mod is no longer running (unloaded or suspended).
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

/// Cubic Hermite from b to c with end tangents mb, mc (per leg), at u in 0..1.
fn hermite(b: f32, c: f32, mb: f32, mc: f32, u: f32) -> f32 {
    let (u2, u3) = (u * u, u * u * u);
    (2.0 * u3 - 3.0 * u2 + 1.0) * b + (u3 - 2.0 * u2 + u) * mb + (-2.0 * u3 + 3.0 * u2) * c + (u3 - u2) * mc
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

/// The pose `play.at` seconds after the first shot: a Catmull-Rom path through the shots in time (each point's
/// velocity from its neighbours over both legs' seconds, so legs of different lengths join at one speed), eye, turn,
/// zoom alike. It starts at rest on the leg it started from (looped: the first time round) and, not looped, ends at
/// rest. Yaw takes the short way between shots.
pub fn sample(shots: &[Shot], play: &Play) -> Option<Pose> {
    let n = shots.len();
    let first = shots.first()?;
    if n == 1 {
        return Some(first.pose);
    }
    let looped = play.looped;
    let legs = if looped { n } else { n - 1 };
    let mut t = play.at.max(0.0);
    let mut i = 0;
    while i + 1 < legs && t >= shots[i].secs {
        t -= shots[i].secs;
        i += 1;
    }
    let u = (t / shots[i].secs.max(1e-3)).clamp(0.0, 1.0);
    let start = i == play.from && !play.round;
    let end = !looped && i + 1 == legs;
    let u = match (start, end) {
        (true, true) => smooth(u),
        (true, false) => ease_in(u),
        (false, true) => ease_out(u),
        _ => u,
    };
    // The four poses around leg i (clamped at the ends, wrapped when looped), yaw unwrapped from shot i's, and the
    // legs' seconds before, on and after it.
    let wrap = |k: isize| -> usize {
        if looped { k.rem_euclid(n as isize) as usize } else { k.clamp(0, n as isize - 1) as usize }
    };
    let i = i as isize;
    let ps = [-1, 0, 1, 2].map(|d| shots[wrap(i + d)].pose);
    let secs = |k: isize| shots[wrap(k)].secs.max(1e-3);
    let (t0, t1, t2) = (secs(i - 1), secs(i), secs(i + 1));
    let (has_prev, has_next) = (looped || i > 0, looped || i + 2 < n as isize);
    let mut yaws = [ps[1].yaw; 4];
    for k in [0usize, 2, 3] {
        let from = if k == 0 { 1 } else { k - 1 };
        let d =
            (ps[k].yaw - yaws[from] + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        yaws[k] = yaws[from] + d;
    }
    let curve = |a: f32, b: f32, c: f32, d: f32| {
        let mb = if has_prev { (c - a) / (t0 + t1) } else { (c - b) / t1 };
        let mc = if has_next { (d - b) / (t1 + t2) } else { (c - b) / t1 };
        hermite(b, c, mb * t1, mc * t1, u)
    };
    let cm = |f: &dyn Fn(&Pose) -> f32| curve(f(&ps[0]), f(&ps[1]), f(&ps[2]), f(&ps[3]));
    let mut pose = Pose {
        eye: Vec3::new(cm(&|p| p.eye.x), cm(&|p| p.eye.y), cm(&|p| p.eye.z)),
        yaw: curve(yaws[0], yaws[1], yaws[2], yaws[3]),
        pitch: cm(&|p| p.pitch),
        roll: cm(&|p| p.roll),
        // Zoom in log space: a doubling takes as long either way.
        focal: cm(&|p| p.focal.ln()).exp(),
        focus: cm(&|p| p.focus.ln()).exp(),
    };
    pose.limit();
    Some(pose)
}

#[cfg(test)]
mod tests {
    fn photo() -> Photo {
        Photo {
            owner: "m".into(),
            pose: Pose { eye: Vec3::ZERO, yaw: 0.0, pitch: 0.0, roll: 0.0, focal: 350.0, focus: 5.0 },
            speed: 1.0,
            shots: Vec::new(),
            play: None,
            weather: None,
            minute: None,
            weather_want: None,
            minute_want: None,
            weather_since: WEATHER_GAP,
            minute_shown: None,
            dof: None,
            anim: Anim::default(),
        }
    }

    /// Weather changes come at most once a second (no flashing however fast they are asked); the hour sweeps to a
    /// new one and back to the real one before it is given back.
    #[test]
    fn looks_change_without_flashing() {
        let mut p = photo();
        let mut changes = 0;
        for i in 0..120 {
            p.weather_want = Some(if i % 2 == 0 { 6 } else { 1 });
            let before = p.weather;
            ease_looks(&mut p, Some(600.0), 1.0 / 60.0);
            changes += (p.weather != before) as u32;
        }
        assert!(changes <= 2, "{changes} changes in 2 s");
        let mut p = photo();
        p.minute_want = Some(960);
        ease_looks(&mut p, Some(360.0), 0.5);
        assert_eq!(p.minute, Some(540), "half a second: three hours on");
        for _ in 0..10 {
            ease_looks(&mut p, Some(360.0), 0.5);
        }
        assert_eq!(p.minute, Some(960));
        p.minute_want = None;
        for _ in 0..10 {
            ease_looks(&mut p, Some(360.0), 0.5);
        }
        assert_eq!(p.minute, None, "back on the real clock");
    }

    use super::*;

    fn pose(x: f32, yaw: f32) -> Pose {
        Pose { eye: Vec3::new(x, -2.0, 0.0), yaw, pitch: 0.0, roll: 0.0, focal: 350.0, focus: 5.0 }
    }

    fn shot(x: f32, yaw: f32, secs: f32) -> Shot {
        Shot { pose: pose(x, yaw), secs }
    }

    fn play_at(shots: &[Shot], at: f32, looped: bool) -> Option<Pose> {
        sample(shots, &Play { at, looped, from: 0, round: false })
    }

    /// The speed along x over a play, frame by frame at 60 fps: (start speed, end speed, largest change a frame).
    fn speeds(shots: &[Shot], from: usize) -> (f32, f32, f32) {
        let start: f32 = shots[..from].iter().map(|s| s.secs).sum();
        let end = length(shots, false);
        let x = |t: f32| sample(shots, &Play { at: t, looped: false, from, round: false }).unwrap().eye.x;
        let dt = 1.0 / 60.0;
        let (mut t, mut last, mut jump) = (start + dt, 0.0f32, 0.0f32);
        let v0 = (x(start + dt) - x(start)) / dt;
        while t <= end + 1e-4 {
            let v = (x(t) - x(t - dt)) / dt;
            jump = jump.max((v - last).abs());
            last = v;
            t += dt;
        }
        (v0, last, jump)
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
            let p = play_at(&shots, at, false).unwrap();
            assert!((p.eye.x - want).abs() < 1e-4, "at {at}: {}", p.eye.x);
        }
        assert_eq!(length(&shots, false), 5.0);
        assert_eq!(length(&shots, true), 9.0);
    }

    /// It starts and stops at rest, and never jumps: no step between frames at 60 fps is far off the path's speed.
    #[test]
    fn playback_is_smooth() {
        let shots = [shot(0.0, 0.0, 2.0), shot(10.0, 0.0, 2.0), shot(20.0, 0.0, 2.0), shot(30.0, 0.0, 2.0)];
        let x = |t: f32| play_at(&shots, t, false).unwrap().eye.x;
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

    /// Legs of different lengths join at one speed: a 1 s leg then a 10 s leg slow down smoothly, not in a step.
    #[test]
    fn uneven_legs_join_smoothly() {
        let shots = [shot(0.0, 0.0, 1.0), shot(10.0, 0.0, 10.0), shot(20.0, 0.0, 2.0), shot(30.0, 0.0, 2.0)];
        let x = |t: f32| play_at(&shots, t, false).unwrap().eye.x;
        let h = 1e-3;
        for joint in [1.0, 11.0] {
            let (before, after) = ((x(joint) - x(joint - h)) / h, (x(joint + h) - x(joint)) / h);
            assert!((before - after).abs() < 0.05 * before.abs().max(1.0), "at {joint}: {before} -> {after}");
        }
        let (v0, v1, _) = speeds(&shots, 0);
        assert!(v0.abs() < 1.0 && v1.abs() < 1.0, "rest at both ends: {v0} {v1}");
    }

    /// Played from a later shot, it starts there at rest.
    #[test]
    fn starts_at_rest_from_any_shot() {
        let shots = [shot(0.0, 0.0, 2.0), shot(10.0, 0.0, 2.0), shot(20.0, 0.0, 2.0), shot(30.0, 0.0, 2.0)];
        let (v0, _, jump) = speeds(&shots, 1);
        assert!(v0.abs() < 0.2, "start speed {v0}");
        assert!(jump < 0.4, "largest change a frame {jump}");
    }

    /// Yaw goes the short way round: from just under +pi to just over -pi is a small turn.
    #[test]
    fn yaw_takes_the_short_way() {
        let shots = [shot(0.0, 3.0, 2.0), shot(1.0, -3.0, 2.0)];
        let mid = play_at(&shots, 1.0, false).unwrap();
        let d = (mid.yaw - std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
        assert!(!(0.2..std::f32::consts::TAU - 0.2).contains(&d), "mid yaw {}", mid.yaw);
    }

    /// Looped, the last shot leads back to the first.
    #[test]
    fn loop_returns_to_the_first_shot() {
        let shots = [shot(0.0, 0.0, 1.0), shot(10.0, 0.0, 1.0)];
        let p = play_at(&shots, 1.5, true).unwrap();
        assert!(p.eye.x > 0.0 && p.eye.x < 10.0);
        assert!((play_at(&shots, 2.0, true).unwrap().eye.x - 0.0).abs() < 1e-4);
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

    /// A held animation shows the queues as they were at the hold, moved on by the scrub point, every frame alike:
    /// whatever the frame did to them meanwhile is undone.
    #[test]
    fn held_animation_shows_the_snapshot() {
        let mut q = super::super::actmotion::Queues { done: true, ..Default::default() };
        q.regions[0].clear();
        let mut snap = None;
        hold_anim(&mut snap, 1, 0.0, &mut q);
        assert!(snap.is_some() && !q.done, "held: no end mark");
        q.set_rate(2.0);
        let before = snap.as_ref().map(|s| format!("{:?}", s.1));
        hold_anim(&mut snap, 1, 0.0, &mut q);
        assert_eq!(before, snap.as_ref().map(|s| format!("{:?}", s.1)), "the snapshot is kept");
        hold_anim(&mut snap, 2, 0.0, &mut q);
        assert_eq!(snap.as_ref().map(|s| s.0), Some(2), "a new model takes a new snapshot");
    }
}
