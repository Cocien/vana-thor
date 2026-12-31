//! The first-start window on Android: All files access first, then download and install Square Enix's client
//! (with automatic cleanup) or pick an existing install on the device.

use super::{
    Action, Stage, closing_note, existing, install_complete, install_incomplete_detail, needs_recovery, set, usable,
};
use crate::install::Progress;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

const FIRSTRUN_FOOTER_H: f32 = 52.0;
const FIRSTRUN_HEADER_H: f32 = 36.0;
const FIRSTRUN_FRAME_VPAD: f32 = 24.0;

pub(super) struct InstallGuard;

pub(in crate::client) fn notify_progress(title: &str, text: &str, percent: i32) {
    use jni::objects::JValue;
    if let Err(e) = crate::android_fs::with_activity(|env, activity| {
        env.with_local_frame(4, |env| {
            let title = env.new_string(title)?;
            let text = env.new_string(text)?;
            env.call_method(
                activity,
                "updateInstallProgress",
                "(Ljava/lang/String;Ljava/lang/String;I)V",
                &[JValue::Object(&title), JValue::Object(&text), JValue::Int(percent)],
            )?;
            Ok(())
        })
    }) {
        log::warn!("updating Android install progress: {e}");
    }
}

impl InstallGuard {
    pub(super) fn start() -> Self {
        Self::update(true);
        Self
    }

    fn update(active: bool) {
        if let Err(e) = crate::android_fs::with_activity(|env, activity| {
            env.call_method(activity, "updateInstall", "(Z)V", &[jni::objects::JValue::Bool(active.into())])?;
            Ok(())
        }) {
            log::warn!("updating Android install service: {e}");
        }
    }
}

impl Drop for InstallGuard {
    fn drop(&mut self) {
        Self::update(false);
    }
}

fn firstrun_viewport(ctx: &egui::Context) -> egui::Rect {
    let viewport = ctx.viewport_rect();
    if viewport.width() > 1.0 && viewport.height() > 1.0 { viewport } else { ctx.content_rect() }
}

fn short_path(p: &Path) -> String {
    let s = p.display().to_string().replace("/storage/emulated/0", "/sdcard");
    let n = s.chars().count();
    if n > 44 { format!("…{}", s.chars().skip(n - 40).collect::<String>()) } else { s }
}

/// Normalized install-root path for comparisons (`/sdcard` → emulated storage).
fn norm_install_root(path: &Path) -> String {
    path.to_string_lossy().replace("/sdcard", "/storage/emulated/0").trim_end_matches('/').to_string()
}

/// The config default (`/storage/emulated/0/Game/FFXI`).
pub fn is_default_install_dir(path: &Path) -> bool {
    norm_install_root(path) == norm_install_root(&crate::config::default_game_dir())
}

fn install_dir_has_content(game_dir: &Path) -> bool {
    game_dir.is_dir() && std::fs::read_dir(game_dir).map(|mut rd| rd.next().is_some()).unwrap_or(false)
}

/// Deletes everything under the install folder (not the folder itself). Non-default paths need `allow_non_default`.
pub fn wipe_install_dir(game_dir: &Path, allow_non_default: bool) -> std::io::Result<()> {
    if !is_default_install_dir(game_dir) && !allow_non_default {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "refusing to wipe a non-default install folder without confirmation",
        ));
    }
    if !game_dir.is_dir() {
        return Ok(());
    }
    #[cfg(target_os = "android")]
    let _storage = crate::client::server_picker::changing_files(game_dir);
    for entry in std::fs::read_dir(game_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            std::fs::remove_dir_all(path)?;
        } else {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// Which choice the in-app folder list is filling in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Browse {
    Existing,
    InstallTo,
}

#[derive(Clone)]
enum WipeStatus {
    Running,
    Finished(Result<(), String>),
}

pub struct FirstRun {
    game_dir: PathBuf,
    stage: Arc<Mutex<Stage>>,
    open_servers: bool,
    progress: Arc<Progress>,
    /// The folder that will hold `FINAL FANTASY XI`, as typed.
    path_input: String,
    browse: Option<Browse>,
    /// Folder the in-app list is showing while `browse` is set.
    browser_at: PathBuf,
    note: String,
    /// A tap on **Remove old install files** for a custom install folder is waiting for confirmation.
    wipe_confirm: Option<PathBuf>,
    wipe_job: Arc<Mutex<Option<WipeStatus>>>,
    /// Install folder being wiped (for the success note).
    wipe_active_path: Option<PathBuf>,
}

impl FirstRun {
    /// The game folder (parent of `FINAL FANTASY XI`) if the install path field resolves.
    fn resolved_game_dir(&self) -> Option<PathBuf> {
        let typed = PathBuf::from(self.path_input.trim());
        let pick = if typed.as_os_str().is_empty() { self.game_dir.clone() } else { typed };
        existing(&pick).ok()
    }

    fn use_files(&mut self, action: &mut Action) {
        self.note.clear();
        if !crate::android_fs::has_all_files_access() {
            self.note = "Turn on All files access (step 1), then choose Use these files.".into();
            return;
        }
        let typed = PathBuf::from(self.path_input.trim());
        let pick = if typed.as_os_str().is_empty() { self.game_dir.clone() } else { typed };
        match usable(&pick) {
            Ok(game_dir) => {
                log::info!("using game files in {}", game_dir.display());
                crate::android_fs::mark_setup_done(&game_dir);
                self.path_input = game_dir.display().to_string();
                self.game_dir = game_dir;
                *action = Action::Ready;
            }
            Err(e) => self.note = format!("{e:#}"),
        }
    }

    pub fn manual(game_dir: PathBuf) -> Self {
        let mut setup = Self::new(game_dir);
        setup.open_servers = false;
        setup
    }

    pub fn new(game_dir: PathBuf) -> Self {
        // Configs from before shared storage kept the game in app storage.
        let game_dir =
            if crate::config::in_app_storage(&game_dir) { crate::config::default_game_dir() } else { game_dir };
        let stage = if needs_recovery(&game_dir) && !crate::client::horizon::managed(&game_dir.join("FINAL FANTASY XI"))
        {
            Stage::Recovery
        } else {
            Stage::Ask
        };
        Self {
            path_input: game_dir.display().to_string(),
            game_dir,
            open_servers: matches!(stage, Stage::Ask),
            stage: Arc::new(Mutex::new(stage)),
            progress: Arc::new(Progress::default()),
            browse: None,
            browser_at: crate::client::folder_pick::storage_root(),
            note: String::new(),
            wipe_confirm: None,
            wipe_job: Arc::new(Mutex::new(None)),
            wipe_active_path: None,
        }
    }

    fn wipe_running(&self) -> bool {
        matches!(&*self.wipe_job.lock().unwrap(), Some(WipeStatus::Running))
    }

    fn start_wipe(&mut self, path: PathBuf, allow_non_default: bool) {
        if self.wipe_running() {
            return;
        }
        self.note.clear();
        self.wipe_active_path = Some(path.clone());
        let job = self.wipe_job.clone();
        *job.lock().unwrap() = Some(WipeStatus::Running);
        std::thread::spawn(move || {
            let r = wipe_install_dir(&path, allow_non_default).map_err(|e| e.to_string());
            if r.is_ok() {
                crate::android_fs::clear_setup_done();
                log::info!("wiped {}", path.display());
            }
            *job.lock().unwrap() = Some(WipeStatus::Finished(r));
        });
    }

    fn poll_wipe_job(&mut self) {
        let snap = self.wipe_job.lock().unwrap().clone();
        let Some(WipeStatus::Finished(r)) = snap else { return };
        *self.wipe_job.lock().unwrap() = None;
        let path = self.wipe_active_path.take();
        match r {
            Ok(()) => {
                if let Some(p) = path {
                    self.note = format!("Removed old files under {}.", short_path(&p));
                }
                self.wipe_confirm = None;
                if matches!(*self.stage.lock().unwrap(), Stage::Recovery) {
                    *self.stage.lock().unwrap() = Stage::Ask;
                }
            }
            Err(e) => self.note = format!("Could not remove files: {e}"),
        }
    }

    fn wipe_progress_ui(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(egui::RichText::new("Removing files…").size(14.0));
        });
        ui.label(
            egui::RichText::new("Large installs can take a few minutes. Leave this screen open.").size(11.0).weak(),
        );
    }

    /// Where the game files go (the config default, or the folder picked).
    pub fn game_dir(&self) -> &Path {
        &self.game_dir
    }

    fn install_parent(&self) -> PathBuf {
        let typed = PathBuf::from(self.path_input.trim());
        if typed.as_os_str().is_empty() { self.game_dir.clone() } else { typed }
    }

    fn validate_install_parent(&mut self) -> Option<PathBuf> {
        self.note.clear();
        let parent = PathBuf::from(self.path_input.trim());
        let default = crate::config::default_game_dir();
        if parent.as_os_str().is_empty() {
            self.note = format!(
                "Enter the install folder (for example {}, which will hold FINAL FANTASY XI).",
                default.display()
            );
            return None;
        }
        if crate::config::in_app_storage(&parent) {
            self.note = format!(
                "Install on shared storage (for example {}), not in the app's private data.",
                default.display()
            );
            return None;
        }
        if crate::client::horizon::managed(&parent.join("FINAL FANTASY XI")) {
            self.note = "Choose the matching server installer to resume or update these files.".into();
            return None;
        }
        if let Err(e) = std::fs::create_dir_all(&parent) {
            self.note = format!("Cannot use that install folder: {e}");
            return None;
        }
        Some(parent)
    }

    fn begin_download(&mut self) -> Action {
        if !crate::android_fs::has_all_files_access() {
            self.note = "Turn on All files access in settings, then try again.".into();
            return Action::None;
        }
        let Some(parent) = self.validate_install_parent() else {
            return Action::None;
        };
        log::info!("downloading and installing to {}", parent.display());
        self.game_dir = parent.clone();
        self.start_download();
        Action::Begin(parent)
    }

    fn start_download(&self) {
        set(&self.progress, "Starting…", 0, 0);
        *self.stage.lock().unwrap() = Stage::Working;
        let (game_dir, stage, progress) = (self.game_dir.clone(), self.stage.clone(), self.progress.clone());
        crate::client::server_picker::progress::Monitor::base(progress.clone()).spawn(move || {
            // A panic would leave the window on its progress bar for good.
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                crate::android_fs::clear_setup_done();
                super::run(&game_dir, &progress)?;
                crate::android_fs::mark_setup_done(&game_dir);
                Ok::<(), anyhow::Error>(())
            }))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("the download stopped unexpectedly (see logcat)")));
            *stage.lock().unwrap() = match r {
                Ok(()) => Stage::Done,
                Err(e) => {
                    log::warn!("first start download: {e:#}");
                    Stage::Failed(format!("{e:#}"))
                }
            };
        });
    }

    /// Applies a folder from the system picker (`browse` says which field it was for).
    fn apply_folder_pick(&mut self, what: Browse, dir: &Path) {
        log::info!("folder picked: {}", dir.display());
        match what {
            Browse::InstallTo => {
                self.path_input = dir.display().to_string();
                self.game_dir = dir.to_path_buf();
                self.note = format!("Install to {}", short_path(dir));
            }
            Browse::Existing => {
                self.path_input = dir.display().to_string();
                if !crate::android_fs::has_all_files_access() {
                    self.note = "Turn on All files access (step 1) to use this folder.".into();
                } else {
                    match usable(dir) {
                        Ok(game_dir) => {
                            log::info!("picked game files in {}", game_dir.display());
                            self.path_input = game_dir.display().to_string();
                            self.game_dir = game_dir;
                            self.note.clear();
                        }
                        Err(e) => {
                            self.note = format!("{e:#}");
                        }
                    }
                }
            }
        }
    }

    fn open_browser(&mut self, what: Browse, hint: &Path) {
        self.browser_at = crate::client::folder_pick::start_dir(hint);
        self.browse = Some(what);
    }

    /// In-app folder list. Returns true when it drew (the rest of the form stays hidden).
    fn folder_browser(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(what) = self.browse else { return false };
        let title = match what {
            Browse::Existing => "Choose the folder containing FINAL FANTASY XI",
            Browse::InstallTo => "Choose where to install FINAL FANTASY XI",
        };
        ui.label(egui::RichText::new(title).size(15.0));
        if !self.note.is_empty() {
            ui.label(egui::RichText::new(&self.note).size(13.0).color(egui::Color32::from_rgb(0xe0, 0xa0, 0x70)));
        }
        let cwd = self.browser_at.clone();
        let listing = crate::client::folder_pick::dir_listing(&cwd);
        match crate::client::folder_pick::browser(ui, &cwd, listing, false) {
            crate::client::folder_pick::BrowserAction::Up => {
                self.browser_at = crate::client::folder_pick::go_up(&cwd);
            }
            crate::client::folder_pick::BrowserAction::Enter(dir) => self.browser_at = dir,
            crate::client::folder_pick::BrowserAction::Use => {
                self.browse = None;
                self.apply_folder_pick(what, &cwd);
            }
            crate::client::folder_pick::BrowserAction::Cancel => {
                self.browse = None;
                self.note = "No folder was chosen.".into();
            }
            crate::client::folder_pick::BrowserAction::None => {}
        }
        true
    }

    /// The window (egui: no game art exists yet).
    pub fn ui(&mut self, ctx: &egui::Context, _modern: Option<&super::super::modern::Modern>) -> Action {
        // A clean start enters the server picker once. Back still reaches the manual and recovery tools.
        if std::mem::take(&mut self.open_servers) {
            return Action::Servers;
        }
        self.poll_wipe_job();
        let failed = match &*self.stage.lock().unwrap() {
            Stage::Done => return Action::Ready,
            Stage::Failed(e) => Some(e.clone()),
            _ => None,
        };
        let working = matches!(&*self.stage.lock().unwrap(), Stage::Working);
        let wiping = self.wipe_running();
        let recovery = matches!(&*self.stage.lock().unwrap(), Stage::Recovery);
        let mut action = Action::None;
        let viewport = firstrun_viewport(ctx);
        let pin_footer = !working && !wiping && self.browse.is_none();
        let footer_reserve = if pin_footer { FIRSTRUN_FOOTER_H } else { 0.0 };
        let body_scroll = (viewport.height() - FIRSTRUN_HEADER_H - FIRSTRUN_FRAME_VPAD - footer_reserve).max(64.0);
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            viewport,
            0.0,
            egui::Color32::from_rgb(0x12, 0x14, 0x22),
        );
        egui::Area::new(egui::Id::unique("first run")).fixed_pos(viewport.min).show(ctx, |ui| {
            ui.set_width(viewport.width());
            ui.set_min_height(viewport.height());
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(0x1e, 0x22, 0x3a))
                .inner_margin(egui::Margin::symmetric(12, 12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height((viewport.height() - FIRSTRUN_FRAME_VPAD).max(120.0));
                    ui.style_mut().spacing.button_padding = egui::vec2(10.0, 6.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("FINAL FANTASY XI game files")
                                .size(20.0)
                                .color(egui::Color32::from_rgb(0xe8, 0xc8, 0x80)),
                        );
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical()
                            .scroll_source(egui::scroll_area::ScrollSource::ALL)
                            .id_salt("firstrun body")
                            .auto_shrink([false, false])
                            .max_height(body_scroll)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                match (&failed, working, recovery) {
                                    (Some(e), _, _) => self.failed_body(ui, e, &mut action),
                                    (None, true, _) => self.progress_ui(ui),
                                    (None, false, true) => {
                                        self.recovery_body(ui);
                                        if !wiping {
                                            self.recovery_actions(ui, &mut action);
                                        }
                                    }
                                    (None, false, false) => self.ask_ui_scroll(ui, &mut action),
                                }
                            });
                        if pin_footer && matches!(action, Action::None) && !self.wipe_running() {
                            ui.add_space(8.0);
                            if ui.button(egui::RichText::new("Back").size(18.0)).clicked()
                                || ctx.input(|i| {
                                    i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::BrowserBack)
                                })
                            {
                                action = Action::Back;
                            }
                        }
                    });
                });
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(if working || wiping { 250 } else { 16 }));
        action
    }

    fn check_install_complete(&mut self, action: &mut Action) {
        self.note.clear();
        if !crate::android_fs::has_all_files_access() {
            self.note = "Turn on All files access in settings, then try again.".into();
            return;
        }
        let parent = self.install_parent();
        let ffxi = parent.join("FINAL FANTASY XI");
        if !install_complete(&ffxi) {
            self.note = "Install is still incomplete (see details above).".into();
            return;
        }
        match usable(&parent) {
            Ok(game_dir) => {
                log::info!("recovery: install at {} is complete", game_dir.display());
                crate::android_fs::mark_setup_done(&game_dir);
                self.game_dir = game_dir.clone();
                self.path_input = game_dir.display().to_string();
                *action = Action::Ready;
            }
            Err(e) => self.note = format!("{e:#}"),
        }
    }

    fn recovery_wipe(&mut self, install_parent: &Path) {
        if is_default_install_dir(install_parent) {
            self.start_wipe(install_parent.to_path_buf(), false);
        } else {
            self.wipe_confirm = Some(install_parent.to_path_buf());
            self.note.clear();
        }
    }

    fn recovery_body(&mut self, ui: &mut egui::Ui) {
        if self.wipe_running() {
            self.wipe_progress_ui(ui);
            return;
        }
        let install_parent = self.install_parent();
        let ffxi = install_parent.join("FINAL FANTASY XI");
        ui.label(egui::RichText::new("Install needs attention").size(17.0));
        ui.label(
            egui::RichText::new(
                "Game files on disk look incomplete or stale (a crash, partial install, or a cleared setup flag).",
            )
            .size(13.0)
            .weak(),
        );
        ui.add_space(6.0);
        ui.label(egui::RichText::new(short_path(&install_parent)).size(13.0).font(egui::FontId::monospace(13.0)));
        ui.label(
            egui::RichText::new(install_incomplete_detail(&ffxi))
                .size(12.0)
                .color(egui::Color32::from_rgb(0xe0, 0xa0, 0x70)),
        );
        if let Some(pending) = self.wipe_confirm.clone() {
            if norm_install_root(&pending) != norm_install_root(&install_parent) {
                self.wipe_confirm = None;
            }
        }
        if let Some(pending) = self.wipe_confirm.clone() {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(format!(
                    "Delete everything under {}? This cannot be undone.",
                    short_path(&pending)
                ))
                .size(12.0)
                .color(egui::Color32::from_rgb(0xe0, 0xa0, 0x70)),
            );
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.wipe_running(), egui::Button::new("Delete all")).clicked() {
                    self.start_wipe(pending.clone(), true);
                }
                if ui.add_enabled(!self.wipe_running(), egui::Button::new("Cancel")).clicked() {
                    self.wipe_confirm = None;
                }
            });
        }
        if !self.note.is_empty() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(&self.note).size(12.0).weak());
        }
        if !crate::android_fs::poll_all_files_access().unwrap_or(false) {
            ui.label(egui::RichText::new("All files access is required to check or wipe on-device files.").weak());
        }
    }

    fn recovery_actions(&mut self, ui: &mut egui::Ui, action: &mut Action) {
        let install_parent = self.install_parent();
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !self.wipe_running(),
                    egui::Button::new(egui::RichText::new("Check install complete").size(15.0)),
                )
                .clicked()
            {
                self.check_install_complete(action);
            }
            if self.wipe_confirm.is_none() {
                let wipe_label = if is_default_install_dir(&install_parent) {
                    "Wipe Game/FFXI folder"
                } else {
                    "Wipe install folder"
                };
                if ui
                    .add_enabled(!self.wipe_running(), egui::Button::new(egui::RichText::new(wipe_label).size(15.0)))
                    .clicked()
                {
                    self.recovery_wipe(&install_parent);
                }
            }
            if ui.add_enabled(!self.wipe_running(), egui::Button::new("Continue to setup")).clicked() {
                *self.stage.lock().unwrap() = Stage::Ask;
                self.note.clear();
            }
        });
    }

    fn ask_ui_scroll(&mut self, ui: &mut egui::Ui, action: &mut Action) {
        if self.folder_browser(ui) {
            return;
        }
        let install_parent = self.install_parent();
        let all_files = crate::android_fs::poll_all_files_access().unwrap_or(false);
        let step = |n: &str| egui::RichText::new(n).size(14.0).color(egui::Color32::LIGHT_GRAY);
        let green = egui::Color32::from_rgb(0x90, 0xc8, 0x90);

        ui.label(step("Step 1"));
        ui.label(egui::RichText::new("All files access").size(15.0));
        ui.horizontal(|ui| {
            if ui.button("Open settings").clicked() {
                crate::android_fs::request_all_files_access();
            }
            let (status, color) =
                if all_files { ("Active", green) } else { ("Not active", egui::Color32::from_rgb(0xe0, 0xa0, 0x70)) };
            ui.label(egui::RichText::new(status).size(13.0).color(color));
        });
        ui.add_space(10.0);
        ui.label(step("Step 2"));
        let available = all_files && !self.wipe_running();
        ui.horizontal_wrapped(|ui| {
            if available && self.resolved_game_dir().is_some() {
                if ui.button("Use these files").clicked() {
                    self.use_files(action);
                }
            } else if ui.add_enabled(available, egui::Button::new("Download Square Enix files")).clicked() {
                *action = self.begin_download();
            }
            if ui.add_enabled(available, egui::Button::new("Existing install")).clicked() {
                self.note = "Choose the folder that contains FINAL FANTASY XI.".into();
                self.open_browser(Browse::Existing, &install_parent);
            }
        });
        if !self.note.is_empty() {
            ui.label(egui::RichText::new(&self.note).size(13.0).color(egui::Color32::from_rgb(0xe0, 0xa0, 0x70)));
        }
        ui.add_space(8.0);
        ui.add_enabled_ui(available, |ui| self.ask_ui_install_to(ui, &install_parent));
    }

    fn ask_ui_install_to(&mut self, ui: &mut egui::Ui, install_parent: &Path) {
        ui.label(egui::RichText::new("Square Enix install folder").size(14.0));
        ui.label(egui::RichText::new(short_path(install_parent)).size(13.0).font(egui::FontId::monospace(13.0)));
        if ui.button("Browse install folder").clicked() {
            self.note.clear();
            self.open_browser(Browse::InstallTo, install_parent);
        }
        self.ask_ui_wipe_install(ui, install_parent);
    }

    fn ask_ui_wipe_install(&mut self, ui: &mut egui::Ui, install_parent: &Path) {
        if crate::client::horizon::managed(&install_parent.join("FINAL FANTASY XI")) {
            ui.label("Manage server files in Game files on the launcher.");
            return;
        }
        if self.wipe_running() {
            ui.add_space(6.0);
            self.wipe_progress_ui(ui);
            return;
        }
        if !install_dir_has_content(install_parent) {
            self.wipe_confirm = None;
            return;
        }
        if let Some(pending) = self.wipe_confirm.clone() {
            if norm_install_root(&pending) != norm_install_root(install_parent) {
                self.wipe_confirm = None;
            }
        }
        if let Some(pending) = self.wipe_confirm.clone() {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(format!(
                    "Delete everything under {}? This cannot be undone.",
                    short_path(&pending)
                ))
                .size(12.0)
                .color(egui::Color32::from_rgb(0xe0, 0xa0, 0x70)),
            );
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.wipe_running(), egui::Button::new("Delete all")).clicked() {
                    self.start_wipe(pending.clone(), true);
                }
                if ui.add_enabled(!self.wipe_running(), egui::Button::new("Cancel")).clicked() {
                    self.wipe_confirm = None;
                }
            });
            return;
        }
        ui.add_space(4.0);
        if ui.add_enabled(!self.wipe_running(), egui::Button::new("Remove old install files")).clicked() {
            if is_default_install_dir(install_parent) {
                self.start_wipe(install_parent.to_path_buf(), false);
            } else {
                self.wipe_confirm = Some(install_parent.to_path_buf());
                self.note.clear();
            }
        }
    }

    fn progress_ui(&self, ui: &mut egui::Ui) {
        let p = &self.progress;
        let (done, total) = (p.done.load(Ordering::Relaxed), p.total.load(Ordering::Relaxed));
        let phase = p.phase.lock().unwrap().clone();
        ui.label(egui::RichText::new(&phase).size(14.0));
        if total > 0 {
            ui.label(
                egui::RichText::new(format!("{:.2} / {:.2} GB", done as f64 / 1e9, total as f64 / 1e9))
                    .size(12.0)
                    .weak(),
            );
        }
        let note = closing_note(&phase);
        if !note.is_empty() {
            ui.label(egui::RichText::new(note).weak().size(11.0));
        }
        ui.add_space(8.0);
        ui.add(
            egui::ProgressBar::new(p.fraction())
                .desired_width(ui.available_width())
                .fill(egui::Color32::from_rgb(0x9a, 0x7a, 0x40)),
        );
    }

    fn failed_body(&mut self, ui: &mut egui::Ui, failed: &str, action: &mut Action) {
        ui.label("It did not finish:");
        ui.label(egui::RichText::new(failed).weak().size(13.0));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Try again").clicked() {
                *self.stage.lock().unwrap() = Stage::Ask;
                *action = self.begin_download();
            }
            if needs_recovery(&self.install_parent()) && ui.button("Recovery options").clicked() {
                *self.stage.lock().unwrap() = Stage::Recovery;
                self.note.clear();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advanced_setup_has_only_original_files_and_returns_to_launcher() {
        let ctx = egui::Context::default();
        let mut setup = FirstRun::manual(PathBuf::from("/storage/emulated/0/empty-setup-fixture"));
        let mut frame = |events| {
            let mut action = Action::None;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 400.))),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| action = setup.ui(ui.ctx(), None));
            output.textures_delta.clear();
            let labels: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos + t.galley.size() * 0.5)),
                    _ => None,
                })
                .collect();
            (action, labels)
        };
        frame(vec![]);
        let (_, labels) = frame(vec![]);
        for text in ["Download Square Enix files", "Existing install", "Browse install folder", "Back"] {
            assert!(labels.iter().any(|(s, _)| s == text), "{labels:?}");
        }
        assert!(!labels.iter().any(|(s, _)| s.contains("HorizonXI")
            || s.contains("Server profile")
            || matches!(s.as_str(), "Choose a server" | "Start" | "Quit")));
        let pos = labels.iter().find(|(s, _)| s == "Back").unwrap().1;
        assert!(pos.y > 340. && pos.y < 400.);
        let tap = |pressed| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: Default::default(),
                },
            ]
        };
        frame(tap(true));
        assert!(matches!(frame(tap(false)).0, Action::Back));
    }

    #[test]
    fn default_install_dir_matches_emulated_and_sdcard_aliases() {
        let default = crate::config::default_game_dir();
        assert!(is_default_install_dir(&default));
        assert!(is_default_install_dir(&PathBuf::from("/sdcard/Game/FFXI")));
        assert!(!is_default_install_dir(&PathBuf::from("/storage/emulated/0/Documents/FFXI")));
    }

    #[test]
    fn wipe_refuses_custom_install_root_without_confirmation() {
        let base = std::env::temp_dir().join(format!("vana-wipe-{}", std::process::id()));
        let custom = base.join("MyGame");
        std::fs::create_dir_all(&custom).unwrap();
        std::fs::write(custom.join("leftover.txt"), b"x").unwrap();
        assert!(wipe_install_dir(&custom, false).is_err());
        wipe_install_dir(&custom, true).unwrap();
        assert!(!install_dir_has_content(&custom));
        std::fs::remove_dir_all(&base).unwrap();
    }
}
