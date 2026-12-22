//! NativeActivity glue: the activity handed over by `android_main`, the window that comes and goes with it, and
//! touch and mouse input as the client's mouse.

use super::Phase;
use super::swkbd;
use super::{App, EventLoop, LoadState, resize_surface, updater, uses_playonline};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, Touch, TouchPhase, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey, NativeKeyCode, PhysicalKey};
use winit::platform::android::activity::AndroidApp;

/// Android `KEYCODE_BACK` (4), whether winit mapped it to a code or left it unidentified.
pub(crate) const KEYCODE_BACK: u32 = 4;

/// True for the system Back gesture or hardware key (not pad RB).
pub(crate) fn is_system_back(event: &KeyEvent) -> bool {
    match event.logical_key {
        Key::Named(NamedKey::BrowserBack | NamedKey::GoBack) => true,
        _ => matches!(event.physical_key, PhysicalKey::Unidentified(NativeKeyCode::Android(KEYCODE_BACK))),
    }
}

/// World-phase Back: toggle the software keyboard; true when the event should not fall through.
pub(crate) fn system_back_world(world: &mut super::World) -> bool {
    if swkbd::android_back(world) {
        return true;
    }
    // Back still closes an open chat line like Escape elsewhere.
    if world.typing {
        world.typing = false;
        (world.chat_input, world.chat_caret, world.chat_anchor) = (String::new(), None, None);
        world.sounds.push(crate::audio::Ui::Cancel as u32);
        return true;
    }
    false
}

/// The activity, kept for running on Java's main thread and for waking the event loop from JNI callbacks.
static APP: Mutex<Option<AndroidApp>> = Mutex::new(None);
/// The activity's jobject, for JNI calls.
static ACTIVITY: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
/// winit allows one EventLoop a process; android_main runs again when another activity hands back.
static EVENT_LOOP_RUNNING: AtomicBool = AtomicBool::new(false);
/// Back from another activity (Settings, the browser, the folder picker): the surface is likely stale.
static RESUMED: AtomicBool = AtomicBool::new(false);
static IME_BOTTOM: AtomicU32 = AtomicU32::new(0);

pub(super) fn ime_bottom() -> u32 {
    IME_BOTTOM.load(Ordering::Relaxed)
}

#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_VanaClientNativeActivity_nativeImeInset(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    bottom: jni::sys::jint,
) {
    let next = bottom.max(0) as u32;
    if IME_BOTTOM.swap(next, Ordering::Relaxed) != next
        && let Ok(app) = APP.lock()
        && let Some(app) = app.as_ref()
    {
        app.create_waker().wake();
    }
}
/// The native window the surface was made on (null until the first refresh, which startup's resume runs).
static NATIVE_WINDOW: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

pub(crate) fn set_android_app(app: AndroidApp) {
    ACTIVITY.store(app.activity_as_ptr().cast(), Ordering::Relaxed);
    *APP.lock().unwrap() = Some(app);
}

pub(crate) fn android_activity_ptr() -> Option<std::ptr::NonNull<std::ffi::c_void>> {
    std::ptr::NonNull::new(ACTIVITY.load(Ordering::Relaxed))
}

pub(crate) fn android_event_loop_running() -> bool {
    EVENT_LOOP_RUNNING.load(Ordering::SeqCst)
}

pub(crate) fn event_loop() -> anyhow::Result<EventLoop<()>> {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    let app =
        APP.lock().unwrap().clone().ok_or_else(|| anyhow::anyhow!("android_main did not hand over the activity"))?;
    let event_loop = EventLoop::builder().with_android_app(app).build()?;
    EVENT_LOOP_RUNNING.store(true, Ordering::SeqCst);
    Ok(event_loop)
}

/// Runs `f` on Java's main thread (activities start only from there).
pub(crate) fn android_run_on_ui_thread(f: impl FnOnce() + Send + 'static) {
    if let Some(app) = APP.lock().unwrap().as_ref() {
        app.run_on_java_main_thread(Box::new(f));
    }
}

/// Another activity handed back: the next wait refreshes the surface and draws.
pub(crate) fn android_resume_after_activity() {
    RESUMED.store(true, Ordering::Relaxed);
    crate::android_fs::stale_all_files_access();
    if let Some(app) = APP.lock().unwrap().as_ref() {
        app.create_waker().wake();
    }
}

/// A second `android_main` on an activity recreate must not return (NativeActivity would exit). The game loop already
/// runs in the first call; this thread waits until the process ends.
pub(crate) fn android_block_reentry() -> ! {
    loop {
        std::thread::park();
    }
}

impl App {
    /// System Back before egui or Lua (Android would finish the activity otherwise).
    pub(super) fn android_system_back(&mut self, event: &WindowEvent) -> bool {
        let WindowEvent::KeyboardInput { event: k, .. } = event else {
            return false;
        };
        if !is_system_back(k) {
            return false;
        }
        if k.repeat {
            return true;
        }
        if k.state != ElementState::Pressed {
            return true;
        }
        if let Phase::World(world) = &mut self.phase {
            system_back_world(world);
            return true;
        }
        false
    }

    /// Before the event loop waits: the window until it is up, the surface after another activity, and frames
    /// while a window of ours (first start, Game data) or the title's loading has nothing else to wake it.
    pub(super) fn android_about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_none() {
            self.resumed(event_loop);
            if self.gfx.is_none() {
                self.next_frame = Some(Instant::now() + Duration::from_millis(16));
                return;
            }
        }
        if RESUMED.swap(false, Ordering::Relaxed) {
            self.android_refresh_surface();
            self.android_unstick_game_data();
        } else if self.gfx.as_ref().is_some_and(|g| g.surface.is_none()) {
            self.android_refresh_surface();
        }
        if self.gfx.as_ref().is_some_and(|g| g.surface.is_none()) {
            return;
        }
        if self.next_frame.is_none() && (self.first_run.is_some() || self.game_data.is_some() || self.game_ui.is_none())
        {
            self.next_frame = Some(Instant::now() + Duration::from_millis(16));
        }
    }

    /// winit's `Suspended`: the native window is gone; drop the wgpu surface before returning (Android lifecycle).
    pub(super) fn android_drop_surface(&mut self) {
        self.android_cancel_touch();
        let Some(gfx) = &mut self.gfx else { return };
        gfx.surface = None;
        NATIVE_WINDOW.store(std::ptr::null_mut(), Ordering::Relaxed);
        self.shown = false;
        self.next_frame = None;
    }

    /// The swapchain at the window's size, and a frame. Going to the background destroys the native window the
    /// surface drew to: a new one gets a new surface (the same one cannot have two).
    pub(super) fn android_refresh_surface(&mut self) {
        let Some(gfx) = &mut self.gfx else { return };
        let native = APP.lock().unwrap().as_ref().and_then(|a| a.native_window()).map(|w| w.ptr().as_ptr().cast());
        let Some(native) = native else {
            if gfx.surface.is_some() {
                gfx.surface = None;
                NATIVE_WINDOW.store(std::ptr::null_mut(), Ordering::Relaxed);
                self.shown = false;
                self.next_frame = None;
            }
            return;
        };
        let before = NATIVE_WINDOW.swap(native, Ordering::Relaxed);
        let need_surface = gfx.surface.is_none() || (!before.is_null() && before != native);
        if need_surface {
            match gfx.gpu.instance.create_surface(gfx.window.clone()) {
                Ok(surface) => gfx.surface = Some(surface),
                Err(e) => {
                    log::warn!("creating the surface: {e}");
                    return;
                }
            }
        }
        let size = gfx.window.inner_size();
        if size.width > 0 && size.height > 0 {
            resize_surface(gfx, size);
            let _ = gfx.egui_state.on_window_event(&gfx.window, &WindowEvent::Resized(size));
        }
        gfx.window.set_visible(true);
        gfx.window.request_redraw();
        self.shown = true;
        self.next_frame = Some(Instant::now());
    }

    /// After Settings or the folder picker: All files access may have changed — retry a load that failed without it.
    fn android_unstick_game_data(&mut self) {
        if !crate::android_fs::has_all_files_access() || self.index.is_some() {
            return;
        }
        if self.index_warm == LoadState::Failed {
            self.index_warm = LoadState::Idle;
        }
        if self.game_ui.is_none() && self.first_run.is_none() && self.game_ui_state == LoadState::Failed {
            self.game_ui_state = LoadState::Idle;
        }
        if self.flyover.is_none() && self.flyover_state == LoadState::Failed {
            self.flyover_state = LoadState::Idle;
        }
        if self.index_warm == LoadState::Idle
            && self.cfg.ffxi_dir().join("VTABLE.DAT").is_file()
            && !super::firstrun::before_title(&self.cfg.game_dir, &self.cfg.ffxi_dir(), self.cfg.installed)
        {
            self.start_index_warm();
        }
    }

    /// The Game data window's folder: saved, and the game files loaded again from it (as a first start's end).
    pub(super) fn android_use_game_dir(&mut self, game_dir: std::path::PathBuf) {
        self.cfg.game_dir = game_dir.clone();
        crate::android_fs::mark_setup_done(&game_dir);
        self.cfg.installed = true;
        self.audio = None;
        self.audio_tried = false;
        self.index = None;
        self.keys_table = None;
        self.knock_table = None;
        self.search_words = None;
        self.blu_data = None;
        self.cnq_tables = None;
        self.game_ui_state = LoadState::Idle;
        self.flyover_state = LoadState::Idle;
        self.start_index_warm();
        if let Err(e) = self.cfg.save() {
            log::warn!("saving the config: {e:#}");
        }
        self.updates = Some(updater::start(self.cfg.ffxi_dir(), uses_playonline(&self.cfg)));
        self.gamepad.reload_retail(self.cfg.game_dir.clone());
    }

    /// A pointer move (and a button) for egui on Android. `window_event` does not call egui-winit for touch or mouse
    /// (that would duplicate each press); a move is sent before a button so a tap is not dropped.
    pub(super) fn android_egui_pointer(&mut self, physical: (f64, f64), button: Option<(MouseButton, bool)>) {
        let ppp = self
            .gfx
            .as_ref()
            .map_or(1.0, |g| {
                let from_ctx = g.egui_ctx.pixels_per_point() as f64;
                if from_ctx > 0.01 { from_ctx } else { g.window.scale_factor() }
            })
            .max(0.01);
        let pos = egui::pos2((physical.0 / ppp) as f32, (physical.1 / ppp) as f32);
        self.synth_events.push(egui::Event::PointerMoved(pos));
        if let Some((button, pressed)) = button {
            let button = match button {
                MouseButton::Right => egui::PointerButton::Secondary,
                MouseButton::Middle => egui::PointerButton::Middle,
                _ => egui::PointerButton::Primary,
            };
            self.synth_events.push(egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() });
        }
    }

    /// Over our windows: egui's hover alone stays set after a tap and would take every later one.
    fn android_over_ui(&self) -> bool {
        self.gfx.as_ref().is_some_and(|g| g.egui_ctx.is_pointer_over_egui() || g.egui_ctx.egui_is_using_pointer())
    }

    /// A mouse button (a real mouse, Scrcpy): every press and release reaches the world, which skips those over UI.
    pub(super) fn android_mouse_input(&mut self, button: MouseButton, state: ElementState) {
        if self.touch_pointer.active() {
            return;
        }
        self.touch_pointer.mouse();
        let pressed = state == ElementState::Pressed;
        if let Some(at) = self.last_cursor {
            self.android_egui_pointer(at, Some((button, pressed)));
        }
        let over_ui = self.android_over_ui();
        self.mouse_button(button, pressed, over_ui);
    }

    /// One contact owns the UI mouse until it ends. Other fingers remain available to Lua Touch Controls.
    pub(super) fn android_touch(&mut self, touch: Touch) {
        self.android_touch_contact(touch.id, touch.phase, (touch.location.x, touch.location.y));
    }

    pub(super) fn android_cancel_touch(&mut self) {
        if let Some((id, at)) = self.touch_pointer.current() {
            self.android_touch_contact(id, TouchPhase::Cancelled, at);
        }
    }

    fn android_touch_contact(&mut self, id: u64, phase: TouchPhase, at: (f64, f64)) {
        let ppp = self.gfx.as_ref().map_or(1.0, |g| g.egui_ctx.pixels_per_point() as f64).max(0.01);
        if phase == TouchPhase::Started {
            if !self.touch_pointer.start(id, at, 6.0 * ppp) {
                return;
            }
            // Discard the previous cursor location and every software focus warp.
            self.ptr_warp = None;
            self.synth_events.push(egui::Event::PointerGone);
            // Classic focused list: capture the body only, not the scrollbar or unrelated controls.
            self.touch_list =
                if !self.cfg.modern_ui && (matches!(&self.phase, Phase::World(_)) || self.lobby_settings.is_some()) {
                    let k = self.ui_k;
                    let p = (at.0 as f32 * k.0, at.1 as f32 * k.1 + self.ptr_shift());
                    self.game_ui.as_ref().and_then(|g| g.touch_scroll_site(p)).map(super::scrollbar::Swipe::new)
                } else {
                    None
                };
        } else {
            let Some(dy) = self.touch_pointer.sample(id, at) else { return };
            if phase != TouchPhase::Cancelled
                && let Some(swipe) = self.touch_list.as_mut()
            {
                let same = self.game_ui.as_ref().is_some_and(|g| swipe.still_focused(&g.bars));
                if same {
                    self.list_wheel += swipe.travel(dy * self.ui_k.1 as f64);
                }
            }
        }

        self.cursor_in = true;
        if self.look_grab.is_none() && self.first_run.is_none() {
            self.mouse.visible = true;
        }
        let over_ui = self.android_over_ui();
        match phase {
            TouchPhase::Started => {
                self.last_cursor = Some(at);
                self.android_egui_pointer(at, Some((MouseButton::Left, true)));
                self.mouse_button(MouseButton::Left, true, over_ui);
            }
            TouchPhase::Moved => {
                // Raw touch coordinates still go to the list accumulator, but a tiny
                // adjustment of the finger must not drag an egui scroll area or slider.
                if self.touch_pointer.dragging() {
                    self.last_cursor = Some(at);
                    self.android_egui_pointer(at, None);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let Some((release, tap)) = self.touch_pointer.finish(id, phase == TouchPhase::Cancelled) else {
                    return;
                };
                if phase == TouchPhase::Cancelled {
                    // egui 0.37 treats PointerGone as hover loss, not button cancellation.
                    // Mark the press as having moved before releasing at its actual position.
                    // PointerGone at the end prevents the artificial move becoming a frame delta.
                    self.android_egui_pointer((release.0 + 24.0 * ppp, release.1), None);
                }
                self.last_cursor = Some(release);
                self.android_egui_pointer(release, Some((MouseButton::Left, false)));
                self.synth_events.push(egui::Event::PointerGone);
                self.mouse_button(MouseButton::Left, false, over_ui || !tap);
                self.touch_list = None;
                self.cursor_in = false;
            }
        }
    }
}

/// A pinned certificate no longer matches what the server sent (login or lobby TLS).
pub(crate) fn tls_pin_mismatch_message(message: &str) -> bool {
    message.contains("the certificate changed") || message.contains("sent another certificate than the login server")
}

/// Which TLS port to forget for this certificate error (`auth_port` is the login port).
pub(crate) fn tls_trust_port(message: &str, auth_port: u16) -> Option<u16> {
    if message.contains("the certificate changed") {
        return Some(auth_port);
    }
    let rest = message.strip_prefix("port ")?;
    let port: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    port.parse().ok()
}

/// Trust-server: forgets pins the way `vana-client trust-server` does and returns its status lines.
/// JNI: `VanaClientNativeActivity.onResume` after Settings or the browser.
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_VanaClientNativeActivity_nativeAfterUiActivity(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
) {
    let _ = std::panic::catch_unwind(android_resume_after_activity);
}

pub(crate) fn forget_server_tls_pins(host: &str, port: Option<u16>) -> anyhow::Result<Vec<String>> {
    let store = crate::config::known_servers_path();
    Ok(crate::net::tls::trust(&store, host.trim(), port, None)?)
}

/// Trust server / OK on the classic yes-no error window (menu ptc6yesn).
pub(crate) enum CertTrustAction {
    None,
    Dismiss,
    Trust,
}

pub(crate) fn cert_trust_dialog(
    lu: &mut super::game_ui::GameUi,
    text: &str,
    input: &super::UiInput,
    sw: f32,
    sh: f32,
) -> CertTrustAction {
    const TRUST: &str = "Trust server";
    const OK: &str = "OK";
    let Some(children) = lu.yes_no_window(text, true, false, sw, sh) else {
        return CertTrustAction::None;
    };
    let (mut trust_r, mut ok_r) = (None, None);
    for (id, r) in children {
        match id {
            1 => trust_r = Some(r),
            2 => ok_r = Some(r),
            _ => {}
        }
    }
    let (Some(tr), Some(or)) = (trust_r, ok_r) else {
        return CertTrustAction::None;
    };
    for (r, label, lit) in [(tr, TRUST, true), (or, OK, false)] {
        let tint = if lit { 0x8080_5020 } else { 0x8080_8080 };
        super::settings::button(lu, r, tint);
        let lx = r[0] + ((r[2] - lu.label_width(label)) / 2.0).round();
        lu.label(label, lx, r[1] + 1.0, tint, true);
    }
    lu.cursor(tr[0], tr[1]);
    if input.clicked {
        if let Some(p) = input.pointer {
            if super::inside(&tr, p) {
                return CertTrustAction::Trust;
            }
            if super::inside(&or, p) {
                return CertTrustAction::Dismiss;
            }
        }
    }
    if input
        .events
        .iter()
        .any(|ev| matches!(ev, egui::Event::Key { key: egui::Key::Escape | egui::Key::Enter, pressed: true, .. }))
    {
        return CertTrustAction::Dismiss;
    }
    CertTrustAction::None
}
