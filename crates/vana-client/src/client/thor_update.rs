//! vana-thor's own update check (not upstream's updater): the public GitHub releases of `Cocien/vana-thor`, asked at
//! most once a day while Config's "Update check" is on. A newer release shows as the Update window's vana-thor row
//! (client/updater.rs) with its version and title; Update there opens the release page in the browser. Nothing is
//! downloaded or installed by the app. The request is a plain GET with the client's usual user agent: no account,
//! token or device detail. A failed check (offline, rate limit, bad JSON) says nothing and changes nothing.

// The check itself runs in the Android build only; the rules here are tested on the host.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use super::updater;
#[cfg(target_os = "android")]
use crate::config::Config;

/// The repository whose releases are offered.
pub const REPO: &str = "Cocien/vana-thor";
/// Seconds between checks.
const DAY: u64 = 24 * 60 * 60;
/// The longest release title shown.
const TITLE_MAX: usize = 60;

/// A newer release: its tag (`thor-0.4.1`) and its title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub tag: String,
    pub title: String,
}

/// The version in a tag or version name, without the `thor-` or `v` prefix: `thor-0.4.0-rc1` -> `0.4.0-rc1`. One to
/// four numeric parts, then an optional `-pre.release` part and an optional `+build` part. None for anything else.
pub fn version(tag: &str) -> Option<&str> {
    let v = tag.trim();
    let v = v.strip_prefix("thor-").or_else(|| v.strip_prefix('v')).unwrap_or(v);
    let (rest, build) = v.split_once('+').map_or((v, None), |(r, b)| (r, Some(b)));
    let (core, pre) = rest.split_once('-').map_or((rest, None), |(c, p)| (c, Some(p)));
    let idents = |s: &str| s.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric()));
    let nums = core.split('.').count() <= 4
        && core.split('.').all(|p| !p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit()));
    (nums && pre.is_none_or(idents) && build.is_none_or(idents)).then_some(v)
}

/// Whether `tag` names a version newer than `running`. Either one not a version: false.
pub fn newer(tag: &str, running: &str) -> bool {
    match (version(tag), version(running)) {
        (Some(a), Some(b)) => updater::newer(a, b),
        _ => false,
    }
}

/// A pre-release version (`0.4.0-rc1`).
pub fn prerelease(tag: &str) -> bool {
    version(tag).is_some_and(|v| v.split_once('+').map_or(v, |(r, _)| r).contains('-'))
}

/// The running build's version when it is a vana-thor release build (`thor-x.y.z`, the APK's version name). A build
/// without that name (a debug build, a desktop build) is never offered anything.
pub fn running_thor(name: &str) -> Option<&str> {
    name.trim().starts_with("thor-").then(|| version(name)).flatten()
}

/// The release page of `tag`, built here from the checked tag (the answer's own links are not used).
pub fn page_url(tag: &str) -> String {
    format!("https://github.com/{REPO}/releases/tag/{tag}")
}

/// A release's title for one line of the Update window: its name without control characters, cut to `TITLE_MAX`
/// characters; the tag when it has none.
fn title(name: Option<&str>, tag: &str) -> String {
    let t: String = name.unwrap_or("").chars().filter(|c| !c.is_control()).collect();
    let t = t.trim();
    if t.is_empty() {
        return tag.to_string();
    }
    if t.chars().count() > TITLE_MAX { t.chars().take(TITLE_MAX - 3).chain("...".chars()).collect() } else { t.into() }
}

/// The newest release in GitHub's `/releases` answer that is newer than `running`: `thor-` tags only, never a draft.
/// A pre-release (GitHub's flag, or a `-rc` style version) only with `pre`.
pub fn pick(releases: &serde_json::Value, running: &str, pre: bool) -> Option<Found> {
    let mut best: Option<Found> = None;
    for r in releases.as_array().into_iter().flatten() {
        let Some(tag) = r["tag_name"].as_str().map(str::trim) else { continue };
        if !tag.starts_with("thor-") || version(tag).is_none() || r["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        if !pre && (r["prerelease"].as_bool().unwrap_or(false) || prerelease(tag)) {
            continue;
        }
        if newer(tag, running) && best.as_ref().is_none_or(|b| newer(tag, &b.tag)) {
            best = Some(Found { tag: tag.to_string(), title: title(r["name"].as_str(), tag) });
        }
    }
    best
}

/// Pre-releases are offered: the player asked for them, or the running build is one.
pub fn wants_pre(opted_in: bool, running: &str) -> bool {
    opted_in || prerelease(running)
}

/// Whether a check is due: none yet, a day since the last one, or a clock that went backwards.
pub fn due(last: u64, now: u64) -> bool {
    last == 0 || now < last || now - last >= DAY
}

/// The release a saved check found, while it is still one to offer: newer than the running build, and a pre-release
/// only where those are wanted.
pub fn kept(tag: &str, title: &str, running: &str, pre: bool) -> Option<Found> {
    (tag.starts_with("thor-") && newer(tag, running) && (pre || !prerelease(tag)))
        .then(|| Found { tag: tag.to_string(), title: self::title(Some(title), tag) })
}

/// The Update window's row for a found release: Update opens `url`, the release page.
pub fn release(f: &Found) -> updater::Release {
    updater::Release { tag: f.tag.clone(), url: page_url(&f.tag), size: 0, sig_url: None, page: Some(f.title.clone()) }
}

/// One check: GitHub's answer, read with `pick`. An answer that is not a list of releases is an error, so it
/// cannot pass for "nothing newer".
#[cfg(target_os = "android")]
fn fetch(running: &str, pre: bool) -> anyhow::Result<Option<Found>> {
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=30");
    let v: serde_json::Value = serde_json::from_str(&updater::get_text(&url)?)?;
    anyhow::ensure!(v.is_array(), "not a release list");
    Ok(pick(&v, running, pre))
}

#[cfg(target_os = "android")]
#[derive(Default)]
struct State {
    /// The start-up step is done (the saved release looked at, a due check started), and whether it was done with
    /// pre-releases wanted.
    started: Option<bool>,
    /// A check's answer for the game thread to save.
    answer: Option<Option<Found>>,
    /// The release on offer.
    offer: Option<Found>,
}

#[cfg(target_os = "android")]
static STATE: std::sync::Mutex<Option<State>> = std::sync::Mutex::new(None);

/// Every frame, on the game thread (App::thor_after_frame): starts the day's check once per run, saves its answer,
/// and keeps the Update window's vana-thor row showing the release on offer. Never waits for the network.
#[cfg(target_os = "android")]
pub fn tick(cfg: &mut Config, status: Option<&updater::Shared>) {
    use crate::lock::Locked;
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = guard.get_or_insert_with(State::default);
    // The APK's version name, asked once (a JNI call).
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let name = NAME.get_or_init(updater::running_client_version);
    let running = if cfg.thor_update_check { running_thor(name) } else { None };
    let Some(running) = running else {
        // Off (or not a release build): nothing is asked and nothing stays on offer.
        st.offer = None;
        st.started = None;
        if let Some(s) = status {
            let mut s = s.locked();
            if matches!(&s.client, updater::Client::Available(r) if r.page.is_some()) {
                s.client = updater::Client::Current;
            }
        }
        return;
    };
    let pre = wants_pre(cfg.thor_update_prerelease, running);
    let mut save = false;
    if st.started.is_some_and(|with| with != pre) {
        // Test builds switched: the day's answer was for the other choice, so the check runs again now.
        st.started = None;
        cfg.thor_update_last = 0;
    }
    if st.started.is_none() {
        st.started = Some(pre);
        st.offer = kept(&cfg.thor_update_tag, &cfg.thor_update_title, running, pre);
        if st.offer.is_none() && !cfg.thor_update_tag.is_empty() {
            // Installed since, or pre-releases no longer wanted.
            cfg.thor_update_tag.clear();
            cfg.thor_update_title.clear();
            save = true;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        if due(cfg.thor_update_last, now) {
            // Stamped before the request: one request a day, whatever its answer.
            cfg.thor_update_last = now;
            save = true;
            let running = running.to_string();
            std::thread::spawn(move || match fetch(&running, pre) {
                Ok(found) => {
                    log::info!("vana-thor update check: {}", found.as_ref().map_or("up to date", |f| f.tag.as_str()));
                    if let Some(st) = STATE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                        st.answer = Some(found);
                    }
                }
                // Offline, rate limited or not JSON: nothing is said and the saved state stays.
                Err(e) => log::debug!("vana-thor update check: {e:#}"),
            });
        }
    }
    if let Some(found) = st.answer.take() {
        // Judged again here: the settings may have changed while the request was out.
        let found = found.and_then(|f| kept(&f.tag, &f.title, running, pre));
        cfg.thor_update_tag = found.as_ref().map_or_else(String::new, |f| f.tag.clone());
        cfg.thor_update_title = found.as_ref().map_or_else(String::new, |f| f.title.clone());
        st.offer = found;
        save = true;
    }
    // A config that could not be read is never written over unprompted; the stamp then holds for this run only.
    if save
        && cfg.loaded_ok
        && let Err(e) = cfg.save()
    {
        log::warn!("saving the config: {e:#}");
    }
    let Some(s) = status else { return };
    let mut s = s.locked();
    match (&st.offer, &s.client) {
        // The start-up check's thread still has the row; it is set once that has answered.
        (_, updater::Client::Checking) => {}
        (Some(f), updater::Client::Available(r)) if r.tag == f.tag && r.page.is_some() => {}
        (Some(f), _) => s.client = updater::Client::Available(release(f)),
        (None, updater::Client::Available(r)) if r.page.is_some() => s.client = updater::Client::Current,
        (None, _) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn versions() {
        assert_eq!(version("thor-0.4.0"), Some("0.4.0"));
        assert_eq!(version("0.3.10"), Some("0.3.10"));
        assert_eq!(version("v0.4.0-rc1"), Some("0.4.0-rc1"));
        assert_eq!(version("thor-0.4.0-rc.2+build5"), Some("0.4.0-rc.2+build5"));
        assert_eq!(version(" thor-1 "), Some("1"));
        for bad in [
            "",
            "thor-",
            "thor",
            "latest",
            "thor-0.4.x",
            "thor-0..4",
            "0.4.0-",
            "0.4.0-rc 1",
            "0.4.0/../x",
            "thor-thor-0.4.0",
            "1.2.3.4.5",
            "99999999999999999999.0",
            "0.4.0-rc1?x=1",
            "android-v1.0.16-rc7",
        ] {
            assert_eq!(version(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn comparison() {
        // A newer release, the same one, an older one.
        assert!(newer("0.4.0", "0.3.10"));
        assert!(!newer("0.3.10", "0.4.0"));
        assert!(!newer("0.4.0", "0.4.0"));
        // 10 is above 9: numbers, not text.
        assert!(newer("0.3.10", "0.3.9"));
        // A release candidate comes before its release, and candidates order among themselves.
        assert!(newer("0.4.0", "0.4.0-rc1"));
        assert!(!newer("0.4.0-rc1", "0.4.0"));
        assert!(newer("0.4.0-rc2", "0.4.0-rc1"));
        assert!(newer("0.4.0-rc1", "0.3.10"));
        // The tag's prefix on either side.
        assert!(newer("thor-0.4.0", "thor-0.3.10"));
        assert!(newer("thor-0.4.0", "0.3.10"));
        assert!(newer("0.4.0", "thor-0.3.10"));
        assert!(!newer("thor-0.4.0", "thor-0.4.0"));
        assert!(!newer("thor-0.3.10", "thor-0.4.0"));
        // Missing parts count as 0.
        assert!(!newer("thor-0.4", "thor-0.4.0"));
        assert!(newer("thor-0.4.1", "thor-0.4"));
        // Garbage on either side is never newer.
        for bad in ["", "garbage", "thor-", "thor-x.y.z", "0.4.0 beta", "../0.5.0", "android-v9.9.9"] {
            assert!(!newer(bad, "0.3.10"), "{bad:?}");
            assert!(!newer("0.4.0", bad), "{bad:?}");
        }
    }

    #[test]
    fn prereleases_and_running_builds() {
        assert!(prerelease("thor-0.4.0-rc1") && prerelease("0.4.0-beta.2+b1"));
        assert!(!prerelease("thor-0.4.0") && !prerelease("0.4.0+rc-like") && !prerelease("garbage-rc1"));
        assert_eq!(running_thor("thor-0.4.0"), Some("0.4.0"));
        assert_eq!(running_thor("thor-0.4.0-rc1"), Some("0.4.0-rc1"));
        // A debug build's version name is upstream's; a broken name is none either.
        assert_eq!(running_thor("1.0.15"), None);
        assert_eq!(running_thor("thor-dev"), None);
        assert!(wants_pre(false, "0.4.0-rc1") && wants_pre(true, "0.4.0") && !wants_pre(false, "0.4.0"));
    }

    fn list() -> serde_json::Value {
        json!([
            { "tag_name": "thor-0.5.0-rc1", "name": "vana-thor 0.5.0 test 1", "prerelease": true, "draft": false },
            { "tag_name": "thor-0.6.0", "name": "not out yet", "prerelease": false, "draft": true },
            { "tag_name": "thor-0.4.1", "name": "vana-thor 0.4.1", "prerelease": false, "draft": false },
            { "tag_name": "thor-0.4.0", "name": "vana-thor 0.4.0", "prerelease": false, "draft": false },
            { "tag_name": "thor-0.4.2", "name": "flagged test build", "prerelease": true, "draft": false },
            { "tag_name": "android-v9.0.0", "name": "another project's tag", "prerelease": false },
            { "tag_name": "thor-nonsense", "name": "x" },
            { "name": "no tag" },
            "not a release"
        ])
    }

    #[test]
    fn picks_the_newest_full_release() {
        let found = pick(&list(), "0.3.10", false).unwrap();
        assert_eq!((found.tag.as_str(), found.title.as_str()), ("thor-0.4.1", "vana-thor 0.4.1"));
        assert_eq!(pick(&list(), "0.4.0", false).unwrap().tag, "thor-0.4.1");
        // Up to date: the pre-releases and the draft above it are not offered.
        assert_eq!(pick(&list(), "0.4.1", false), None);
        assert_eq!(pick(&list(), "0.5.0", true), None);
    }

    #[test]
    fn prereleases_only_when_wanted() {
        // Opted in, or running a pre-release: GitHub's flag and the version's own suffix both count.
        assert_eq!(pick(&list(), "0.4.1", true).unwrap().tag, "thor-0.5.0-rc1");
        assert_eq!(pick(&list(), "0.4.1", wants_pre(false, "0.4.1")), None);
        let running = "0.4.1-rc1";
        assert_eq!(pick(&list(), running, wants_pre(false, running)).unwrap().tag, "thor-0.5.0-rc1");
        // A full release tagged like a pre-release is one.
        let odd = json!([{ "tag_name": "thor-0.4.5-rc1", "name": "x", "prerelease": false }]);
        assert_eq!(pick(&odd, "0.4.0", false), None);
        assert_eq!(pick(&odd, "0.4.0", true).unwrap().tag, "thor-0.4.5-rc1");
    }

    #[test]
    fn bad_answers_offer_nothing() {
        for v in [json!(null), json!({ "message": "API rate limit exceeded" }), json!([]), json!("x"), json!([1, 2])] {
            assert_eq!(pick(&v, "0.3.10", true), None, "{v}");
        }
        // A running version that is not one: nothing.
        assert_eq!(pick(&list(), "garbage", true), None);
    }

    #[test]
    fn titles_and_pages() {
        // A long title is cut to one line's worth; control characters go.
        let v = json!([{ "tag_name": "thor-0.4.3", "name": "é".repeat(200) }]);
        let long = pick(&v, "0.4.0", false).unwrap().title;
        assert!(long.chars().count() == TITLE_MAX && long.ends_with("..."), "{long}");
        let v =
            json!([{ "tag_name": "thor-0.4.1", "name": "  line one\nline two\u{7}  " }, { "tag_name": "thor-0.4.0" }]);
        assert_eq!(pick(&v, "0.4.0", false).unwrap().title, "line oneline two");
        assert_eq!(pick(&v, "0.3.0", false).unwrap().tag, "thor-0.4.1");
        // No title: the tag.
        let v = json!([{ "tag_name": "thor-0.4.2", "name": "", "html_url": "https://example.invalid/x" }]);
        let f = pick(&v, "0.4.0", false).unwrap();
        assert_eq!(f.title, "thor-0.4.2");
        // The page is built from the tag, never taken from the answer.
        let r = release(&f);
        assert_eq!(r.url, "https://github.com/Cocien/vana-thor/releases/tag/thor-0.4.2");
        assert_eq!((r.size, r.sig_url.is_none(), r.page.as_deref()), (0, true, Some("thor-0.4.2")));
    }

    /// A found release is the Update window's third row: offered (the title screen's Update button), named with
    /// its title, and On by default.
    #[test]
    fn the_update_window_offers_the_release() {
        let found = Found { tag: "thor-0.4.1".into(), title: "vana-thor 0.4.1".into() };
        let status: updater::Shared = std::sync::Arc::new(std::sync::Mutex::new(updater::Status {
            game: updater::Game::Current,
            viewer: None,
            client: updater::Client::Available(release(&found)),
        }));
        assert!(status.lock().unwrap().any());
        let view = updater::UpdateUi::open(status.clone(), std::path::PathBuf::new()).view(1280.0, 720.0);
        assert!(view.texts.iter().any(|t| t.text.ends_with(" to thor-0.4.1: vana-thor 0.4.1")), "no such row");
        assert_eq!(
            view.toggles.iter().map(|t| (t.1, t.2)).collect::<Vec<_>>(),
            [("Off", false), ("Off", false), ("On", true)]
        );
        // Nothing found: nothing offered.
        status.lock().unwrap().client = updater::Client::Current;
        assert!(!status.lock().unwrap().any());
    }

    #[test]
    fn once_a_day() {
        let now = 1_800_000_000;
        assert!(due(0, now));
        assert!(!due(now, now));
        assert!(!due(now - DAY + 1, now));
        assert!(due(now - DAY, now));
        // A clock set back does not stop the checks for ever.
        assert!(due(now + 5, now));
    }

    #[test]
    fn a_saved_release_is_kept_while_it_is_newer() {
        assert_eq!(kept("thor-0.4.1", "vana-thor 0.4.1", "0.4.0", false).unwrap().tag, "thor-0.4.1");
        // Installed since.
        assert_eq!(kept("thor-0.4.1", "t", "0.4.1", false), None);
        // A pre-release found while those were wanted.
        assert_eq!(kept("thor-0.5.0-rc1", "t", "0.4.1", false), None);
        assert!(kept("thor-0.5.0-rc1", "t", "0.4.1", true).is_some());
        // Nothing saved, or a hand-edited value.
        assert_eq!(kept("", "", "0.4.0", true), None);
        assert_eq!(kept("0.9.0", "t", "0.4.0", true), None);
        assert_eq!(kept("thor-9/../x", "t", "0.4.0", true), None);
    }
}
