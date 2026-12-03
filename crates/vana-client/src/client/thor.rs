//! The AYN Thor's second screen. Android's other display gets a `Presentation` and a `SurfaceView`
//! (`ThorScreen.java`). Its `ANativeWindow` becomes a second wgpu surface on the game's device. The pages are
//! drawn with the client's own menu frames and font (`thor_ui`), after the main frame. Nothing here talks to
//! the server. With no second display, or with `second_screen` off, the game loop is unchanged.

use super::equipsets::Set;

/// Map pixels across the companion map. 512 is the whole image (retail's fit). 48 is the closest,
/// the same floor as the game's minimap (owner asked for closer than retail's 4×; the map is drawn sharp).
pub(super) const MAP_SPAN: (f32, f32) = (48.0, 512.0);
/// The view a too-close saved span opens at. About a third of the map, wide enough to read.
pub(super) const MAP_SPAN_DEFAULT: f32 = 192.0;

/// A saved minimap span. Anything closer than [`MAP_SPAN`] opens at the wide default; anything
/// wider than the whole image clamps to it.
pub(super) fn companion_span(span: f32) -> f32 {
    if span < MAP_SPAN.0 { MAP_SPAN_DEFAULT } else { span.min(MAP_SPAN.1) }
}

/// One wheel notch, the same factor the minimap mod uses (`span * 1.25 ^ -notches`), kept inside
/// the companion's readable range.
pub(super) fn zoom_span(span: f32, notches: f32) -> f32 {
    (span * 1.25_f32.powf(-notches)).clamp(MAP_SPAN.0, MAP_SPAN.1)
}

/// Equipment slot to the retail 4×4 grid (column, row). Child id is `1 + col * 4 + row` (`equipwin`'s grid).
pub(super) fn grid_cell(slot: usize) -> (usize, usize) {
    let child = crate::inventory::SLOT_CHILD.get(slot).copied().unwrap_or(1) as usize;
    let i = child.saturating_sub(1);
    (i / 4, i % 4)
}

/// How well `set` matches what is worn. `Some(n)` is a match with `n` concrete slots (state 1 equip, state 2 empty).
/// State 0 (keep) is ignored. A set that specifies nothing does not match.
pub(super) fn set_score(set: &Set, worn: &[Option<u16>; 16]) -> Option<u16> {
    let mut score = 0u16;
    for slot in 0..16 {
        let state = set.state(slot);
        if state == 0 {
            continue;
        }
        score += 1;
        let want = set.entry(slot).2;
        let have = worn[slot].unwrap_or(0);
        let ok = match state {
            1 => have == want,
            2 => worn[slot].is_none(),
            _ => true,
        };
        if !ok {
            return None;
        }
    }
    (score > 0).then_some(score)
}

/// The name of the matching set with the most concrete slots. Ties keep the earlier set.
pub(super) fn best_set_name(sets: impl Iterator<Item = Set>, worn: &[Option<u16>; 16]) -> Option<String> {
    let mut best: Option<(u16, String)> = None;
    for set in sets {
        let Some(score) = set_score(&set, worn) else { continue };
        let name = crate::dat::font::decode_sjis(set.raw_name());
        let name = name.trim().to_string();
        if name.is_empty() {
            continue;
        }
        if best.as_ref().is_none_or(|(n, _)| score > *n) {
            best = Some((score, name));
        }
    }
    best.map(|(_, name)| name)
}

#[cfg(target_os = "android")]
use super::{Gfx, Phase};
#[cfg(any(test, target_os = "android"))]
use std::collections::HashMap;
#[cfg(target_os = "android")]
use std::sync::Mutex;
#[cfg(target_os = "android")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(any(test, target_os = "android"))]
use std::time::{Duration, Instant};

#[cfg(target_os = "android")]
const ACTIVE: Duration = Duration::from_millis(33);
/// The world moved (mobs walking, bars ticking) but nobody is touching the panel: 10 Hz is plenty for dots.
#[cfg(target_os = "android")]
const MOVING: Duration = Duration::from_millis(100);
#[cfg(target_os = "android")]
const IDLE: Duration = Duration::from_millis(200);
#[cfg(target_os = "android")]
#[link(name = "android")]
#[cfg(target_os = "android")]
unsafe extern "C" {
    fn ANativeWindow_fromSurface(env: *mut jni::sys::JNIEnv, surface: jni::sys::jobject) -> *mut std::ffi::c_void;
    fn ANativeWindow_release(window: *mut std::ffi::c_void);
}

#[cfg(any(test, target_os = "android"))]
#[derive(Clone, Copy)]
pub(crate) struct TouchEv {
    pub(crate) action: i32,
    pub(crate) id: i32,
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// 1 finger, 2 stylus, 4 eraser.
    pub(crate) tool: u8,
}

#[cfg(any(test, target_os = "android"))]
pub(crate) struct Pointers {
    pos: HashMap<i32, egui::Pos2>,
    primary: Option<i32>,
    /// Distance of the pinch, and the two pointer ids that started it. A later finger does not join the pair.
    pinch: Option<f32>,
    pinch_ids: Option<(i32, i32)>,
    down: bool,
    origin: egui::Pos2,
    last: egui::Pos2,
    moved: bool,
    down_at: Option<Instant>,
    /// The hold already crossed 450 ms, so it is not offered again until the finger lifts.
    long_armed: bool,
    /// The long press ran a command. The release is not also a tap.
    long_sent: bool,
    tool: HashMap<i32, u8>,
    /// Finger pointers ignored because a stylus is down. Their later moves must not become a pinch.
    swallowed: std::collections::HashSet<i32>,
}

#[cfg(any(test, target_os = "android"))]
impl Default for Pointers {
    fn default() -> Self {
        Self {
            pos: HashMap::new(),
            primary: None,
            pinch: None,
            pinch_ids: None,
            down: false,
            origin: egui::Pos2::ZERO,
            last: egui::Pos2::ZERO,
            moved: false,
            down_at: None,
            long_armed: false,
            long_sent: false,
            tool: HashMap::new(),
            swallowed: std::collections::HashSet::new(),
        }
    }
}

#[cfg(target_os = "android")]
struct View {
    window: usize,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    overlay: Option<super::map::Overlay>,
    map_key: String,
    map_size: [usize; 2],
    map_rgba: Option<std::sync::Arc<Vec<u8>>>,
    map_region: Option<super::map::Region>,
    pointers: Pointers,
    hash: Option<u64>,
    /// The last frame had nothing new, so the next ones can wait out the idle gap before hashing again.
    idle: bool,
    presented: Option<Instant>,
    span_dirty: bool,
    worn_key: Option<[u16; 16]>,
    set_name: Option<String>,
}

#[cfg(target_os = "android")]
struct Shared {
    window: usize,
    width: u32,
    height: u32,
    density: f32,
    hot_until: Option<Instant>,
    view: Option<View>,
    model: super::thor_ui::Model,
    /// Companion zoom while the saved minimap span is outside the companion's range. Kept off `minimap_span`
    /// so a pinch does not replace a main-map zoom of 52 with 192.
    span_hold: Option<f32>,
    /// L2 or R2 is held, so the zoom is not written until it lifts.
    pad_zoom: bool,
}

#[cfg(target_os = "android")]
impl Shared {
    const fn empty() -> Self {
        Self {
            window: 0,
            width: 0,
            height: 0,
            density: 1.0,
            hot_until: None,
            view: None,
            model: super::thor_ui::Model::new(),
            span_hold: None,
            pad_zoom: false,
        }
    }
}

#[cfg(target_os = "android")]
fn shared() -> std::sync::MutexGuard<'static, Shared> {
    static SHARED: Mutex<Shared> = Mutex::new(Shared::empty());
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(target_os = "android")]
struct TouchQ {
    ev: Vec<TouchEv>,
    /// Set when the queue overflowed and was cleared. The game thread resets pointer state, then drops the flag.
    reset: bool,
}

#[cfg(target_os = "android")]
fn touches() -> &'static Mutex<TouchQ> {
    static TOUCHES: Mutex<TouchQ> = Mutex::new(TouchQ { ev: Vec::new(), reset: false });
    &TOUCHES
}

#[cfg(target_os = "android")]
pub(super) fn touch_pending() -> bool {
    let q = touches().lock().unwrap_or_else(|e| e.into_inner());
    q.reset || !q.ev.is_empty()
}

/// The companion has a native window of non-zero size. While the main surface is gone, the loop schedules a
/// frame only when this is true and `second_screen` is on.
#[cfg(target_os = "android")]
pub(super) fn has_window() -> bool {
    let g = shared();
    g.window != 0 && g.width > 0 && g.height > 0
}

#[cfg(target_os = "android")]
fn release_window(window: usize) {
    if window != 0 {
        // SAFETY: `window` is an ANativeWindow we acquired with ANativeWindow_fromSurface, and the wgpu
        // surface that used it has already been dropped.
        unsafe { ANativeWindow_release(window as *mut std::ffi::c_void) };
    }
}

/// Drops the wgpu surface first, then releases the native window. Holds the companion lock, so a present
/// on the game thread finishes before the window goes away.
#[cfg(target_os = "android")]
fn drop_surface(g: &mut Shared) {
    g.view = None;
    release_window(g.window);
    g.window = 0;
    g.width = 0;
    g.height = 0;
    clear_touches();
    reset_wiki();
}

#[cfg(target_os = "android")]
pub(super) fn after_frame(
    phase: &mut Phase,
    cfg: &mut crate::config::Config,
    gfx: &mut Gfx,
    gu: Option<&mut super::game_ui::GameUi>,
) -> Option<Instant> {
    sync_enabled(cfg.second_screen, cfg.second_screen_user);
    if !cfg.second_screen {
        let mut g = shared();
        g.model.note_handwriting(cfg.thor_handwriting);
        stop_ink(&mut g.model);
        g.model.note_screen(false);
        park_ink(&mut g.model);
        push_wiki(&super::thor_ui::WikiCmd {
            show: false,
            url: String::new(),
            back: false,
            forward: false,
            home: false,
            rect: [0; 4],
        });
        return None;
    }
    let mut g = shared();
    g.model.note_handwriting(cfg.thor_handwriting);
    stop_ink(&mut g.model);
    if g.window == 0 || g.width == 0 || g.height == 0 {
        g.model.note_screen(false);
        park_ink(&mut g.model);
        return None;
    }
    g.model.note_screen(true);
    if g.view.as_ref().is_none_or(|v| v.window != g.window) {
        g.view = None;
        match View::open(gfx, g.window, g.width, g.height) {
            Ok(v) => g.view = Some(v),
            Err(e) => {
                log::warn!("thor: creating the companion surface: {e}");
                // Queued touches would make about_to_wait wake at once instead of waiting for this retry.
                drop(g);
                clear_touches();
                return Some(Instant::now() + Duration::from_millis(500));
            }
        }
    }
    let width = g.width.max(1);
    let height = g.height.max(1);
    {
        let view = g.view.as_mut().unwrap();
        if view.config.width != width || view.config.height != height {
            view.config.width = width;
            view.config.height = height;
            view.surface.configure(&gfx.gpu.device, &view.config);
        }
    }
    let now = Instant::now();
    let (ink_state, ink_text) = take_ink();
    if g.model.handwriting && (ink_state.is_some() || ink_text.is_some()) {
        if let Some(s) = ink_state {
            g.model.note_ink(s);
        }
        if let Some(t) = ink_text {
            g.model.note_ink_text(t);
        }
        g.hot_until = Some(now + Duration::from_millis(400));
    }
    let pending = touch_pending();
    let hot = g.hot_until.is_some_and(|t| now < t);
    // A finger still down (held Backspace) is touched, even after the 400 ms hot window.
    let finger = g.view.as_ref().is_some_and(|v| v.pointers.down);
    // The game calls this every frame. Skip the entity walk until this companion frame is actually due.
    if !pending && !hot && !finger {
        if let Some(view) = g.view.as_ref()
            && let Some(at) = view.presented
        {
            let interval = if view.idle { IDLE } else { MOVING };
            if at.elapsed() < interval {
                return Some(at + interval);
            }
        }
    }
    let stored = stored_span(phase, cfg);
    // A saved span outside 48..512 is shown wide, and a later pinch stays on the companion. It is not written
    // back onto the minimap. A span already in range still is: the two zooms share one number, as before.
    let outside = !span_in_range(stored);
    if !outside {
        g.span_hold = None;
    }
    let span_now = g.span_hold.unwrap_or_else(|| companion_span(stored));
    let screen = [width, height];
    let region = g.view.as_ref().and_then(|v| v.map_region);
    let hash = state_hash(phase, &g.model, span_now, region, screen, g.density) ^ view_key(g.view.as_ref());
    let dirty = pending || hot || finger || g.view.as_ref().is_none_or(|v| v.hash != Some(hash));
    let interval = if pending || hot || finger {
        ACTIVE
    } else if dirty {
        MOVING
    } else {
        IDLE
    };
    if let Some(at) = g.view.as_ref().and_then(|v| v.presented)
        && at.elapsed() < interval
    {
        return Some(at + interval);
    }

    let mut span = span_now;
    let tab0 = g.model.tab;
    let gesture = {
        // Pinch zoom is the map. A pinch on another tab must not change the minimap span.
        let zoom = g.model.tab == 0;
        let view = g.view.as_mut().unwrap();
        take_touches(&mut view.pointers, if zoom { Some(&mut span) } else { None })
    };
    let gesturing = g.view.as_ref().is_some_and(|v| v.pointers.pinch.is_some() || v.pointers.down);
    if gesture.down.is_some() || gesture.tap.is_some() || gesture.drag.is_some() || gesture.long || gesture.cancelled {
        g.hot_until = Some(now + Duration::from_millis(400));
    }
    let layout = super::thor_logic::screen_layout([width, height], g.density);
    let noted = drain_noted();
    g.model.absorb(noted, cfg);
    {
        let world = match phase {
            Phase::World(w) => Some(w.as_mut()),
            _ => None,
        };
        if g.model.apply(world, cfg, &gesture, layout.size, [width, height], &mut span) {
            // Only a control that did something with the hold swallows the tap.
            g.view.as_mut().unwrap().pointers.long_sent = true;
        }
    }
    // Stylus ink is recognised even when the gamepad is on the game. The call only posts to the UI thread.
    let ink = take_ink_job(&mut g.model, [width, height], layout.size);
    let handwriting = g.model.handwriting;
    if send_ink(&ink, cfg.thor_ink_wifi, handwriting) {
        // The call never reached Java, so no callback will clear the wait.
        g.model.note_ink_text(Vec::new());
    }
    if g.model.tab != tab0 {
        g.hot_until = Some(now + Duration::from_millis(400));
    }
    prepare_map(phase, g.view.as_mut().unwrap());
    refresh_set(phase, g.view.as_mut().unwrap());
    let paint = paint_side(&mut g, gfx, gu, phase, span, [width, height], &layout);
    match paint {
        Ok(true) => {}
        // The menu renderer is created by the main UI. Keep this surface and try again shortly.
        Ok(false) => return Some(Instant::now() + Duration::from_millis(50)),
        Err(e) => {
            log::warn!("thor: companion frame: {e}");
            // The window stays. The surface is dropped and rebuilt on a later frame.
            g.view = None;
            return Some(Instant::now() + Duration::from_millis(500));
        }
    }
    let tab_now = g.model.tab;
    let pad_zoom = g.pad_zoom;
    let wiki = g.model.take_wiki([width, height], layout.size, layout.menu);
    let region = g.view.as_ref().and_then(|v| v.map_region);
    let hashed = state_hash(phase, &g.model, span, region, screen, g.density) ^ view_key(g.view.as_ref());
    {
        let view = g.view.as_mut().unwrap();
        view.hash = Some(hashed);
        view.presented = Some(Instant::now());
        let zoomed = (span - span_now).abs() > 0.01;
        let held = view.pointers.down;
        view.idle = !(dirty || tab_now != tab0 || zoomed || held);
        if zoomed {
            view.span_dirty = true;
        }
        let save_zoom = view.span_dirty && !gesturing && !view.pointers.down && !pad_zoom;
        if save_zoom {
            view.span_dirty = false;
        }
        if !outside && save_zoom {
            apply_span(phase, cfg, span, true);
        } else if !outside && zoomed {
            apply_span(phase, cfg, span, false);
        }
    }
    if outside && (span - span_now).abs() > 0.01 {
        g.span_hold = Some(span.clamp(MAP_SPAN.0, MAP_SPAN.1));
    }
    let held = g.view.as_ref().is_some_and(|v| v.pointers.down);
    drop(g);
    // JNI after the companion mutex is released. setSecondScreen and setWiki both hop to the UI thread.
    push_wiki(&wiki);
    let next = if dirty || tab_now != tab0 || (span - span_now).abs() > 0.01 || held { ACTIVE } else { IDLE };
    Some(Instant::now() + next)
}

#[cfg(target_os = "android")]
fn sync_enabled(on: bool, asked: bool) {
    static APPLIED: Mutex<Option<(bool, bool)>> = Mutex::new(None);
    {
        let applied = APPLIED.lock().unwrap_or_else(|e| e.into_inner());
        if *applied == Some((on, asked)) {
            return;
        }
    }
    if set_java(on, asked).is_ok() {
        *APPLIED.lock().unwrap_or_else(|e| e.into_inner()) = Some((on, asked));
    }
}

#[cfg(target_os = "android")]
fn set_java(on: bool, asked: bool) -> anyhow::Result<()> {
    crate::android_fs::with_activity(|env, activity| {
        env.call_method(
            activity,
            "setSecondScreen",
            "(ZZ)V",
            &[jni::objects::JValue::from(on), jni::objects::JValue::from(asked)],
        )?;
        Ok(())
    })
}

/// Config → Export. Diagnostics and the redacted config go to Download. Secrets are stripped.
#[cfg(target_os = "android")]
pub(super) fn write_exports(cfg: &crate::config::Config, diag: bool, config: bool) {
    if config {
        match write_download("vana-thor-config.json", cfg.redacted_json().as_bytes()) {
            Ok(p) => log::info!("thor: wrote {}", p.display()),
            Err(e) => log::warn!("thor: export config: {e}"),
        }
    }
    if diag {
        let text = diagnostics_body(cfg);
        match write_download("vana-thor-diagnostics.txt", text.as_bytes()) {
            Ok(p) => log::info!("thor: wrote {}", p.display()),
            Err(e) => log::warn!("thor: export diagnostics: {e}"),
        }
    }
}

#[cfg(target_os = "android")]
fn write_download(name: &str, bytes: &[u8]) -> Result<std::path::PathBuf, String> {
    let mut last = String::from("no download directory");
    for dir in ["/sdcard/Download", "/storage/emulated/0/Download"] {
        let path = std::path::PathBuf::from(dir).join(name);
        if let Err(e) = std::fs::create_dir_all(dir) {
            last = e.to_string();
            continue;
        }
        match std::fs::write(&path, bytes) {
            Ok(()) => return Ok(path),
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

#[cfg(target_os = "android")]
fn diagnostics_body(cfg: &crate::config::Config) -> String {
    let device = device_dump();
    let (head, log_src) = device.split_once("\n---log---\n").unwrap_or((device.as_str(), ""));
    let mut logs: Vec<(u64, String)> = Vec::new();
    for line in log_src.lines() {
        push_diag_log(&mut logs, line);
    }
    for line in crate::android_log::recent_lines() {
        push_diag_log(&mut logs, &line);
    }
    logs.sort_by_key(|l| l.0);
    if logs.len() > 300 {
        logs.drain(0..logs.len() - 300);
    }
    let log_text = logs.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>().join("\n");
    let text = format!(
        "{head}\nsecond_screen={}\nframe_limit={}\nthor_fps_migrated={}\n\nlog\n{log_text}\n",
        cfg.second_screen, cfg.frame_limit, cfg.thor_fps_migrated
    );
    crate::config::redact_secrets(&text, &cfg.secret_strings())
}

#[cfg(target_os = "android")]
fn push_diag_log(out: &mut Vec<(u64, String)>, line: &str) {
    if line.is_empty() {
        return;
    }
    let (ms, rest) = line.split_once('\t').unwrap_or(("0", line));
    out.push((ms.parse::<u64>().unwrap_or(0), rest.to_string()));
}

#[cfg(target_os = "android")]
fn device_dump() -> String {
    crate::android_fs::with_activity(|env, activity| {
        let v = env.call_method(activity, "diagnosticsDump", "()Ljava/lang/String;", &[])?.l()?;
        let j = jni::objects::JString::from(v);
        Ok(env.get_string(&j)?.to_string_lossy().into_owned())
    })
    .unwrap_or_else(|e| format!("device info unavailable: {e:#}\n"))
}

#[cfg(target_os = "android")]
fn stored_span(phase: &Phase, cfg: &crate::config::Config) -> f32 {
    match phase {
        Phase::World(w) => w.minimap_span,
        _ => cfg.minimap_span,
    }
}

/// True when the saved minimap span is already a legal companion zoom, so a companion pinch may update it.
fn span_in_range(span: f32) -> bool {
    span >= MAP_SPAN.0 && span <= MAP_SPAN.1
}

#[cfg(target_os = "android")]
fn apply_span(phase: &mut Phase, cfg: &mut crate::config::Config, span: f32, save: bool) {
    let span = span.clamp(MAP_SPAN.0, MAP_SPAN.1);
    if let Phase::World(w) = phase {
        w.minimap_span = span;
        if save {
            w.minimap_dirty = true;
        }
    } else if (cfg.minimap_span - span).abs() > 0.01 {
        cfg.minimap_span = span;
        if save && let Err(e) = cfg.save() {
            log::warn!("thor: saving the zoom: {e:#}");
        }
    }
}

/// What the view itself holds that a tab draws: the map picture's key (a later HD image of the same region) and the
/// matched equip-set name. Both change without anything in the world moving.
#[cfg(target_os = "android")]
fn view_key(view: Option<&View>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut s = std::collections::hash_map::DefaultHasher::new();
    if let Some(v) = view {
        v.map_key.hash(&mut s);
        v.set_name.hash(&mut s);
    }
    s.finish()
}

#[cfg(target_os = "android")]
fn state_hash(
    phase: &Phase,
    model: &super::thor_ui::Model,
    span: f32,
    region: Option<super::map::Region>,
    screen: [u32; 2],
    density: f32,
) -> u64 {
    // Only what the open tab draws. A mob walking off the map, or anywhere while another tab is up,
    // must not keep the panel dirty (that holds it at 10 Hz).
    let mut h = (model.tab as u64) << 56 | (span.round() as u64) ^ model.stamp();
    h ^= WIKI_EXTERNAL.load(Ordering::Relaxed) as u64;
    h ^= density.to_bits() as u64;
    let Phase::World(w) = phase else { return h ^ 0x9e37 };
    match model.tab {
        0 => hash_map(h, w, span, region, screen, density),
        1 => hash_gear(h, w),
        2 => hash_party(h, w),
        3 => hash_items(h, w, model.bag),
        4 => hash_keys(h, w),
        // Chat: the filtered log. Other tabs must not wake on battle text.
        super::thor_logic::CHAT_TAB => {
            h = mix(h, w.chat.len() as u64);
            h = mix(h, w.chat.edits());
            h = mix(h, w.chat.start() as u64);
            mix(h, model.chat.bits())
        }
        // Wiki and GM: the quick links are the quest and mission titles in the log.
        _ => {
            use std::hash::{Hash, Hasher};
            let mut s = std::collections::hash_map::DefaultHasher::new();
            super::thor_ui::quest_titles(Some(w)).hash(&mut s);
            mix(h, s.finish())
        }
    }
}

#[cfg(target_os = "android")]
fn hash_map(
    mut h: u64,
    w: &super::World,
    span: f32,
    region: Option<super::map::Region>,
    screen: [u32; 2],
    density: f32,
) -> u64 {
    h ^= w.pos_zone as u64;
    h = mix(h, (w.pos.x * 10.0) as i32 as u64);
    h = mix(h, (w.pos.z * 10.0) as i32 as u64);
    let face = w.net.me.lock().ok().map(|m| super::event::rad_of(m.dir)).unwrap_or(0.0);
    h = mix(h, (face * 8.0) as i32 as u64);
    h = mix(h, w.target.unwrap_or(0) as u64);
    h = mix(h, w.party.own_flags as u64);
    for m in w.party.members() {
        h = mix(h, m.id as u64 ^ (m.flags as u64) << 32);
    }
    let Some(region) = region else { return h };
    let Some(half) = map_halves(span, region, screen, density) else { return h };
    // XOR so a spawn outside the window cannot reshuffle the hash.
    let mut acc = 0u64;
    for (id, e) in &w.entities {
        if *id == w.my_id || !super::radar::shown(e) || !in_view(w, e, half) {
            continue;
        }
        let mut eh = mix(0, *id as u64);
        eh = mix(eh, (e.pos.x * 10.0) as i32 as u64);
        eh = mix(eh, (e.pos.z * 10.0) as i32 as u64);
        eh = mix(eh, e.claim as u64);
        eh = mix(
            eh,
            e.motion.status as u64 ^ ((e.marks.yell as u64) << 8) ^ ((e.flags as u64) << 16) ^ ((e.mob as u64) << 24),
        );
        acc ^= eh;
    }
    mix(h, acc)
}

#[cfg(target_os = "android")]
fn hash_gear(mut h: u64, w: &super::World) -> u64 {
    if let Some((hp, mp, tp, _, _)) = w.vitals {
        h = mix(h, hp as u64);
        h = mix(h, mp as u64);
        h = mix(h, tp as u64);
    }
    for slot in 0..16 {
        h = mix(h, worn_id(w, slot).unwrap_or(0) as u64);
    }
    if let Some(st) = w.stats.as_ref() {
        h = mix(h, st.atk as u64);
        h = mix(h, st.def as u64);
        for (i, v) in st.base.iter().enumerate() {
            h = mix(h, *v as u64 ^ (st.adj[i] as u64) << 16 ^ i as u64);
        }
        for (i, v) in st.elem.iter().enumerate() {
            h = mix(h, *v as u64 ^ i as u64);
        }
    }
    h
}

#[cfg(target_os = "android")]
fn hash_party(mut h: u64, w: &super::World) -> u64 {
    h = mix(h, w.target.unwrap_or(0) as u64);
    if let Some(e) = w.target.and_then(|id| w.entities.get(&id)) {
        h = mix(h, e.hpp as u64 ^ (e.name.len() as u64) << 8);
    }
    for (i, m) in w.party.party().enumerate().take(6) {
        h = mix(
            h,
            m.id as u64
                ^ ((m.hpp as u64) << 24)
                ^ ((m.mpp as u64) << 16)
                ^ m.tp as u64
                ^ (m.zone as u64) << 40
                ^ i as u64,
        );
        // A member joining in the same slot with the same bars: the name is what changes on screen.
        for b in m.name.bytes() {
            h = mix(h, b as u64);
        }
    }
    h
}

#[cfg(target_os = "android")]
fn hash_items(mut h: u64, w: &super::World, bag: u8) -> u64 {
    h = mix(h, w.inv.gil() as u64);
    h ^= w.mh_floors as u64;
    h = mix(h, w.inv.sizes2.get(4).copied().unwrap_or(0) as u64);
    for (i, s) in w.inv.sizes.iter().enumerate() {
        h = mix(h, (*s as u64) << 8 ^ i as u64);
    }
    // The open bag only. A change in another container is not on this page.
    let mut acc = 0u64;
    for (&(c, i), &(id, count)) in &w.inv.slots {
        if c != bag {
            continue;
        }
        acc ^= mix(0, (i as u64) << 16 ^ id as u64 ^ count as u64);
    }
    mix(h, acc)
}

#[cfg(target_os = "android")]
fn hash_keys(mut h: u64, w: &super::World) -> u64 {
    h ^= w.typing as u64;
    h = mix(h, w.chat_input.len() as u64);
    for b in w.chat_input.bytes().take(64) {
        h = mix(h, b as u64);
    }
    h
}

#[cfg(target_os = "android")]
fn mix(h: u64, v: u64) -> u64 {
    h.wrapping_mul(0x100000001b3).wrapping_add(v)
}

#[cfg(target_os = "android")]
fn worn_id(w: &super::World, slot: usize) -> Option<u16> {
    let (c, i) = w.inv.equip.get(slot).copied().flatten()?;
    let (id, _) = w.inv.slots.get(&(c, i)).copied()?;
    (id != 0).then_some(id)
}

#[cfg(target_os = "android")]
fn worn_ids(w: &super::World) -> [Option<u16>; 16] {
    std::array::from_fn(|slot| worn_id(w, slot))
}

#[cfg(target_os = "android")]
fn paint_side(
    g: &mut Shared,
    gfx: &mut Gfx,
    gu: Option<&mut super::game_ui::GameUi>,
    phase: &Phase,
    span: f32,
    screen: [u32; 2],
    layout: &super::thor_logic::ScreenLayout,
) -> Result<bool, String> {
    let Some(gu) = gu else { return Ok(false) };
    // The frame borrows the surface inside `g`. The page model is lifted out so the draw can borrow it too.
    let mut model = std::mem::replace(&mut g.model, super::thor_ui::Model::new());
    let density = g.density;
    let result = (|| {
        let view = g.view.as_mut().ok_or("no companion view")?;
        let frame = match view.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            other => return Err(format!("no frame ({other:?})")),
        };
        let target = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let format = view.config.format;
        let dots = dots_for(phase, view, span, screen, density);
        let set_name = view.set_name.clone();
        let map_name = view.map_key.clone();
        let map_size = view.map_size;
        let map_rgba = view.map_rgba.clone();
        let map_region = view.map_region;
        let facing = facing_of(phase);
        let pos = match phase {
            Phase::World(w) => (w.pos.x, w.pos.z),
            _ => (0.0, 0.0),
        };
        let external = WIKI_EXTERNAL.load(Ordering::Relaxed);
        let mut encoder =
            gfx.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("thor") });
        let drawn = gu.render_side(
            &gfx.gpu,
            format,
            &mut encoder,
            &target,
            layout.size,
            screen,
            wgpu::Color { r: 0.05, g: 0.04, b: 0.03, a: 1.0 },
            |gu| {
                let map = match (map_rgba.as_ref(), map_region) {
                    (Some(rgba), Some(region)) if !map_name.is_empty() => Some(super::thor_ui::MapIn {
                        name: &map_name,
                        size: map_size,
                        rgba,
                        region,
                        pos,
                        facing,
                        dots: &dots,
                    }),
                    _ => None,
                };
                let world = match phase {
                    Phase::World(w) => Some(w.as_ref()),
                    _ => None,
                };
                model.hand = super::thor_focus::focused();
                model.draw(world, gu, layout, screen, span, map, set_name.as_deref(), external);
            },
        );
        if !drawn {
            drop(frame);
            return Ok(false);
        }
        gfx.gpu.queue.submit(std::iter::once(encoder.finish()));
        gfx.gpu.queue.present(frame);
        Ok(true)
    })();
    g.model = model;
    result
}

#[cfg(target_os = "android")]
fn facing_of(phase: &Phase) -> f32 {
    let Phase::World(w) = phase else { return 0.0 };
    w.net.me.lock().ok().map(|m| super::event::rad_of(m.dir)).unwrap_or(0.0)
}

/// One map dot. The notable-monster name is the catalog entry for the full server id.
#[cfg(any(test, target_os = "android"))]
fn dot_of(id: u32, x: f32, z: f32, kind: super::thor_ui::Mark, target: bool) -> super::thor_ui::Dot {
    super::thor_ui::Dot { x, z, kind, target, nm: super::nmcat::name(id) }
}

/// Half-width and half-height of the map window, in world units, plus a yalm so an edge marker is not popped.
#[cfg(target_os = "android")]
fn map_halves(span: f32, region: super::map::Region, screen: [u32; 2], density: f32) -> Option<(f32, f32)> {
    let ppu = super::minimap::px_per_unit(&region);
    if ppu <= 0.0 {
        return None;
    }
    let map = super::thor_logic::map_layout(&super::thor_logic::screen_layout(screen, density)).map;
    let half_w = span * 0.5 / ppu + 1.0;
    let half_h = half_w * map[3] / map[2].max(1.0);
    Some((half_w, half_h))
}

#[cfg(target_os = "android")]
fn in_view(w: &super::World, e: &super::Entity, half: (f32, f32)) -> bool {
    (e.pos.x - w.pos.x).abs() <= half.0 && (e.pos.z - w.pos.z).abs() <= half.1
}

/// Retail name colours, as distinct shapes: party cyan, alliance blue, other players white, NPCs green,
/// mobs pale yellow / red / magenta / orange (unclaimed, our claim, someone else's, call for help).
#[cfg(target_os = "android")]
fn mark_of(w: &super::World, id: u32, e: &super::Entity) -> super::thor_ui::Mark {
    use super::thor_ui::Mark;
    // Same order as the name plate: dead, then claim, then party, then call for help.
    if matches!(e.motion.status, 2 | 3) {
        return Mark::Dead;
    }
    let monster = e.flags & 1 != 0 || e.mob;
    if monster && e.claim != 0 {
        let own = w.party.own_flags & 3;
        if e.claim == w.my_id {
            return Mark::Ours;
        }
        return match w.party.members().find(|m| m.id == e.claim) {
            Some(m) if m.flags & 3 == own => Mark::Ours,
            _ => Mark::Other,
        };
    }
    if id >> 24 == 0 {
        if w.party.party().any(|m| m.id == id) {
            return Mark::Party;
        }
        if w.party.members().any(|m| m.id == id) {
            return Mark::Alliance;
        }
        return Mark::Pc;
    }
    if e.marks.yell {
        return Mark::Aggro;
    }
    if monster { Mark::Mob } else { Mark::Npc }
}

#[cfg(target_os = "android")]
fn dots_for(phase: &Phase, view: &View, span: f32, screen: [u32; 2], density: f32) -> Vec<super::thor_ui::Dot> {
    let Some(region) = view.map_region else { return Vec::new() };
    let Phase::World(w) = phase else { return Vec::new() };
    let Some(half) = map_halves(span, region, screen, density) else { return Vec::new() };
    let mut dots = Vec::new();
    for (id, e) in &w.entities {
        if *id == w.my_id || !super::radar::shown(e) || !in_view(w, e, half) {
            continue;
        }
        let dot = dot_of(*id, e.pos.x, e.pos.z, mark_of(w, *id, e), w.target == Some(*id));
        if let Some(name) = dot.nm {
            note_nm(w.pos_zone, *id, name);
        }
        dots.push(dot);
    }
    dots
}

/// Once per zone: an NM id just became a map dot. `log::debug` is silent unless FFXI_LOG=debug.
#[cfg(target_os = "android")]
fn note_nm(zone: u16, id: u32, name: &str) {
    use std::sync::Mutex;
    static SEEN: Mutex<(u16, Vec<u32>)> = Mutex::new((u16::MAX, Vec::new()));
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.0 != zone {
        *seen = (zone, Vec::new());
    }
    if seen.1.contains(&id) {
        return;
    }
    seen.1.push(id);
    log::debug!("companion map: NM {name} id {id} ({id:#x}) zone {zone}");
}

/// Stylus or the eraser end. A finger beside either one is a palm.
#[cfg(any(test, target_os = "android"))]
fn is_stylus(tool: u8) -> bool {
    matches!(tool, 2 | 4)
}

/// A second contact cancels a swipe. Anything that is not a stylus or eraser, resting beside one, is a palm.
/// Java reports a finger as 1 and everything else that is not a stylus as 0, so 0 is a palm too.
#[cfg(any(test, target_os = "android"))]
fn extra_pointer_cancels(primary_tool: u8, extra_tools: &[u8]) -> bool {
    if extra_tools.is_empty() {
        return false;
    }
    if is_stylus(primary_tool) && extra_tools.iter().all(|tool| !is_stylus(*tool)) {
        return false;
    }
    true
}

#[cfg(any(test, target_os = "android"))]
fn stylus_is_primary(pointers: &Pointers) -> bool {
    pointers.primary.and_then(|id| pointers.tool.get(&id).copied()).is_some_and(is_stylus)
}

#[cfg(any(test, target_os = "android"))]
fn contacts_cancel(pointers: &Pointers) -> bool {
    // One finger left after the primary lifts is not a second pointer. Two fingers still pinch.
    if pointers.pos.len() < 2 {
        return false;
    }
    let primary_tool = pointers.primary.and_then(|id| pointers.tool.get(&id).copied()).unwrap_or(0);
    let extras: Vec<u8> = pointers
        .pos
        .keys()
        .filter(|id| pointers.primary != Some(**id))
        .map(|id| pointers.tool.get(id).copied().unwrap_or(0))
        .collect();
    extra_pointer_cancels(primary_tool, &extras)
}

#[cfg(target_os = "android")]
fn take_touches(pointers: &mut Pointers, span: Option<&mut f32>) -> super::thor_ui::Gesture {
    let (batch, reset) = {
        let mut q = touches().lock().unwrap_or_else(|e| e.into_inner());
        let reset = q.reset;
        q.reset = false;
        (std::mem::take(&mut q.ev), reset)
    };
    gesture_from_batch(pointers, batch, reset, span)
}

#[cfg(any(test, target_os = "android"))]
pub(crate) fn gesture_from_batch(
    pointers: &mut Pointers,
    batch: Vec<TouchEv>,
    reset: bool,
    mut span: Option<&mut f32>,
) -> super::thor_ui::Gesture {
    let mut gesture = super::thor_ui::Gesture::default();
    // Overflow threw the queue away. Forget every finger so the next event starts clean, and do not click.
    if reset {
        *pointers = Pointers::default();
        gesture.cancelled = true;
    }
    // Down-then-up of one id is a tap. Up-then-down is a new finger, even when the id is reused.
    let mut down_id: Option<i32> = None;
    for t in batch {
        let p = egui::pos2(t.x, t.y);
        // A stylus is drawing. A finger beside it is a palm: it does not pinch, scroll, or cancel the swipe.
        // Moves are included. Android reports every pointer on ACTION_MOVE, not only the one that moved.
        let palm =
            !is_stylus(t.tool) && (stylus_is_primary(pointers) || pointers.tool.values().any(|tool| is_stylus(*tool)));
        if palm && t.action != 3 {
            if matches!(t.action, 1 | 6) {
                pointers.swallowed.remove(&t.id);
            } else {
                pointers.swallowed.insert(t.id);
            }
            pointers.pos.remove(&t.id);
            pointers.tool.remove(&t.id);
            continue;
        }
        if pointers.swallowed.contains(&t.id) && t.action != 3 {
            if matches!(t.action, 1 | 6) {
                pointers.swallowed.remove(&t.id);
            }
            continue;
        }
        match t.action {
            0 | 5 => {
                // The stylus replaces a finger that was already down, so the palm does not own the gesture.
                if is_stylus(t.tool)
                    && pointers.primary.is_some_and(|id| !pointers.tool.get(&id).copied().is_some_and(is_stylus))
                {
                    let fingers: Vec<i32> = pointers
                        .pos
                        .keys()
                        .copied()
                        .filter(|id| !pointers.tool.get(id).copied().is_some_and(is_stylus))
                        .collect();
                    for id in fingers {
                        pointers.swallowed.insert(id);
                    }
                    pointers.pos.clear();
                    pointers.tool.retain(|_, tool| is_stylus(*tool));
                    pointers.primary = None;
                    pointers.down = false;
                    pointers.pinch = None;
                    pointers.pinch_ids = None;
                    pointers.moved = false;
                    gesture.cancelled = true;
                }
                pointers.pos.insert(t.id, p);
                pointers.tool.insert(t.id, t.tool);
                if pointers.primary.is_none() {
                    pointers.primary = Some(t.id);
                    pointers.down = true;
                    pointers.origin = p;
                    pointers.last = p;
                    pointers.moved = false;
                    pointers.down_at = Some(Instant::now());
                    pointers.long_armed = false;
                    pointers.long_sent = false;
                    gesture.down = Some([t.x, t.y]);
                    // `pos` and `drag` still describe the finger that lifted. Park them, then start
                    // this finger clean. A later up of this finger must not look like that lift.
                    if gesture.lift.is_some() {
                        gesture.same_finger = false;
                        // A later up of this new finger overwrites `tap`. Keep the key that lifted.
                        gesture.prior_tap = gesture.tap;
                    }
                    if gesture.lift.is_some() || gesture.pos.is_some() || gesture.drag.is_some() {
                        gesture.lifted_pos = gesture.pos.or(gesture.lift);
                        // The up can sit off the last move. The new finger's up replaces `lift`.
                        gesture.lifted_up = gesture.lift;
                        gesture.lifted_drag = gesture.drag;
                    }
                    gesture.pos = None;
                    gesture.drag = None;
                    down_id = Some(t.id);
                } else if pointers.down && pointers.pos.len() >= 2 && contacts_cancel(pointers) {
                    // A second finger is a pinch, not a click. The swipe must not decode this trail.
                    // A finger beside a stylus is a palm and is not this second pointer.
                    pointers.down = false;
                    pointers.moved = true;
                    gesture.down = None;
                    gesture.second = true;
                    if let Some(span) = span.as_deref_mut() {
                        pinch(pointers, span);
                    }
                }
            }
            // ACTION_CANCEL is one event for the gesture. It is not a tap.
            3 => {
                *pointers = Pointers::default();
                gesture = super::thor_ui::Gesture { cancelled: true, ..Default::default() };
                down_id = None;
            }
            1 | 6 => {
                let lifting = pointers.primary == Some(t.id);
                pointers.pos.remove(&t.id);
                pointers.tool.remove(&t.id);
                if lifting {
                    // A long press already did its job. Releasing it must not also tap.
                    if pointers.down && !pointers.moved && !pointers.long_sent && !gesture.cancelled {
                        gesture.tap = Some([t.x, t.y]);
                    }
                    // The lift's point finishes a swipe. A new finger in this batch must not replace it.
                    gesture.lift = Some([t.x, t.y]);
                    pointers.down = false;
                    pointers.primary = None;
                    // Down, then up, and nobody else is still down. This is that contact even when
                    // a different finger lifted earlier in the batch (`prior_tap`).
                    if down_id == Some(t.id) && pointers.pos.is_empty() {
                        gesture.same_finger = true;
                    }
                }
                let pair_gone = pointers
                    .pinch_ids
                    .is_some_and(|(a, b)| !pointers.pos.contains_key(&a) || !pointers.pos.contains_key(&b));
                if pointers.pos.len() < 2 || pair_gone {
                    pointers.pinch = None;
                    pointers.pinch_ids = None;
                }
            }
            2 => {
                pointers.pos.insert(t.id, p);
                if pointers.pos.len() >= 2 && contacts_cancel(pointers) {
                    if pointers.down {
                        pointers.down = false;
                        pointers.moved = true;
                        gesture.down = None;
                        gesture.second = true;
                    }
                    if let Some(span) = span.as_deref_mut() {
                        pinch(pointers, span);
                    }
                } else if pointers.primary == Some(t.id) && pointers.down {
                    if (p - pointers.origin).length() > 12.0 {
                        pointers.moved = true;
                    }
                    let d = p - pointers.last;
                    pointers.last = p;
                    if pointers.moved {
                        // `drag` misses the travel before this slide counted. Strokes read `pos`, which is the finger.
                        gesture.pos = Some([t.x, t.y]);
                        let prev = gesture.drag.unwrap_or([0.0, 0.0]);
                        gesture.drag = Some([prev[0] + d.x, prev[1] + d.y]);
                    }
                }
            }
            _ => {}
        }
    }
    // Offer the long press once. The page decides whether this control has one; if it does not, the
    // release is still a tap (`long_sent` stays clear).
    if pointers.down
        && !pointers.moved
        && !pointers.long_armed
        && !pointers.long_sent
        && pointers.down_at.is_some_and(|t| t.elapsed() >= Duration::from_millis(450))
    {
        pointers.long_armed = true;
        gesture.long = true;
    }
    gesture.moved = pointers.moved;
    gesture.pointer = pointers.primary.unwrap_or(0);
    // A finger left in the map from before the stylus was primary must not cancel the swipe.
    if stylus_is_primary(pointers) {
        let palms: Vec<i32> = pointers
            .pos
            .keys()
            .copied()
            .filter(|id| pointers.primary != Some(*id) && !pointers.tool.get(id).copied().is_some_and(is_stylus))
            .collect();
        for id in palms {
            pointers.pos.remove(&id);
            pointers.tool.remove(&id);
            pointers.swallowed.insert(id);
        }
    }
    // A second finger ends the swipe. The model drops the trail instead of decoding it.
    // One finger left after the primary lifts is not that second finger (`contacts_cancel`).
    if !gesture.cancelled && pointers.pos.len() >= 2 && contacts_cancel(pointers) {
        gesture.second = true;
    }
    gesture.tool = pointers.primary.and_then(|id| pointers.tool.get(&id).copied()).unwrap_or(0);
    gesture.stylus = pointers.tool.values().any(|t| is_stylus(*t));
    if pointers.down {
        gesture.held_ms = pointers.down_at.map(|t| t.elapsed().as_millis().min(u128::from(u32::MAX)) as u32);
    }
    gesture
}

#[cfg(target_os = "android")]
static NOTED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A sent line whose first token is a `/` command, other than a chat channel. Hardware and companion
/// Enter both come through here.
#[cfg(target_os = "android")]
pub(super) fn note_command(line: &str) {
    let Some(cmd) = super::thor_logic::command_chip(line) else { return };
    let mut v = NOTED.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|c| c != &cmd);
    v.insert(0, cmd);
    v.truncate(8);
}

#[cfg(target_os = "android")]
fn drain_noted() -> Vec<String> {
    std::mem::take(&mut *NOTED.lock().unwrap_or_else(|e| e.into_inner()))
}

#[cfg(target_os = "android")]
static WIKI_EXTERNAL: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "android")]
static WIKI_SENT: Mutex<Option<(bool, String, [i32; 4])>> = Mutex::new(None);

#[cfg(target_os = "android")]
fn reset_wiki() {
    *WIKI_SENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    WIKI_EXTERNAL.store(false, Ordering::Relaxed);
}

#[cfg(target_os = "android")]
fn push_wiki(cmd: &super::thor_ui::WikiCmd) {
    let key = (cmd.show, cmd.url.clone(), cmd.rect);
    let mut sent = WIKI_SENT.lock().unwrap_or_else(|e| e.into_inner());
    let same = sent.as_ref().is_some_and(|s| *s == key) && !cmd.back && !cmd.forward && !cmd.home;
    if same {
        return;
    }
    if set_wiki(cmd).is_ok() {
        *sent = Some(key);
    }
}

#[cfg(target_os = "android")]
fn set_wiki(cmd: &super::thor_ui::WikiCmd) -> anyhow::Result<()> {
    crate::android_fs::with_activity(|env, activity| {
        let url = env.new_string(&cmd.url)?;
        env.call_method(
            activity,
            "setWiki",
            "(ZLjava/lang/String;ZZZIIII)V",
            &[
                jni::objects::JValue::from(cmd.show),
                jni::objects::JValue::from(&url),
                jni::objects::JValue::from(cmd.back),
                jni::objects::JValue::from(cmd.forward),
                jni::objects::JValue::from(cmd.home),
                jni::objects::JValue::from(cmd.rect[0]),
                jni::objects::JValue::from(cmd.rect[1]),
                jni::objects::JValue::from(cmd.rect[2]),
                jni::objects::JValue::from(cmd.rect[3]),
            ],
        )?;
        Ok(())
    })
}
#[cfg(target_os = "android")]
fn prepare_map(phase: &mut Phase, view: &mut View) {
    let Phase::World(w) = phase else {
        view.overlay = None;
        view.map_rgba = None;
        view.map_key.clear();
        view.map_region = None;
        return;
    };
    let regions = w.map_regions.clone();
    let zone = w.pos_zone;
    // The companion map shows every zone's map, key item or not (owner's rule). Only for this overlay:
    // the game screen's own maps keep the retail key-item rule, and a mod's all_maps setting is put back.
    let all_maps = w.opts.all_maps;
    w.opts.all_maps = true;
    let mut overlay = match view.overlay.take() {
        Some(mut o) if o.zone == zone => {
            o.follow(w, &regions);
            o
        }
        _ => super::map::Overlay::open(w, &regions),
    };
    w.opts.all_maps = all_maps;
    let has = overlay.has_map();
    // The pixels are copied only when the image changed: `modern_image` clones the whole RGBA picture (up to
    // ~16 MB with an HD map pack), and this runs on every companion frame.
    let fresh = has && overlay.modern_image_name().is_some_and(|n| n != view.map_key);
    // Only skip when this view really holds that picture: a cleared copy (view reopened, zone left and re-entered)
    // with a stale key would otherwise stay empty ("No map for this area") for good.
    let unchanged = has
        && !fresh
        && view.map_rgba.is_some()
        && view.map_region.as_ref().is_some_and(|r| r.zone as u16 == zone)
        && overlay.modern_image_name().is_some();
    if unchanged {
        view.overlay = Some(overlay);
        return;
    }
    // `modern_image` borrows the overlay. Take the pixels, then store the overlay, then the texture.
    let img = if has { overlay.modern_image() } else { None };
    view.overlay = Some(overlay);
    if !has {
        view.map_rgba = None;
        view.map_key.clear();
        view.map_region = None;
        return;
    }
    let Some(img) = img else {
        if view.map_region.as_ref().is_some_and(|r| r.zone as u16 != zone) {
            view.map_rgba = None;
            view.map_key.clear();
        }
        return;
    };
    view.map_region = Some(img.region);
    if view.map_key != img.name {
        view.map_size = img.size;
        view.map_rgba = Some(img.rgba);
        view.map_key = img.name;
    }
}

#[cfg(target_os = "android")]
fn refresh_set(phase: &Phase, view: &mut View) {
    let Phase::World(w) = phase else {
        view.worn_key = None;
        view.set_name = None;
        return;
    };
    let key = worn_ids(w).map(|id| id.unwrap_or(0));
    if view.worn_key == Some(key) {
        return;
    }
    view.worn_key = Some(key);
    let worn = worn_ids(w);
    view.set_name = w.equipsets.as_ref().and_then(|sets| best_set_name((0..200).filter_map(|id| sets.get(id)), &worn));
}

#[cfg(any(test, target_os = "android"))]
fn pinch(pointers: &mut Pointers, span: &mut f32) {
    let Some((a, b)) = pinch_points(pointers) else {
        pointers.pinch = None;
        pointers.pinch_ids = None;
        return;
    };
    let d = (a - b).length().max(1.0);
    if let Some(prev) = pointers.pinch {
        let ratio = d / prev;
        if (ratio - 1.0).abs() > 0.02 {
            // Fingers apart shrinks the span (zoom in), the same curve as a wheel notch.
            *span = zoom_span(*span, ratio.log(1.25));
        }
    }
    pointers.pinch = Some(d);
}

/// The two fingers that started the pinch. A third finger does not replace either of them.
#[cfg(any(test, target_os = "android"))]
fn pinch_points(pointers: &mut Pointers) -> Option<(egui::Pos2, egui::Pos2)> {
    if let Some((i, j)) = pointers.pinch_ids {
        match (pointers.pos.get(&i).copied(), pointers.pos.get(&j).copied()) {
            (Some(a), Some(b)) => return Some((a, b)),
            _ => {
                pointers.pinch_ids = None;
                pointers.pinch = None;
            }
        }
    }
    if pointers.pos.len() < 2 {
        return None;
    }
    let mut ids: Vec<i32> = pointers.pos.keys().copied().collect();
    ids.sort_unstable();
    let first = pointers.primary.filter(|id| pointers.pos.contains_key(id)).unwrap_or(ids[0]);
    let second = ids.into_iter().find(|id| *id != first)?;
    pointers.pinch_ids = Some((first, second));
    Some((pointers.pos[&first], pointers.pos[&second]))
}

#[cfg(target_os = "android")]
impl View {
    fn open(gfx: &Gfx, window: usize, width: u32, height: u32) -> Result<Self, String> {
        // The queue was cleared in `on_surface` / `drop_surface` with the old view. Clearing again here
        // drops taps that arrived after the surface callback and before this game-thread open.
        let ptr = std::ptr::NonNull::new(window as *mut std::ffi::c_void).ok_or("null window")?;
        let window_handle = wgpu::rwh::AndroidNdkWindowHandle::new(ptr);
        let display_handle = wgpu::rwh::AndroidDisplayHandle::new();
        // SAFETY: `window` is a live ANativeWindow. It is released only after this surface is dropped.
        let surface = unsafe {
            gfx.gpu.instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(wgpu::rwh::RawDisplayHandle::Android(display_handle)),
                raw_window_handle: wgpu::rwh::RawWindowHandle::AndroidNdk(window_handle),
            })
        }
        .map_err(|e| e.to_string())?;
        let caps = surface.get_capabilities(&gfx.gpu.adapter);
        let mut config = surface
            .get_default_config(&gfx.gpu.adapter, width.max(1), height.max(1))
            .ok_or("the companion surface is unsupported")?;
        let wanted = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm];
        config.format = wanted.into_iter().find(|f| caps.formats.contains(f)).unwrap_or(caps.formats[0]);
        // Mailbox / immediate so this present does not wait on the bottom screen's vsync and stall the game.
        config.present_mode = [wgpu::PresentMode::Immediate, wgpu::PresentMode::Mailbox, wgpu::PresentMode::AutoVsync]
            .into_iter()
            .find(|m| caps.present_modes.contains(m))
            .unwrap_or(wgpu::PresentMode::AutoVsync);
        surface.configure(&gfx.gpu.device, &config);
        log::info!("thor: companion surface {}x{} {:?}", config.width, config.height, config.format);
        Ok(Self {
            window,
            surface,
            config,
            overlay: None,
            map_key: String::new(),
            map_size: [0, 0],
            map_rgba: None,
            map_region: None,
            pointers: Pointers::default(),
            hash: None,
            idle: false,
            presented: None,
            span_dirty: false,
            worn_key: None,
            set_name: None,
        })
    }
}

#[cfg(target_os = "android")]
const TOUCH_CAP: usize = 64;

#[cfg(target_os = "android")]
fn clear_touches() {
    let mut q = touches().lock().unwrap_or_else(|e| e.into_inner());
    q.ev.clear();
    q.reset = false;
}

/// Consecutive MOVEs for one pointer collapse. Past the cap, MOVE events are dropped so a DOWN or an UP
/// stays. If the queue is still over the cap, it is cleared and the caller resets pointer state: a run of
/// only DOWN and UP would otherwise grow without a bound, and dropping those without a reset sticks a finger.
#[cfg(target_os = "android")]
fn note_touch(q: &mut Vec<TouchEv>, ev: TouchEv) -> bool {
    if ev.action == 2
        && let Some(last) = q.last_mut()
        && last.action == 2
        && last.id == ev.id
    {
        *last = ev;
        return false;
    }
    q.push(ev);
    let mut i = 0;
    while q.len() > TOUCH_CAP && i < q.len() {
        if q[i].action == 2 {
            q.remove(i);
        } else {
            i += 1;
        }
    }
    if q.len() > TOUCH_CAP {
        q.clear();
        // The finger that just went down starts the next gesture after the reset.
        if matches!(ev.action, 0 | 5) {
            q.push(ev);
        }
        return true;
    }
    false
}

#[cfg(target_os = "android")]
fn push_touch(ev: TouchEv) {
    let mut q = touches().lock().unwrap_or_else(|e| e.into_inner());
    if note_touch(&mut q.ev, ev) {
        q.reset = true;
    }
}

#[cfg(target_os = "android")]
fn on_surface(env: &jni::JNIEnv<'_>, surface: &jni::objects::JObject<'_>, width: i32, height: i32, density: f32) {
    // SAFETY: `env` is the JNIEnv of this call and `surface` is a live Java Surface. The window is released
    // in `drop_surface` after the wgpu surface is gone.
    let window = unsafe { ANativeWindow_fromSurface(env.get_raw(), surface.as_raw()) };
    if window.is_null() {
        log::warn!("thor: ANativeWindow_fromSurface returned null");
        return;
    }
    let mut g = shared();
    // One surface per window: drop the previous wgpu surface before releasing its window.
    // The queue belongs to that view; a DOWN left in it would land on the new one.
    g.view = None;
    clear_touches();
    reset_wiki();
    release_window(g.window);
    g.window = window as usize;
    g.width = width.max(0) as u32;
    g.height = height.max(0) as u32;
    if density > 0.0 {
        g.density = density;
    }
}

#[cfg(target_os = "android")]
fn on_resized(width: i32, height: i32, density: f32) {
    let mut g = shared();
    if width > 0 && height > 0 {
        g.width = width as u32;
        g.height = height as u32;
    }
    if density > 0.0 {
        g.density = density;
    }
}

#[cfg(target_os = "android")]
fn on_destroyed() {
    let mut g = shared();
    drop_surface(&mut g);
}

#[cfg(target_os = "android")]
fn on_touch(action: i32, id: i32, x: f32, y: f32, tool: u8) {
    push_touch(TouchEv { action, id, x, y, tool });
}

#[cfg(target_os = "android")]
/// One pad frame for the companion. True when B at the top level hands focus back to the game.
#[cfg(target_os = "android")]
pub(super) fn on_pad(
    phase: &mut Phase,
    cfg: &mut crate::config::Config,
    buttons: &[u8],
    axes: [f32; 6],
    entered: bool,
    dt: f32,
) -> bool {
    let mut g = shared();
    if g.width == 0 || g.height == 0 {
        return false;
    }
    g.model.note_screen(true);
    g.model.note_handwriting(cfg.thor_handwriting);
    stop_ink(&mut g.model);
    let (ink_state, ink_text) = take_ink();
    if g.model.handwriting {
        if let Some(s) = ink_state {
            g.model.note_ink(s);
        }
        if let Some(t) = ink_text {
            g.model.note_ink_text(t);
        }
    }
    let layout = super::thor_logic::screen_layout([g.width, g.height], g.density);
    let stored = stored_span(phase, cfg);
    let outside = !span_in_range(stored);
    let mut span = if outside { g.span_hold.unwrap_or_else(|| companion_span(stored)) } else { companion_span(stored) };
    let before = span;
    let world = match phase {
        Phase::World(w) => Some(w.as_mut()),
        _ => None,
    };
    let release = g.model.apply_pad(buttons, axes, entered, dt, world, &layout, &mut span);
    g.pad_zoom = g.model.tab == 0 && (buttons.contains(&9u8) || buttons.contains(&12u8));
    if (span - before).abs() > 0.01 {
        if outside {
            g.span_hold = Some(span.clamp(MAP_SPAN.0, MAP_SPAN.1));
        } else {
            apply_span(phase, cfg, span, false);
            if let Some(view) = g.view.as_mut() {
                view.span_dirty = true;
            }
        }
    }
    let busy = entered
        || !buttons.is_empty()
        || axes.iter().any(|a| a.abs() > 0.2)
        || g.model.wiki_key.is_some()
        || g.model.wiki_scroll != [0, 0];
    if busy {
        g.hot_until = Some(Instant::now() + Duration::from_millis(400));
    }
    let key = g.model.wiki_key.take();
    let scroll = std::mem::take(&mut g.model.wiki_scroll);
    let screen = [g.width, g.height];
    let ink = take_ink_job(&mut g.model, screen, layout.size);
    let wifi = cfg.thor_ink_wifi;
    let handwriting = g.model.handwriting;
    drop(g);
    if let Some(k) = key {
        let _ = call_activity("wikiKey", "(I)V", &[jni::objects::JValue::from(k)]);
    }
    if scroll != [0, 0] {
        let _ = call_activity(
            "wikiScroll",
            "(II)V",
            &[jni::objects::JValue::from(scroll[0]), jni::objects::JValue::from(scroll[1])],
        );
    }
    if send_ink(&ink, wifi, handwriting) {
        shared().model.note_ink_text(Vec::new());
    }
    release
}

#[cfg(target_os = "android")]
struct InkJob {
    want: bool,
    drop: bool,
    xy: Vec<f32>,
}

/// Layout points become device pixels with the same ratio `to_layout` used on the way in.
#[cfg(target_os = "android")]
fn take_ink_job(model: &mut super::thor_ui::Model, screen: [u32; 2], layout: [u32; 2]) -> InkJob {
    let want = std::mem::take(&mut model.ink_want);
    let drop = std::mem::take(&mut model.ink_drop);
    let recognize = std::mem::take(&mut model.recognize);
    let mut xy = if recognize { model.ink_xy() } else { Vec::new() };
    if recognize {
        let sx = screen[0] as f32 / layout[0].max(1) as f32;
        let sy = screen[1] as f32 / layout[1].max(1) as f32;
        let mut i = 0;
        while i + 1 < xy.len() {
            if xy[i].is_finite() && xy[i + 1].is_finite() {
                xy[i] *= sx;
                xy[i + 1] *= sy;
            }
            i += 2;
        }
    }
    InkJob { want, drop, xy }
}

/// True when a recognition was asked for and the call did not reach Java. The caller answers with an empty result.
#[cfg(target_os = "android")]
fn send_ink(job: &InkJob, wifi: bool, handwriting: bool) -> bool {
    if job.drop {
        let _ = call_activity("inkCancel", "()V", &[]);
    }
    // Off: no download, no model probe, no recognizer.
    if !handwriting {
        return false;
    }
    if job.want {
        let _ = call_activity("inkDownload", "(Z)V", &[jni::objects::JValue::from(wifi)]);
    }
    if job.xy.is_empty() {
        return false;
    }
    ink_recognize(&job.xy).is_err()
}

/// Handwriting just turned off. `pauseInk` stops a download and a route watch still running in Java.
#[cfg(target_os = "android")]
fn stop_ink(model: &mut super::thor_ui::Model) {
    if model.take_ink_pause() {
        let _ = call_activity("inkPause", "()V", &[]);
    }
}

/// The beta is off and this frame will not send ink. Drop a late result and cancel one that is still running.
#[cfg(target_os = "android")]
fn park_ink(model: &mut super::thor_ui::Model) {
    if model.handwriting {
        return;
    }
    let _ = take_ink();
    model.ink_want = false;
    model.recognize = false;
    if std::mem::take(&mut model.ink_drop) {
        let _ = call_activity("inkCancel", "()V", &[]);
    }
}

/// The game's own Enter. The pending word is inserted only in chat-write with the companion up,
/// and only when the whole word fits. False leaves the line open: recognition is still running, or the word does not fit.
#[cfg(target_os = "android")]
pub(super) fn append_pending_ink(world: &mut super::World) -> bool {
    let mut g = shared();
    if !g.model.handwriting {
        // A late result must not sit until the beta is turned on.
        let _ = take_ink();
        // Chips and a swipe still waiting would otherwise survive onto the next line.
        // `commit_pending` is not reached, and calling it would flush the swipe into this send.
        // Search and tell use that function's guard: they are not this send.
        g.model.drop_swipe_for_game_enter();
        return true;
    }
    // A result that finished since the last companion frame is part of this line.
    let (state, lines) = take_ink();
    if let Some(s) = state {
        g.model.note_ink(s);
    }
    if let Some(lines) = lines {
        g.model.note_ink_text(lines);
    }
    g.model.commit_pending(Some(world))
}

#[cfg(target_os = "android")]
fn call_activity(name: &str, sig: &str, args: &[jni::objects::JValue<'_, '_>]) -> anyhow::Result<()> {
    crate::android_fs::with_activity(|env, activity| {
        env.call_method(activity, name, sig, args)?;
        Ok(())
    })
}

#[cfg(target_os = "android")]
fn ink_recognize(xy: &[f32]) -> anyhow::Result<()> {
    crate::android_fs::with_activity(|env, activity| {
        let arr = env.new_float_array(xy.len() as i32)?;
        env.set_float_array_region(&arr, 0, xy)?;
        env.call_method(activity, "inkRecognize", "([F)V", &[jni::objects::JValue::from(&arr)])?;
        Ok(())
    })
}

#[cfg(target_os = "android")]
static INK_STATE: Mutex<Option<u8>> = Mutex::new(None);
#[cfg(target_os = "android")]
static INK_TEXT: Mutex<Option<Vec<String>>> = Mutex::new(None);

#[cfg(target_os = "android")]
fn take_ink() -> (Option<u8>, Option<Vec<String>>) {
    let state = INK_STATE.lock().unwrap_or_else(|e| e.into_inner()).take();
    let text = INK_TEXT.lock().unwrap_or_else(|e| e.into_inner()).take();
    (state, text)
}

#[cfg(target_os = "android")]
fn jni_guard(f: impl FnOnce() + std::panic::UnwindSafe) {
    if std::panic::catch_unwind(f).is_err() {
        log::error!("thor: JNI callback panicked");
    }
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeSurfaceCreated(
    env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    surface: jni::objects::JObject<'_>,
    width: i32,
    height: i32,
    density: f32,
) {
    let env = std::panic::AssertUnwindSafe(env);
    let surface = std::panic::AssertUnwindSafe(surface);
    // The guard needs UnwindSafe. The JNI refs are only used on this thread for this call.
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        on_surface(&*env, &*surface, width, height, density);
    }));
    super::android::wake_loop();
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeSurfaceResized(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    width: i32,
    height: i32,
    density: f32,
) {
    jni_guard(|| on_resized(width, height, density));
    super::android::wake_loop();
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeSurfaceDestroyed(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
) {
    jni_guard(|| on_destroyed());
    super::android::wake_loop();
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeTouch(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    action: i32,
    pointer_id: i32,
    x: f32,
    y: f32,
    tool: i32,
) {
    jni_guard(|| on_touch(action, pointer_id, x, y, tool as u8));
    // Touch has to wake an idle companion (5 Hz) without waiting for the next game frame.
    super::android::wake_loop();
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeWikiExternal(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    external: u8,
) {
    WIKI_EXTERNAL.store(external != 0, Ordering::Relaxed);
    super::android::wake_loop();
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeInkState(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    state: i32,
) {
    jni_guard(|| {
        *INK_STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(state.clamp(0, 5) as u8);
        super::android::wake_loop();
    });
}

#[cfg(target_os = "android")]
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_ThorScreen_nativeInkText(
    mut env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    text: jni::objects::JString<'_>,
) {
    let owned = env.get_string(&text).ok().map(|raw| raw.to_string_lossy().into_owned());
    jni_guard(|| {
        let Some(raw) = owned else {
            return;
        };
        let lines: Vec<String> = raw.lines().map(|s| s.to_string()).collect();
        *INK_TEXT.lock().unwrap_or_else(|e| e.into_inner()) = Some(lines);
        super::android::wake_loop();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_matches_the_minimap_wheel() {
        assert!((zoom_span(160.0, 1.0) - 128.0).abs() < 0.01);
        assert!((zoom_span(160.0, -1.0) - 200.0).abs() < 0.01);
        // 48 map pixels across is the closest (the game minimap's floor). 512 is the whole image.
        assert_eq!(zoom_span(48.0, 1.0), 48.0);
        assert_eq!(zoom_span(512.0, -1.0), 512.0);
        assert!((zoom_span(192.0, 0.0) - 192.0).abs() < 0.01);
    }

    #[test]
    fn a_too_close_saved_span_opens_wide() {
        assert_eq!(companion_span(40.0), 192.0);
        assert_eq!(companion_span(52.0), 52.0);
        assert_eq!(companion_span(160.0), 160.0);
        assert_eq!(companion_span(512.0), 512.0);
        assert_eq!(companion_span(900.0), 512.0);
        // Zooming the companion must not write a stand-in span back over a minimap that is outside this range.
        assert!(!span_in_range(40.0));
        assert!(span_in_range(52.0));
        assert!(span_in_range(160.0));
        assert!(span_in_range(512.0));
        assert!(!span_in_range(900.0));
    }

    /// Zone 107, server id 17215868. The catalog name is on the dot, and the label sits clear of the
    /// player arrow (about 10px from the dot) so standing on her does not hide the name.
    #[test]
    fn leaping_lizzy_zone_107_is_labelled() {
        let id = 17215868u32;
        assert_eq!(id >> 12 & 0x0fff, 107, "zone from the server id");
        let dot = dot_of(id, -293.4, -358.0, crate::client::thor_ui::Mark::Mob, true);
        assert_eq!(dot.nm, Some("Leaping Lizzy"));
        let (w, line_h) = (90.0, 13.0);
        let at = crate::client::thor_logic::place_labels(&[(0.0, 0.0, 0.0, w)], line_h);
        let (x, y) = at[0].expect("a label");
        let label = [x, y, w, line_h];
        let arrow = [-10.0, -10.0, 20.0, 20.0];
        let overlap = label[0] < arrow[0] + arrow[2]
            && arrow[0] < label[0] + label[2]
            && label[1] < arrow[1] + arrow[3]
            && arrow[1] < label[1] + label[3];
        assert!(!overlap, "label {label:?} sits on the player arrow {arrow:?}");
    }

    #[cfg(target_os = "android")]
    #[test]
    fn pinch_stays_on_the_fingers_that_started_it() {
        let mut pointers = Pointers::default();
        pointers.primary = Some(1);
        pointers.pos.insert(1, egui::pos2(0.0, 0.0));
        pointers.pos.insert(2, egui::pos2(100.0, 0.0));
        let mut span = 160.0;
        pinch(&mut pointers, &mut span);
        assert_eq!(pointers.pinch_ids, Some((1, 2)));
        let base = pointers.pinch.unwrap();
        // A third finger far from the pair must not change the measured distance.
        pointers.pos.insert(3, egui::pos2(0.0, 500.0));
        pinch(&mut pointers, &mut span);
        assert_eq!(pointers.pinch_ids, Some((1, 2)));
        assert!((pointers.pinch.unwrap() - base).abs() < 0.01);
        // One tracked finger lifts and another is still down. The new pair's first sample must not zoom.
        pointers.pos.remove(&2);
        let before = span;
        pinch(&mut pointers, &mut span);
        assert_eq!(span, before);
        assert_eq!(pointers.pinch_ids, Some((1, 3)));
        // No second finger: the pinch ends, and the next pair starts clean.
        pointers.pos.remove(&3);
        pinch(&mut pointers, &mut span);
        assert!(pointers.pinch.is_none() && pointers.pinch_ids.is_none());
        pointers.pos.insert(4, egui::pos2(40.0, 0.0));
        let clean = span;
        pinch(&mut pointers, &mut span);
        assert_eq!(span, clean);
        assert_eq!(pointers.pinch_ids, Some((1, 4)));
    }

    #[cfg(target_os = "android")]
    #[test]
    fn touch_queue_keeps_downs_and_ups() {
        let move_ev = |x| TouchEv { action: 2, id: 1, x, y: 0.0, tool: 1 };
        let mut q = Vec::new();
        for i in 0..70 {
            note_touch(&mut q, move_ev(i as f32));
        }
        // Consecutive moves for one pointer collapse, so the cap is not what holds this queue down.
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].x, 69.0);
        q.clear();
        for i in 0..70 {
            note_touch(&mut q, TouchEv { action: 2, id: i, x: 0.0, y: 0.0, tool: 1 });
        }
        note_touch(&mut q, TouchEv { action: 1, id: 3, x: 1.0, y: 1.0, tool: 1 });
        assert!(q.len() <= TOUCH_CAP);
        assert!(q.iter().any(|e| e.action == 1 && e.id == 3));
        // No MOVE left to drop. Past the cap the queue is cleared and the caller must reset pointers.
        let mut ups: Vec<_> = (0..70).map(|i| TouchEv { action: 1, id: i, x: 0.0, y: 0.0, tool: 1 }).collect();
        let reset = note_touch(&mut ups, TouchEv { action: 0, id: 70, x: 0.0, y: 0.0, tool: 1 });
        assert!(reset);
        assert_eq!(ups.len(), 1);
        assert_eq!(ups[0].action, 0);
        assert_eq!(ups[0].id, 70);
        let mut ups2: Vec<_> = (0..70).map(|i| TouchEv { action: 1, id: i, x: 0.0, y: 0.0, tool: 1 }).collect();
        assert!(note_touch(&mut ups2, TouchEv { action: 1, id: 70, x: 0.0, y: 0.0, tool: 1 }));
        assert!(ups2.is_empty());
    }

    #[cfg(target_os = "android")]
    #[test]
    fn cancel_and_overflow_drop_the_press() {
        clear_touches();
        push_touch(TouchEv { action: 0, id: 1, x: 10.0, y: 10.0, tool: 1 });
        push_touch(TouchEv { action: 3, id: 1, x: 10.0, y: 10.0, tool: 1 });
        let mut pointers = Pointers::default();
        let mut span = 160.0;
        let ev = take_touches(&mut pointers, Some(&mut span));
        // A cancel clears the finger and is not a tap.
        assert!(ev.cancelled);
        assert!(ev.tap.is_none() && ev.down.is_none());
        assert!(!pointers.down && pointers.primary.is_none() && pointers.pos.is_empty());

        clear_touches();
        for i in 0..(TOUCH_CAP as i32 + 8) {
            push_touch(TouchEv { action: 1, id: i, x: 0.0, y: 0.0, tool: 1 });
        }
        let mut pointers = Pointers::default();
        pointers.down = true;
        pointers.primary = Some(1);
        pointers.pos.insert(1, egui::pos2(1.0, 1.0));
        let ev = take_touches(&mut pointers, Some(&mut span));
        assert!(ev.cancelled);
        assert!(ev.tap.is_none());
        assert!(!pointers.down && pointers.primary.is_none() && pointers.pos.is_empty());
        clear_touches();
    }

    #[test]
    fn a_palm_does_not_cancel_a_stylus_swipe() {
        let mut pointers = Pointers::default();
        let mut span = 160.0;
        let down = TouchEv { action: 0, id: 7, x: 10.0, y: 10.0, tool: 2 };
        let g = gesture_from_batch(&mut pointers, vec![down], false, Some(&mut span));
        assert!(g.down.is_some());
        assert!(!g.second);
        assert!(pointers.down);
        assert_eq!(pointers.primary, Some(7));

        // The stylus slides. Android's ACTION_MOVE also reports the resting finger.
        let slide = TouchEv { action: 2, id: 7, x: 48.0, y: 14.0, tool: 2 };
        let palm = TouchEv { action: 2, id: 3, x: 12.0, y: 90.0, tool: 1 };
        let g = gesture_from_batch(&mut pointers, vec![slide, palm], false, Some(&mut span));
        assert!(!g.second, "a palm must not cancel the stylus swipe");
        assert!(pointers.down, "the stylus is still down");
        assert_eq!(pointers.primary, Some(7));
        assert!(!pointers.pos.contains_key(&3));
        assert!(g.pos.is_some() || g.drag.is_some(), "the stylus slide is still a drag");

        let palm_down = TouchEv { action: 5, id: 4, x: 18.0, y: 96.0, tool: 1 };
        let g = gesture_from_batch(&mut pointers, vec![palm_down], false, Some(&mut span));
        assert!(!g.second);
        assert!(pointers.down);
        assert!(!pointers.pos.contains_key(&4));

        // A finger that was already in the map, then the stylus moves.
        pointers.pos.insert(9, egui::pos2(4.0, 4.0));
        pointers.tool.insert(9, 1);
        let again = TouchEv { action: 2, id: 7, x: 60.0, y: 16.0, tool: 2 };
        let g = gesture_from_batch(&mut pointers, vec![again], false, Some(&mut span));
        assert!(!g.second);
        assert!(pointers.down);
        assert!(!pointers.pos.contains_key(&9));

        // Two fingers still cancel.
        let mut pointers = Pointers::default();
        let a = TouchEv { action: 0, id: 1, x: 0.0, y: 0.0, tool: 1 };
        let _ = gesture_from_batch(&mut pointers, vec![a], false, Some(&mut span));
        let b = TouchEv { action: 5, id: 2, x: 40.0, y: 0.0, tool: 1 };
        let g = gesture_from_batch(&mut pointers, vec![b], false, Some(&mut span));
        assert!(g.second);
        assert!(!pointers.down);
    }

    #[test]
    fn a_lone_finger_after_the_primary_lifts_is_not_a_second_pointer() {
        let mut pointers = Pointers::default();
        let mut span = 160.0;
        let a = TouchEv { action: 0, id: 1, x: 0.0, y: 0.0, tool: 1 };
        let _ = gesture_from_batch(&mut pointers, vec![a], false, Some(&mut span));
        let b = TouchEv { action: 5, id: 2, x: 40.0, y: 0.0, tool: 1 };
        let g = gesture_from_batch(&mut pointers, vec![b], false, Some(&mut span));
        assert!(g.second, "two fingers still cancel");
        let up = TouchEv { action: 6, id: 1, x: 0.0, y: 0.0, tool: 1 };
        let g = gesture_from_batch(&mut pointers, vec![up], false, Some(&mut span));
        assert!(pointers.primary.is_none());
        assert_eq!(pointers.pos.len(), 1);
        assert!(!g.second, "the finger still down after the primary lifts is not a second pointer");
    }

    #[test]
    fn an_eraser_is_a_stylus_not_a_palm() {
        let mut pointers = Pointers::default();
        let mut span = 160.0;
        let eraser = TouchEv { action: 0, id: 1, x: 10.0, y: 10.0, tool: 4 };
        let g = gesture_from_batch(&mut pointers, vec![eraser], false, Some(&mut span));
        assert!(g.down.is_some());
        assert!(g.stylus);
        assert_eq!(g.tool, 4);
        assert!(!g.second);
        let finger = TouchEv { action: 5, id: 2, x: 40.0, y: 80.0, tool: 1 };
        let g = gesture_from_batch(&mut pointers, vec![finger], false, Some(&mut span));
        assert!(!g.second, "a finger beside the eraser is a palm");
        assert!(pointers.down);
        assert!(!pointers.pos.contains_key(&2));
        assert!(pointers.pos.contains_key(&1));

        // The eraser beside a stylus is a second stylus, not a palm.
        let mut pointers = Pointers::default();
        let stylus = TouchEv { action: 0, id: 1, x: 10.0, y: 10.0, tool: 2 };
        let _ = gesture_from_batch(&mut pointers, vec![stylus], false, Some(&mut span));
        let eraser = TouchEv { action: 5, id: 2, x: 20.0, y: 20.0, tool: 4 };
        let g = gesture_from_batch(&mut pointers, vec![eraser], false, Some(&mut span));
        assert!(g.second, "the eraser is a second stylus");
        assert!(pointers.pos.contains_key(&2));

        // Java maps mouse and unknown to 0. That contact stays a palm beside a stylus.
        let mut pointers = Pointers::default();
        let stylus = TouchEv { action: 0, id: 1, x: 10.0, y: 10.0, tool: 2 };
        let _ = gesture_from_batch(&mut pointers, vec![stylus], false, Some(&mut span));
        let unknown = TouchEv { action: 5, id: 3, x: 12.0, y: 90.0, tool: 0 };
        let g = gesture_from_batch(&mut pointers, vec![unknown], false, Some(&mut span));
        assert!(!g.second, "an unknown contact beside a stylus is a palm");
        assert!(pointers.down);
        assert!(!pointers.pos.contains_key(&3));
    }

    #[test]
    fn a_reused_pointer_keeps_the_lifted_sample_off_the_new_finger() {
        let mut pointers = Pointers::default();
        let mut span = 160.0;
        let g = gesture_from_batch(
            &mut pointers,
            vec![
                TouchEv { action: 0, id: 0, x: 1.0, y: 1.0, tool: 1 },
                TouchEv { action: 2, id: 0, x: 30.0, y: 5.0, tool: 1 },
                TouchEv { action: 1, id: 0, x: 30.0, y: 5.0, tool: 1 },
                TouchEv { action: 0, id: 0, x: 8.0, y: 40.0, tool: 1 },
            ],
            false,
            Some(&mut span),
        );
        assert_eq!(g.lift, Some([30.0, 5.0]));
        assert_eq!(g.down, Some([8.0, 40.0]));
        assert!(g.pos.is_none(), "the lifted finger's point is not the new finger's pos");
        assert_eq!(g.lifted_pos, Some([30.0, 5.0]), "the move is kept for the stroke and the drag");
        assert_eq!(g.lifted_drag, Some([29.0, 4.0]));
        assert!(g.drag.is_none());
        assert!(!g.same_finger, "up then down is a new finger");
        assert_eq!(g.pointer, 0);
    }

    #[test]
    fn a_pinch_keeps_going_after_the_primary_lifts() {
        let mut pointers = Pointers::default();
        let mut span = 160.0;
        let _ = gesture_from_batch(
            &mut pointers,
            vec![TouchEv { action: 0, id: 1, x: 0.0, y: 0.0, tool: 1 }],
            false,
            Some(&mut span),
        );
        let g = gesture_from_batch(
            &mut pointers,
            vec![TouchEv { action: 5, id: 2, x: 80.0, y: 0.0, tool: 1 }],
            false,
            Some(&mut span),
        );
        assert!(g.second);
        let _ = gesture_from_batch(
            &mut pointers,
            vec![TouchEv { action: 5, id: 3, x: 0.0, y: 80.0, tool: 1 }],
            false,
            Some(&mut span),
        );
        let g = gesture_from_batch(
            &mut pointers,
            vec![TouchEv { action: 6, id: 1, x: 0.0, y: 0.0, tool: 1 }],
            false,
            Some(&mut span),
        );
        assert!(pointers.primary.is_none());
        assert_eq!(pointers.pos.len(), 2);
        assert!(g.second, "two fingers left after the primary lifts are still a pinch");
        let before = span;
        let g = gesture_from_batch(
            &mut pointers,
            vec![
                TouchEv { action: 2, id: 2, x: 80.0, y: 0.0, tool: 1 },
                TouchEv { action: 2, id: 3, x: 0.0, y: 80.0, tool: 1 },
            ],
            false,
            Some(&mut span),
        );
        assert!(pointers.pinch.is_some(), "the remaining pair starts a pinch");
        assert!(!g.cancelled);
        assert_eq!(span, before, "the first sample of the new pair does not zoom");
        let _ = gesture_from_batch(
            &mut pointers,
            vec![TouchEv { action: 2, id: 2, x: 200.0, y: 0.0, tool: 1 }],
            false,
            Some(&mut span),
        );
        assert!(span < before, "the pinch keeps zooming after the primary lifts: {span} vs {before}");
    }

    /// Retail's equip grid: main/sub/range/ammo on the top row, feet at the bottom right.
    #[test]
    fn equipment_grid_is_the_retail_one() {
        let cells: Vec<(usize, usize)> = (0..16).map(grid_cell).collect();
        assert_eq!(cells[0], (0, 0)); // Main
        assert_eq!(cells[1], (1, 0)); // Sub
        assert_eq!(cells[2], (2, 0)); // Range
        assert_eq!(cells[3], (3, 0)); // Ammo
        assert_eq!(cells[4], (0, 1)); // Head
        assert_eq!(cells[9], (1, 1)); // Neck
        assert_eq!(cells[11], (2, 1)); // Ear 1
        assert_eq!(cells[12], (3, 1)); // Ear 2
        assert_eq!(cells[5], (0, 2)); // Body
        assert_eq!(cells[6], (1, 2)); // Hands
        assert_eq!(cells[13], (2, 2)); // Ring 1
        assert_eq!(cells[14], (3, 2)); // Ring 2
        assert_eq!(cells[15], (0, 3)); // Back
        assert_eq!(cells[10], (1, 3)); // Waist
        assert_eq!(cells[7], (2, 3)); // Legs
        assert_eq!(cells[8], (3, 3)); // Feet
    }

    #[test]
    fn equip_set_matches_worn_item_ids() {
        let mut set = Set::new(0);
        // State 1, item id 0x1234 in slot 0; state 2 (empty) in slot 1. The name is the default.
        set.slots[0][0] = 1;
        set.slots[0][2] = 0x34;
        set.slots[0][3] = 0x12;
        set.slots[1][0] = 2;
        let mut worn = [None; 16];
        worn[0] = Some(0x1234);
        assert_eq!(set_score(&set, &worn), Some(2));
        worn[1] = Some(5);
        assert_eq!(set_score(&set, &worn), None);
        worn[1] = None;
        worn[0] = Some(1);
        assert_eq!(set_score(&set, &worn), None);
        // A set that only says "keep" is not a match.
        assert_eq!(set_score(&Set::new(1), &[None; 16]), None);
        worn[0] = Some(0x1234);
        let name = best_set_name(std::iter::once(set), &worn).unwrap();
        assert!(name.starts_with("Set"), "{name}");
    }
}
