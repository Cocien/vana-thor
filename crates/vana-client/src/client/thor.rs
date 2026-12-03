//! The AYN Thor's second screen (JOB_THOR2). Android's other display gets a `Presentation` and a `SurfaceView`
//! (`ThorScreen.java`). Its `ANativeWindow` becomes a second wgpu surface on the game's device, drawn with egui
//! after the main frame. Nothing here talks to the server. With no second display, or with `second_screen` off,
//! the game loop is unchanged.

use super::equipsets::Set;
use super::minimap::SPAN;

/// One wheel notch, the same factor the minimap mod uses (`span * 1.25 ^ -notches`).
pub(super) fn zoom_span(span: f32, notches: f32) -> f32 {
    (span * 1.25_f32.powf(-notches)).clamp(SPAN.0, SPAN.1)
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
#[cfg(target_os = "android")]
use crate::inventory::ItemInfo;
#[cfg(target_os = "android")]
use std::collections::HashMap;
#[cfg(target_os = "android")]
use std::sync::Mutex;
#[cfg(target_os = "android")]
use std::time::{Duration, Instant};

#[cfg(target_os = "android")]
const ACTIVE: Duration = Duration::from_millis(33);
/// The world moved (mobs walking, bars ticking) but nobody is touching the panel: 10 Hz is plenty for dots.
#[cfg(target_os = "android")]
const MOVING: Duration = Duration::from_millis(100);
#[cfg(target_os = "android")]
const IDLE: Duration = Duration::from_millis(200);
#[cfg(target_os = "android")]
const SLOT_NAME: [&str; 16] = [
    "Main", "Sub", "Range", "Ammo", "Head", "Body", "Hands", "Legs", "Feet", "Neck", "Waist", "Ear L", "Ear R",
    "Ring L", "Ring R", "Back",
];

#[cfg(target_os = "android")]
#[link(name = "android")]
#[cfg(target_os = "android")]
unsafe extern "C" {
    fn ANativeWindow_fromSurface(env: *mut jni::sys::JNIEnv, surface: jni::sys::jobject) -> *mut std::ffi::c_void;
    fn ANativeWindow_release(window: *mut std::ffi::c_void);
}

#[cfg(target_os = "android")]
#[derive(Clone, Copy)]
struct TouchEv {
    action: i32,
    id: i32,
    x: f32,
    y: f32,
}

#[cfg(target_os = "android")]
struct Pointers {
    pos: HashMap<i32, egui::Pos2>,
    primary: Option<i32>,
    /// Distance of the pinch, and the two pointer ids that started it. A later finger does not join the pair.
    pinch: Option<f32>,
    pinch_ids: Option<(i32, i32)>,
    down: bool,
}

#[cfg(target_os = "android")]
impl Default for Pointers {
    fn default() -> Self {
        Self { pos: HashMap::new(), primary: None, pinch: None, pinch_ids: None, down: false }
    }
}

#[cfg(target_os = "android")]
struct View {
    window: usize,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    egui: egui::Context,
    renderer: egui_wgpu::Renderer,
    overlay: Option<super::map::Overlay>,
    map_key: String,
    map_tex: Option<egui::TextureHandle>,
    map_region: Option<super::map::Region>,
    icons: HashMap<u16, egui::TextureHandle>,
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
    tab: u8,
    hot_until: Option<Instant>,
    view: Option<View>,
}

#[cfg(target_os = "android")]
impl Shared {
    const fn empty() -> Self {
        Self { window: 0, width: 0, height: 0, density: 1.0, tab: 0, hot_until: None, view: None }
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
}

#[cfg(target_os = "android")]
pub(super) fn after_frame(phase: &mut Phase, cfg: &mut crate::config::Config, gfx: &mut Gfx) -> Option<Instant> {
    sync_enabled(cfg.second_screen);
    if !cfg.second_screen {
        return None;
    }
    let mut g = shared();
    if g.window == 0 || g.width == 0 || g.height == 0 {
        return None;
    }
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
    let pending = touch_pending();
    let hot = g.hot_until.is_some_and(|t| now < t);
    // The game calls this every frame. Skip the entity walk until this companion frame is actually due.
    if !pending && !hot {
        if let Some(view) = g.view.as_ref()
            && let Some(at) = view.presented
        {
            let interval = if view.idle { IDLE } else { MOVING };
            if at.elapsed() < interval {
                return Some(at + interval);
            }
        }
    }
    let span_now = span_of(phase, cfg);
    let hash = state_hash(phase, g.tab, span_now);
    let dirty = pending || hot || g.view.as_ref().is_none_or(|v| v.hash != Some(hash));
    let interval = if pending || hot {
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

    let ppp = g.density.max(0.75);
    let mut span = span_now;
    let tab0 = g.tab;
    let events = {
        let view = g.view.as_mut().unwrap();
        take_touches(ppp, &mut view.pointers, &mut span)
    };
    let gesturing = g.view.as_ref().is_some_and(|v| v.pointers.pinch.is_some() || v.pointers.down);
    if !events.is_empty() {
        g.hot_until = Some(now + Duration::from_millis(400));
    }
    prepare_map(phase, g.view.as_mut().unwrap());
    refresh_set(phase, g.view.as_mut().unwrap());
    ensure_icons(phase, g.view.as_mut().unwrap());
    let snap = snapshot(phase, g.view.as_ref().unwrap(), span);
    let mut tab = tab0;
    let ctx = g.view.as_ref().unwrap().egui.clone();
    let raw = raw_input(width, height, ppp, events);
    let output = ctx.run_ui(raw, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            tabs(ui, &mut tab);
            match tab {
                0 => map_page(ui, &snap, &mut span),
                1 => gear_page(ui, &snap),
                2 => party_page(ui, &snap),
                _ => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(24.0);
                        ui.label(egui::RichText::new("coming soon").size(22.0));
                    });
                }
            }
        });
    });
    if tab != tab0 {
        g.hot_until = Some(now + Duration::from_millis(400));
    }
    let paint = {
        let view = g.view.as_mut().unwrap();
        paint_view(view, gfx, &ctx, output, width, height)
    };
    if let Err(e) = paint {
        log::warn!("thor: companion frame: {e}");
        g.view = None;
        return Some(Instant::now() + Duration::from_millis(500));
    }
    {
        let view = g.view.as_mut().unwrap();
        view.hash = Some(state_hash(phase, tab, span));
        view.presented = Some(Instant::now());
        view.idle = !(dirty || tab != tab0 || (span - span_now).abs() > 0.01);
        if (span - span_now).abs() > 0.01 {
            view.span_dirty = true;
        }
        if view.span_dirty && !gesturing && !view.pointers.down {
            view.span_dirty = false;
            apply_span(phase, cfg, span, true);
        } else if (span - span_now).abs() > 0.01 {
            apply_span(phase, cfg, span, false);
        }
    }
    g.tab = tab;
    let next = if dirty || tab != tab0 || (span - span_now).abs() > 0.01 { ACTIVE } else { IDLE };
    Some(Instant::now() + next)
}

#[cfg(target_os = "android")]
fn sync_enabled(on: bool) {
    static APPLIED: Mutex<Option<bool>> = Mutex::new(None);
    {
        let applied = APPLIED.lock().unwrap_or_else(|e| e.into_inner());
        if *applied == Some(on) {
            return;
        }
    }
    if set_java(on).is_ok() {
        *APPLIED.lock().unwrap_or_else(|e| e.into_inner()) = Some(on);
    }
}

#[cfg(target_os = "android")]
fn set_java(on: bool) -> anyhow::Result<()> {
    crate::android_fs::with_activity(|env, activity| {
        env.call_method(activity, "setSecondScreen", "(Z)V", &[jni::objects::JValue::from(on)])?;
        Ok(())
    })
}

#[cfg(target_os = "android")]
fn span_of(phase: &Phase, cfg: &crate::config::Config) -> f32 {
    let span = match phase {
        Phase::World(w) => w.minimap_span,
        _ => cfg.minimap_span,
    };
    span.clamp(SPAN.0, SPAN.1)
}

#[cfg(target_os = "android")]
fn apply_span(phase: &mut Phase, cfg: &mut crate::config::Config, span: f32, save: bool) {
    let span = span.clamp(SPAN.0, SPAN.1);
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

#[cfg(target_os = "android")]
fn state_hash(phase: &Phase, tab: u8, span: f32) -> u64 {
    let mut h = (tab as u64) << 56 | (span.round() as u64);
    let Phase::World(w) = phase else { return h ^ 0x9e37 };
    h ^= w.pos_zone as u64;
    h = mix(h, (w.pos.x * 10.0) as i32 as u64);
    h = mix(h, (w.pos.z * 10.0) as i32 as u64);
    if let Some((hp, mp, tp, _, _)) = w.vitals {
        h = mix(h, hp as u64);
        h = mix(h, mp as u64);
        h = mix(h, tp as u64);
    }
    h = mix(h, w.target.unwrap_or(0) as u64);
    for slot in 0..16 {
        let id = worn_id(w, slot).unwrap_or(0) as u64;
        h = mix(h, id);
    }
    for (i, m) in w.party.party().enumerate().take(6) {
        h = mix(h, m.id as u64 ^ ((m.hpp as u64) << 24) ^ ((m.mpp as u64) << 16) ^ m.tp as u64 ^ i as u64);
    }
    for (id, e) in &w.entities {
        if *id == w.my_id {
            continue;
        }
        h = mix(h, *id as u64 ^ (e.pos.x * 10.0) as i32 as u64 ^ (e.pos.z * 10.0) as i32 as u64 ^ e.hpp as u64);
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
struct Dot {
    x: f32,
    z: f32,
    colour: u32,
    target: bool,
}

#[cfg(target_os = "android")]
struct Gear {
    name: String,
    tex: Option<egui::TextureId>,
}

#[cfg(target_os = "android")]
struct Snap {
    in_world: bool,
    map: Option<MapSnap>,
    no_map: bool,
    loading: bool,
    gear: Vec<Gear>,
    set_name: Option<String>,
    vitals: Option<(u32, u32, u32, u8, u8)>,
    job: String,
    target: Option<(String, u8)>,
    party: Vec<(String, u8, u8, u32, bool)>,
}

#[cfg(target_os = "android")]
struct MapSnap {
    tex: egui::TextureId,
    region: super::map::Region,
    pos: (f32, f32),
    facing: f32,
    dots: Vec<Dot>,
}

#[cfg(target_os = "android")]
fn prepare_map(phase: &mut Phase, view: &mut View) {
    let Phase::World(w) = phase else {
        view.overlay = None;
        view.map_tex = None;
        view.map_key.clear();
        view.map_region = None;
        return;
    };
    let regions = w.map_regions.clone();
    let zone = w.pos_zone;
    let mut overlay = match view.overlay.take() {
        Some(mut o) if o.zone == zone => {
            o.follow(w, &regions);
            o
        }
        _ => super::map::Overlay::open(w, &regions),
    };
    let has = overlay.has_map();
    // The pixels are copied only when the image changed: `modern_image` clones the whole RGBA picture (up to
    // ~16 MB with an HD map pack), and this runs on every companion frame.
    let fresh = has && overlay.modern_image_name().is_some_and(|n| n != view.map_key);
    let unchanged = has && !fresh && overlay.modern_image_name().is_some();
    if unchanged {
        view.overlay = Some(overlay);
        return;
    }
    // `modern_image` borrows the overlay. Take the pixels, then store the overlay, then the texture.
    let img = if has { overlay.modern_image() } else { None };
    view.overlay = Some(overlay);
    if !has {
        view.map_tex = None;
        view.map_key.clear();
        view.map_region = None;
        return;
    }
    let Some(img) = img else {
        if view.map_region.as_ref().is_some_and(|r| r.zone as u16 != zone) {
            view.map_tex = None;
            view.map_key.clear();
        }
        return;
    };
    view.map_region = Some(img.region);
    if view.map_key != img.name {
        let image = egui::ColorImage::from_rgba_unmultiplied(img.size, &img.rgba);
        view.map_tex = Some(view.egui.load_texture(&img.name, image, egui::TextureOptions::LINEAR));
        view.map_key = img.name;
    }
}

#[cfg(target_os = "android")]
fn ensure_icons(phase: &Phase, view: &mut View) {
    let Phase::World(w) = phase else { return };
    let Some(info) = w.item_info.clone() else { return };
    for id in worn_ids(w).into_iter().flatten() {
        if view.icons.contains_key(&id) {
            continue;
        }
        let Some(rgba) = info.icon(id) else { continue };
        if rgba.len() != 32 * 32 * 4 {
            continue;
        }
        let image = egui::ColorImage::from_rgba_unmultiplied([32, 32], &rgba);
        let tex = view.egui.load_texture(format!("thor-item-{id}"), image, egui::TextureOptions::NEAREST);
        view.icons.insert(id, tex);
    }
}

#[cfg(target_os = "android")]
fn snapshot(phase: &Phase, view: &View, span: f32) -> Snap {
    let Phase::World(w) = phase else {
        return Snap {
            in_world: false,
            map: None,
            no_map: true,
            loading: false,
            gear: Vec::new(),
            set_name: None,
            vitals: None,
            job: String::new(),
            target: None,
            party: Vec::new(),
        };
    };
    let no_map = view.overlay.as_ref().is_none_or(|o| !o.has_map());
    let loading = !no_map && view.map_tex.is_none();
    let facing = w.net.me.lock().ok().map(|m| super::event::rad_of(m.dir)).unwrap_or(0.0);
    let map = view.map_tex.as_ref().zip(view.map_region).map(|(tex, region)| {
        let dots = dots_of(w, &region, span);
        MapSnap { tex: tex.id(), region, pos: (w.pos.x, w.pos.z), facing, dots }
    });
    let worn = worn_ids(w);
    let gear = (0..16)
        .map(|slot| {
            let id = worn[slot];
            let name = id
                .and_then(|id| w.item_info.as_ref().and_then(|c| c.item(id)).map(|it| it.name.clone()))
                .unwrap_or_default();
            let tex = id.and_then(|id| view.icons.get(&id).map(|t| t.id()));
            Gear { name, tex }
        })
        .collect();
    let set_name = view.set_name.clone();
    let job = job_line(w);
    let target = w.target.and_then(|id| {
        let e = w.entities.get(&id)?;
        let name = if e.name.is_empty() { format!("{id:#x}") } else { e.name.clone() };
        Some((name, e.hpp))
    });
    let party = w
        .party
        .party()
        .map(|m| {
            let away = m.away != 0 || m.zone != w.pos_zone;
            let name = if m.name.is_empty() { format!("{:#x}", m.id) } else { m.name.clone() };
            (name, m.hpp, m.mpp, m.tp, away)
        })
        .collect();
    Snap { in_world: true, map, no_map, loading, gear, set_name, vitals: w.vitals, job, target, party }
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

#[cfg(target_os = "android")]
fn job_line(w: &super::World) -> String {
    let Some(st) = w.stats.as_ref() else { return String::new() };
    let main = job_text(st.main.0, st.main.1);
    if st.sub.0 == 0 { main } else { format!("{main} / {}", job_text(st.sub.0, st.sub.1)) }
}

#[cfg(target_os = "android")]
fn job_text(job: u8, level: u8) -> String {
    let name = super::items::JOBS.get(job as usize).copied().filter(|s| !s.is_empty()).unwrap_or("—");
    format!("{name} {level}")
}

#[cfg(target_os = "android")]
fn dots_of(w: &super::World, region: &super::map::Region, span: f32) -> Vec<Dot> {
    let ppu = super::minimap::px_per_unit(region);
    if ppu <= 0.0 {
        return Vec::new();
    }
    // The minimap mod's reach: half the span in yalms, the diagonal, and a margin.
    let reach = span / 2.0 / ppu * 1.5 + 10.0;
    let mut dots = Vec::new();
    for (id, e) in &w.entities {
        if *id == w.my_id || !super::radar::shown(e) {
            continue;
        }
        if e.pos.distance(w.pos) > reach {
            continue;
        }
        let bits = super::radar::kind_bits(w, *id, e);
        let Some(colour) = super::radar::colour(bits, e.monstrosity, e.motion.status, true) else {
            continue;
        };
        dots.push(Dot { x: e.pos.x, z: e.pos.z, colour, target: w.target == Some(*id) });
    }
    dots
}

#[cfg(target_os = "android")]
fn tabs(ui: &mut egui::Ui, tab: &mut u8) {
    ui.horizontal(|ui| {
        for (i, name) in ["Map", "Gear", "Party", "GM"].into_iter().enumerate() {
            if ui.selectable_label(*tab == i as u8, name).clicked() {
                *tab = i as u8;
            }
        }
    });
}

#[cfg(target_os = "android")]
fn map_page(ui: &mut egui::Ui, snap: &Snap, span: &mut f32) {
    ui.horizontal(|ui| {
        if ui.button("−").clicked() {
            *span = zoom_span(*span, -1.0);
        }
        if ui.button("+").clicked() {
            *span = zoom_span(*span, 1.0);
        }
        ui.label(format!("{:.0} px", *span));
    });
    // The buttons may have changed the span after the snapshot. Draw with the live one.
    let shown = (*span).clamp(SPAN.0, SPAN.1);
    *span = shown;
    if !snap.in_world {
        ui.label("The map is here once you are in game.");
        return;
    }
    if snap.no_map {
        ui.label("No map for this area.");
        return;
    }
    if snap.loading || snap.map.is_none() {
        ui.label("Loading map…");
        return;
    }
    let Some(map) = &snap.map else { return };
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, egui::Sense::hover());
    draw_map(ui.painter(), rect, map, shown);
}

#[cfg(target_os = "android")]
fn draw_map(painter: &egui::Painter, rect: egui::Rect, map: &MapSnap, span: f32) {
    let side = rect.width().min(rect.height()).max(1.0);
    let inner = egui::Rect::from_center_size(rect.center(), egui::vec2(side, side));
    painter.rect_filled(inner, 0.0, egui::Color32::from_rgb(24, 20, 16));
    let painter = painter.with_clip_rect(inner);
    let z = side / span.max(1.0);
    let s = super::minimap::px_per_unit(&map.region);
    let (cx, cy) = (inner.center().x, inner.center().y);
    let (px, py) = (map.pos.0 * s, -map.pos.1 * s);
    let origin = egui::pos2(cx + (map.region.ox as f32 - px) * z, cy + (map.region.oy as f32 - py) * z);
    let map_rect = egui::Rect::from_min_size(origin, egui::vec2(512.0 * z, 512.0 * z));
    painter.image(
        map.tex,
        map_rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    for d in &map.dots {
        let at = egui::pos2(cx + (d.x * s - px) * z, cy + (-d.z * s - py) * z);
        if !inner.expand(8.0).contains(at) {
            continue;
        }
        let colour = egui::Color32::from_rgb((d.colour >> 16) as u8, (d.colour >> 8) as u8, d.colour as u8);
        let n = if d.target { 7.0 } else { 4.0 };
        if d.target {
            painter.rect_filled(
                egui::Rect::from_center_size(at, egui::vec2(n + 4.0, n + 4.0)),
                1.0,
                egui::Color32::from_rgb(210, 40, 40),
            );
        } else {
            painter.rect_filled(
                egui::Rect::from_center_size(at, egui::vec2(n + 2.0, n + 2.0)),
                0.0,
                egui::Color32::BLACK,
            );
        }
        painter.rect_filled(egui::Rect::from_center_size(at, egui::vec2(n, n)), 0.0, colour);
    }
    // Facing: world forward (cos θ, −sin θ) is screen (forward.x, −forward.z), north up.
    let (fx, fz) = (map.facing.cos(), -map.facing.sin());
    let dir = egui::vec2(fx, -fz);
    let side_v = egui::vec2(-dir.y, dir.x);
    let c = inner.center();
    let tip = c + dir * 16.0;
    let left = c - dir * 7.0 + side_v * 7.0;
    let right = c - dir * 7.0 - side_v * 7.0;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, left, right],
        egui::Color32::from_rgb(220, 110, 40),
        egui::Stroke::new(1.5, egui::Color32::BLACK),
    ));
}

#[cfg(target_os = "android")]
fn gear_page(ui: &mut egui::Ui, snap: &Snap) {
    if !snap.in_world {
        ui.label("Equipment is here once you are in game.");
        return;
    }
    match &snap.set_name {
        Some(name) => ui.label(egui::RichText::new(name).strong()),
        None => ui.label("No equip set matches"),
    };
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, egui::Sense::hover());
    if snap.gear.len() < 16 {
        return;
    }
    let cell = egui::vec2(rect.width() / 4.0, rect.height() / 4.0);
    for slot in 0..16 {
        let (col, row) = grid_cell(slot);
        let r = egui::Rect::from_min_size(rect.min + egui::vec2(col as f32 * cell.x, row as f32 * cell.y), cell);
        let painter = ui.painter();
        painter.rect_stroke(
            r.shrink(2.0),
            2.0,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(70, 64, 52)),
            egui::StrokeKind::Inside,
        );
        let g = &snap.gear[slot];
        if let Some(tex) = g.tex {
            let icon = egui::Rect::from_center_size(egui::pos2(r.center().x, r.top() + 22.0), egui::vec2(32.0, 32.0));
            painter.image(
                tex,
                icon,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        let label = if g.name.is_empty() { SLOT_NAME[slot].to_string() } else { g.name.clone() };
        painter.text(
            egui::pos2(r.center().x, r.bottom() - 8.0),
            egui::Align2::CENTER_BOTTOM,
            label,
            egui::FontId::proportional(13.0),
            egui::Color32::from_rgb(230, 224, 200),
        );
    }
}

#[cfg(target_os = "android")]
fn party_page(ui: &mut egui::Ui, snap: &Snap) {
    if !snap.in_world {
        ui.label("Party and status are here once you are in game.");
        return;
    }
    if let Some((hp, mp, tp, hpp, mpp)) = snap.vitals {
        ui.label(format!("HP {hp}  ({hpp}%)    MP {mp}  ({mpp}%)    TP {tp}"));
    } else {
        ui.label("HP —    MP —    TP —");
    }
    if !snap.job.is_empty() {
        ui.label(&snap.job);
    }
    match &snap.target {
        Some((name, hpp)) => ui.label(format!("Target: {name}  {hpp}%")),
        None => ui.label("No target"),
    };
    ui.separator();
    egui::ScrollArea::vertical().show(ui, |ui| {
        if snap.party.is_empty() {
            ui.label("No party");
            return;
        }
        for (name, hpp, mpp, tp, away) in &snap.party {
            let line = format!("{name}    HP {hpp}%    MP {mpp}%    TP {tp}");
            let text = egui::RichText::new(line);
            let text = if *away { text.weak() } else { text };
            ui.label(text);
        }
    });
}

#[cfg(target_os = "android")]
fn started() -> Instant {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *START.get_or_init(Instant::now)
}

#[cfg(target_os = "android")]
fn raw_input(width: u32, height: u32, ppp: f32, events: Vec<egui::Event>) -> egui::RawInput {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width as f32 / ppp, height as f32 / ppp));
    let mut raw = egui::RawInput {
        screen_rect: Some(screen),
        time: Some(started().elapsed().as_secs_f64()),
        predicted_dt: 1.0 / 30.0,
        focused: true,
        events,
        ..Default::default()
    };
    if let Some(vp) = raw.viewports.get_mut(&egui::ViewportId::ROOT) {
        vp.native_pixels_per_point = Some(ppp);
        vp.inner_rect = Some(screen);
        vp.focused = Some(true);
    }
    raw
}

#[cfg(target_os = "android")]
/// Lets go of egui's press without a click: egui 0.37's PointerGone alone keeps the button down (and any
/// drag), so release it far off screen, where no widget is, then drop the pointer.
#[cfg(target_os = "android")]
fn release_off_screen(ev: &mut Vec<egui::Event>) {
    let off = egui::pos2(-10_000.0, -10_000.0);
    ev.push(egui::Event::PointerMoved(off));
    ev.push(egui::Event::PointerButton {
        pos: off,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    });
    ev.push(egui::Event::PointerGone);
}

fn take_touches(ppp: f32, pointers: &mut Pointers, span: &mut f32) -> Vec<egui::Event> {
    let (batch, reset) = {
        let mut q = touches().lock().unwrap_or_else(|e| e.into_inner());
        let reset = q.reset;
        q.reset = false;
        (std::mem::take(&mut q.ev), reset)
    };
    let mut ev = Vec::new();
    // Overflow threw the queue away, including DOWN and UP. Let go of egui's press off screen (a release over a
    // widget is a click) and forget every finger so the next event starts clean.
    if reset {
        *pointers = Pointers::default();
        release_off_screen(&mut ev);
    }
    for t in batch {
        let p = egui::pos2(t.x / ppp, t.y / ppp);
        match t.action {
            0 | 5 => {
                pointers.pos.insert(t.id, p);
                if pointers.primary.is_none() {
                    pointers.primary = Some(t.id);
                    pointers.down = true;
                    ev.push(egui::Event::PointerMoved(p));
                    ev.push(egui::Event::PointerButton {
                        pos: p,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: Default::default(),
                    });
                } else if pointers.down && pointers.pos.len() >= 2 {
                    // A second finger is a pinch, not a click on a tab.
                    let at = pointers.primary.and_then(|id| pointers.pos.get(&id)).copied().unwrap_or(p);
                    ev.push(egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: Default::default(),
                    });
                    pointers.down = false;
                }
                pinch(pointers, span);
            }
            // ACTION_CANCEL is one event for the gesture. A release under the finger would be a click, so the
            // press is let go off screen, and every finger goes with it.
            3 => {
                release_off_screen(&mut ev);
                *pointers = Pointers::default();
            }
            1 | 6 => {
                pointers.pos.remove(&t.id);
                if pointers.primary == Some(t.id) {
                    if pointers.down {
                        ev.push(egui::Event::PointerButton {
                            pos: p,
                            button: egui::PointerButton::Primary,
                            pressed: false,
                            modifiers: Default::default(),
                        });
                        pointers.down = false;
                    }
                    pointers.primary = None;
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
                if pointers.pos.len() >= 2 {
                    if pointers.down {
                        let at = pointers.primary.and_then(|id| pointers.pos.get(&id)).copied().unwrap_or(p);
                        ev.push(egui::Event::PointerButton {
                            pos: at,
                            button: egui::PointerButton::Primary,
                            pressed: false,
                            modifiers: Default::default(),
                        });
                        pointers.down = false;
                    }
                    pinch(pointers, span);
                } else if pointers.primary == Some(t.id) && pointers.down {
                    ev.push(egui::Event::PointerMoved(p));
                }
            }
            _ => {}
        }
    }
    ev
}

#[cfg(target_os = "android")]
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
#[cfg(target_os = "android")]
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
fn paint_view(
    view: &mut View,
    gfx: &mut Gfx,
    ctx: &egui::Context,
    mut output: egui::FullOutput,
    width: u32,
    height: u32,
) -> Result<(), String> {
    let frame = match view.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
        other => return Err(format!("no frame ({other:?})")),
    };
    let view_tex = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
    let ppp = output.pixels_per_point;
    let jobs = ctx.tessellate(std::mem::take(&mut output.shapes), ppp);
    let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point: ppp };
    let mut encoder = gfx.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("thor") });
    for (id, deltas) in &output.textures_delta.set {
        for delta in deltas {
            view.renderer.update_texture(&gfx.gpu.device, &gfx.gpu.queue, *id, delta);
        }
    }
    let extra = view.renderer.update_buffers(&gfx.gpu.device, &gfx.gpu.queue, &mut encoder, &jobs, &screen);
    {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("thor"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view_tex,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.05, g: 0.05, b: 0.07, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        view.renderer.render(&mut pass, &jobs, &screen);
    }
    for id in &output.textures_delta.free {
        view.renderer.free_texture(id);
    }
    gfx.gpu.queue.submit(extra.into_iter().chain(std::iter::once(encoder.finish())));
    gfx.gpu.queue.present(frame);
    Ok(())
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
        let egui = egui::Context::default();
        egui.style_mut_of(egui::Theme::Dark, |s| {
            s.visuals = egui::Visuals::dark();
            for (style, size) in
                [(egui::TextStyle::Body, 18.0), (egui::TextStyle::Button, 18.0), (egui::TextStyle::Heading, 22.0)]
            {
                if let Some(font) = s.text_styles.get_mut(&style) {
                    font.size = size;
                }
            }
        });
        let renderer = egui_wgpu::Renderer::new(&gfx.gpu.device, config.format, Default::default());
        Ok(Self {
            window,
            surface,
            config,
            egui,
            renderer,
            overlay: None,
            map_key: String::new(),
            map_tex: None,
            map_region: None,
            icons: HashMap::new(),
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
    release_window(g.window);
    g.window = window as usize;
    g.width = width.max(0) as u32;
    g.height = height.max(0) as u32;
    if density > 0.0 {
        g.density = density;
    }
}

#[cfg(target_os = "android")]
fn on_resized(width: i32, height: i32) {
    let mut g = shared();
    if width > 0 && height > 0 {
        g.width = width as u32;
        g.height = height as u32;
    }
}

#[cfg(target_os = "android")]
fn on_destroyed() {
    let mut g = shared();
    drop_surface(&mut g);
}

#[cfg(target_os = "android")]
fn on_touch(action: i32, id: i32, x: f32, y: f32) {
    push_touch(TouchEv { action, id, x, y });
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
) {
    jni_guard(|| on_resized(width, height));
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
) {
    jni_guard(|| on_touch(action, pointer_id, x, y));
    // Touch has to wake an idle companion (5 Hz) without waiting for the next game frame.
    super::android::wake_loop();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_matches_the_minimap_wheel() {
        assert!((zoom_span(160.0, 1.0) - 128.0).abs() < 0.01);
        assert!((zoom_span(160.0, -1.0) - 200.0).abs() < 0.01);
        assert_eq!(zoom_span(48.0, 1.0), 48.0);
        assert_eq!(zoom_span(512.0, -1.0), 512.0);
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
        let move_ev = |x| TouchEv { action: 2, id: 1, x, y: 0.0 };
        let mut q = Vec::new();
        for i in 0..70 {
            note_touch(&mut q, move_ev(i as f32));
        }
        // Consecutive moves for one pointer collapse, so the cap is not what holds this queue down.
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].x, 69.0);
        q.clear();
        for i in 0..70 {
            note_touch(&mut q, TouchEv { action: 2, id: i, x: 0.0, y: 0.0 });
        }
        note_touch(&mut q, TouchEv { action: 1, id: 3, x: 1.0, y: 1.0 });
        assert!(q.len() <= TOUCH_CAP);
        assert!(q.iter().any(|e| e.action == 1 && e.id == 3));
        // No MOVE left to drop. Past the cap the queue is cleared and the caller must reset pointers.
        let mut ups: Vec<_> = (0..70).map(|i| TouchEv { action: 1, id: i, x: 0.0, y: 0.0 }).collect();
        let reset = note_touch(&mut ups, TouchEv { action: 0, id: 70, x: 0.0, y: 0.0 });
        assert!(reset);
        assert_eq!(ups.len(), 1);
        assert_eq!(ups[0].action, 0);
        assert_eq!(ups[0].id, 70);
        let mut ups2: Vec<_> = (0..70).map(|i| TouchEv { action: 1, id: i, x: 0.0, y: 0.0 }).collect();
        assert!(note_touch(&mut ups2, TouchEv { action: 1, id: 70, x: 0.0, y: 0.0 }));
        assert!(ups2.is_empty());
    }

    #[cfg(target_os = "android")]
    #[test]
    fn cancel_and_overflow_drop_the_press() {
        clear_touches();
        push_touch(TouchEv { action: 0, id: 1, x: 10.0, y: 10.0 });
        push_touch(TouchEv { action: 3, id: 1, x: 10.0, y: 10.0 });
        let mut pointers = Pointers::default();
        let mut span = 160.0;
        let ev = take_touches(1.0, &mut pointers, &mut span);
        assert!(ev.iter().any(|e| matches!(e, egui::Event::PointerGone)));
        // The press is let go, but only off screen, so nothing is clicked.
        assert!(ev.iter().any(|e| matches!(e, egui::Event::PointerButton { pressed: false, .. })));
        assert!(
            !ev.iter().any(|e| matches!(e, egui::Event::PointerButton { pressed: false, pos, .. } if pos.x > -1000.0))
        );
        assert!(!pointers.down && pointers.primary.is_none() && pointers.pos.is_empty());

        clear_touches();
        for i in 0..(TOUCH_CAP as i32 + 8) {
            push_touch(TouchEv { action: 1, id: i, x: 0.0, y: 0.0 });
        }
        let mut pointers = Pointers::default();
        pointers.down = true;
        pointers.primary = Some(1);
        pointers.pos.insert(1, egui::pos2(1.0, 1.0));
        let ev = take_touches(1.0, &mut pointers, &mut span);
        assert!(matches!(ev.first(), Some(egui::Event::PointerMoved(p)) if p.x < -1000.0));
        assert!(ev.iter().any(|e| matches!(e, egui::Event::PointerGone)));
        assert!(!pointers.down && pointers.primary.is_none() && pointers.pos.is_empty());
        assert!(ev.len() <= TOUCH_CAP);
        clear_touches();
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
