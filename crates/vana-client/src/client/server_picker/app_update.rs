//! Updates the APK independently of the selected server, game files and storage permission. vana-thor: from its own
//! releases (updater/apk.rs), asked only when the page is opened; the badge shows what the daily check found.
use super::dashboard::{GOLD, MUTE, SKY};
use super::*;
use crate::client::thor_update;
use crate::client::updater::{self, Release, apk};
use crate::lock::Locked;
use std::sync::{
    LazyLock, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

pub(super) fn version() -> &'static str {
    static VERSION: LazyLock<String> = LazyLock::new(|| shown(&updater::running_client_version()));
    &VERSION
}

/// A version or tag as the launcher shows it: `thor-0.4.1` as it is, `1.0.17` with a v.
fn shown(version: &str) -> String {
    if version.starts_with("thor-") { version.into() } else { format!("v{}", updater::release_tag_version(version)) }
}

#[derive(Clone, Default)]
pub(super) struct Updates(
    Arc<Mutex<Screen>>,
    /// The "Test builds" switch as the last check had it.
    Arc<Mutex<Option<bool>>>,
);

#[derive(Clone, Default)]
enum Screen {
    /// Nothing asked yet.
    #[default]
    Idle,
    Checking,
    Offline,
    Current,
    Offer(Arc<Release>, Option<&'static str>),
    Downloading(Arc<Release>, Instant, u64, Arc<AtomicBool>),
    Ready(Arc<Release>, PathBuf),
    /// Install tapped: the file is checked once more, then Android's installer opens.
    Opening(Arc<Release>),
}

impl Updates {
    #[cfg(target_os = "android")]
    pub(super) fn launcher() -> Self {
        // Re-entering the dashboard (including from Android settings) keeps the same operation.
        static UPDATES: LazyLock<Updates> = LazyLock::new(Updates::default);
        UPDATES.clone()
    }

    /// What a check with another "Test builds" choice found is dropped, so the page asks again. A check or download
    /// that runs ends first.
    fn settle(&self, pre: bool) {
        let mut state = self.0.locked();
        let running = matches!(*state, Screen::Checking | Screen::Downloading(..) | Screen::Opening(_));
        let mut asked = self.1.locked();
        if !running && asked.is_some_and(|a| a != pre) {
            (*state, *asked) = (Screen::Idle, None);
        }
    }

    #[cfg(target_os = "android")]
    fn install(&self, r: Arc<Release>, path: PathBuf) {
        *self.0.locked() = Screen::Opening(r.clone());
        let updates = self.clone();
        std::thread::spawn(move || {
            let state = match apk::install(&path, &r) {
                Ok(()) => Screen::Ready(r, path),
                Err(err) => {
                    log::warn!("App update install failed: {err:#}");
                    Screen::Offer(r, Some("Couldn’t open the installer. Download the update again."))
                }
            };
            *updates.0.locked() = state;
        });
    }

    fn check(&self, manual: bool, pre: bool) {
        *self.1.locked() = Some(pre);
        *self.0.locked() = Screen::Checking;
        let updates = self.clone();
        std::thread::spawn(move || {
            let state = match apk::check(manual, pre) {
                Ok(Some(r)) => {
                    let release = Arc::new(r);
                    #[cfg(target_os = "android")]
                    if let Ok(dest) = crate::android_fs::update_apk_path()
                        && apk::verified(&dest, &release)
                        && crate::android_fs::matches_update(&dest, &release.tag).unwrap_or(false)
                    {
                        *updates.0.locked() = Screen::Ready(release, dest);
                        return;
                    }
                    Screen::Offer(release, None)
                }
                Ok(None) => Screen::Current,
                Err(err) => {
                    log::warn!("App update check failed: {err}");
                    Screen::Offline
                }
            };
            *updates.0.locked() = state;
        });
    }

    #[cfg(target_os = "android")]
    fn download(&self, r: Arc<Release>) {
        let stop = Arc::new(AtomicBool::new(false));
        *self.0.locked() = Screen::Downloading(r.clone(), Instant::now(), 0, stop.clone());
        let updates = self.clone();
        std::thread::spawn(move || {
            let result = apk::obtain(&r, |done, _| {
                let mut state = updates.0.locked();
                if stop.load(Ordering::Relaxed) {
                    return false;
                }
                if let Screen::Downloading(_, _, received, _) = &mut *state {
                    *received = done;
                }
                true
            });
            let mut state = updates.0.locked();
            if stop.load(Ordering::Relaxed) {
                return;
            }
            *state = match result {
                Ok(dest) => Screen::Ready(r, dest),
                Err(err) => {
                    log::warn!("App update download failed: {err}");
                    Screen::Offer(
                        r,
                        Some("Couldn’t download or verify the update. Check your connection and free space."),
                    )
                }
            };
        });
    }

    fn screen(&self, ctx: &egui::Context) -> Screen {
        let state = self.0.locked().clone();
        if matches!(state, Screen::Checking | Screen::Downloading(..) | Screen::Opening(_)) {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        state
    }

    pub(super) fn badge(&self, ctx: &egui::Context, cfg: &Config) -> Option<(String, C, f32)> {
        self.settle(cfg.thor_update_prerelease);
        match self.screen(ctx) {
            Screen::Idle if thor_update::known(cfg, version()) => Some(("App update".into(), SKY, 0.)),
            Screen::Offer(..) => Some(("App update".into(), SKY, 0.)),
            Screen::Downloading(r, _, bytes, _) => {
                let pct = bytes as f32 / r.size as f32;
                Some((format!("{}%", (100. * pct) as u32), SKY, pct))
            }
            Screen::Ready(..) => Some(("Install update".into(), GOLD, 0.)),
            _ => None,
        }
    }

    pub(super) fn page(&self, ui: &mut Ui, u: f32, cfg: &Config) -> bool {
        self.settle(cfg.thor_update_prerelease);
        #[cfg(target_os = "android")]
        if matches!(*self.0.locked(), Screen::Idle) {
            self.check(false, cfg.thor_update_prerelease);
        }
        let state = self.screen(ui.ctx());
        let label = |s: &str, size: f32, color| RichText::new(s).size(size * u).color(color);
        let button = |ui: &mut Ui, name: &str, main: bool| {
            let (bg, fg) = if main { (GOLD, C::from_rgb(22, 29, 42)) } else { (C::from_rgb(19, 42, 62), C::WHITE) };
            let b = egui::Button::new(label(name, 16., fg)).fill(bg).corner_radius(8. * u);
            // A release of the finger on a newly finished download must not start installation.
            ui.push_id(name, |ui| ui.add_sized([ui.available_width(), 46. * u], b).clicked()).inner
        };
        ui.add_space(5. * u);
        let r = match &state {
            Screen::Idle | Screen::Checking => {
                ui.label(label("Checking for app updates…", 18., SKY));
                return false;
            }
            Screen::Opening(_) => {
                ui.label(label("Opening Android’s installer…", 18., SKY));
                return false;
            }
            Screen::Offline | Screen::Current => {
                let offline = matches!(state, Screen::Offline);
                ui.label(label(
                    if offline { "Couldn’t check for updates" } else { "You’re up to date" },
                    21.,
                    C::WHITE,
                ));
                ui.add_space(12. * u);
                if button(ui, if offline { "Try again" } else { "Check again" }, true) {
                    self.check(true, cfg.thor_update_prerelease)
                }
                return button(ui, "Back to launcher", false);
            }
            Screen::Downloading(r, start, done, stop) => {
                let progress = *done as f32 / r.size as f32;
                ui.label(label(&format!("Downloading {}", shown(&r.tag)), 20., C::WHITE));
                ui.label(label(&format!("{:.2} of {:.2} MB", *done as f64 / 1e6, r.size as f64 / 1e6), 16., SKY));
                ui.add(egui::ProgressBar::new(progress).fill(SKY).desired_height(10. * u));
                let elapsed = start.elapsed().as_secs_f64();
                if elapsed >= 1. && *done > 0 {
                    let speed = *done as f64 / elapsed;
                    let left = (r.size - done) as f64 / speed;
                    ui.label(label(&format!("{:.1} MB/s    ·    ~{:.0} s left", speed / 1e6, left.ceil()), 14., MUTE));
                }
                ui.add_space(10. * u);
                if button(ui, "Return to launcher", true) {
                    return true;
                }
                if button(ui, "Cancel download", false) {
                    let mut current = self.0.locked();
                    stop.store(true, Ordering::Relaxed);
                    *current = Screen::Offer(r.clone(), None);
                }
                return false;
            }
            Screen::Offer(r, _) | Screen::Ready(r, _) => r,
        };
        ui.horizontal(|ui| {
            ui.label(label(&shown(&r.tag), 21., C::WHITE));
            ui.add_space(6. * u);
            ui.label(label(&format!("{:.2} MB", r.size as f64 / 1e6), 15., SKY));
        });
        if !r.notes.is_empty() {
            ui.label(label("What’s new", 16., C::WHITE));
            ui.label(label(&r.notes, 14.5, MUTE));
        }
        ui.add_space(5. * u);
        match &state {
            Screen::Offer(_, error) => {
                ui.label(label(
                    error.unwrap_or("Your game files and settings stay in place."),
                    14.,
                    if error.is_some() { C::LIGHT_RED } else { MUTE },
                ));
                if button(ui, if error.is_some() { "Retry download" } else { "Download update" }, true) {
                    #[cfg(target_os = "android")]
                    self.download(r.clone());
                }
            }
            Screen::Ready(_, _path) => {
                #[cfg(target_os = "android")]
                if storage::writing_files() {
                    ui.label(label("Finish the game file operation before installing this update.", 15., GOLD));
                    return button(ui, "Back to launcher", false);
                }
                ui.label(label("Android will ask you to confirm. vana-thor will close during the update.", 14., MUTE));
                if button(ui, "Install update", true) {
                    #[cfg(target_os = "android")]
                    self.install(r.clone(), _path.clone());
                }
            }
            _ => unreachable!(),
        }
        button(ui, "Later", false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test builds switched off drops the rc it offered; a running download is left to end first.
    #[test]
    fn a_change_of_test_builds_asks_again() {
        let updates = Updates::default();
        let release = Arc::new(Release {
            tag: "thor-0.8.0-rc1".into(),
            url: String::new(),
            size: 1,
            sig_url: None,
            page: None,
            digest: String::new(),
            notes: String::new(),
        });
        *updates.1.locked() = Some(true);
        *updates.0.locked() = Screen::Offer(release.clone(), None);
        updates.settle(true);
        assert!(matches!(*updates.0.locked(), Screen::Offer(..)));
        *updates.0.locked() = Screen::Downloading(release.clone(), Instant::now(), 0, Default::default());
        updates.settle(false);
        assert!(matches!(*updates.0.locked(), Screen::Downloading(..)));
        *updates.0.locked() = Screen::Ready(release, PathBuf::new());
        let badge = updates.badge(&egui::Context::default(), &Config::default());
        assert!(badge.is_none(), "{badge:?}");
        assert!(matches!(*updates.0.locked(), Screen::Idle));
    }

    #[test]
    fn update_offer_and_download_survive_navigation_without_blocking_play() {
        let cfg = Config::default();
        let mut picker = Picker::dashboard(&cfg);
        let release = Arc::new(Release {
            tag: "thor-0.4.1".into(),
            url: String::new(),
            size: 40_585_774,
            sig_url: None,
            page: None,
            digest: String::new(),
            notes: "Check for updates in the launcher.".into(),
        });
        let updates = picker.app_update.clone();
        let ctx = egui::Context::default();
        let mut render = |pos, pressed: Option<bool>| {
            let mut events = vec![egui::Event::PointerMoved(pos)];
            if let Some(pressed) = pressed {
                events.push(egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: Default::default(),
                });
            }
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800., 400.))),
                events,
                ..Default::default()
            };
            picker.ready_cache = Some((Instant::now(), true));
            let mut out = ctx.run_ui(input, |ui| {
                assert!(matches!(picker.show(ui.ctx(), &cfg), Action::Stay));
            });
            out.textures_delta.clear();
            out.shapes
                .into_iter()
                .filter_map(|s| match s.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        *updates.0.locked() = Screen::Offer(release.clone(), None);
        let at = egui::pos2(285., 32.);
        render(at, None);
        let home = render(at, None);
        for name in ["Play now", "Ready to play", "App update"] {
            assert!(home.iter().any(|t| t == name), "{home:?}");
        }
        render(at, Some(true));
        render(at, Some(false));
        render(at, None);
        let page = render(at, None);
        for name in ["thor-0.4.1", "40.59 MB", "Download update", "Later"] {
            assert!(page.iter().any(|t| t == name), "{page:?}");
        }
        *updates.0.locked() =
            Screen::Downloading(release.clone(), Instant::now(), release.size / 2, Default::default());
        let back = egui::pos2(55., 32.);
        render(back, None);
        render(back, Some(true));
        render(back, Some(false));
        let progress = render(at, None);
        assert!(progress.iter().any(|t| t == "50%"), "{progress:?}");
        *updates.0.locked() = Screen::Ready(release, PathBuf::new());
        assert!(render(at, None).iter().any(|t| t == "Install update"));
        *updates.0.locked() = Screen::Offline;
        let offline = render(at, None);
        assert!(offline.iter().any(|t| t == "Play now"));
        assert!(!offline.iter().any(|t| t == "Install update"));
    }
}
