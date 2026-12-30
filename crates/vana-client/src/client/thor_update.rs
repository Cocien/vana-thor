//! vana-thor's own update check (not upstream's updater): the public GitHub releases of `Cocien/vana-thor`, asked at
//! most once a day while Config's "Update check" is on. A newer release shows as the Update window's vana-thor row
//! (client/updater.rs) with its version and title; Update there opens the release page in the browser. Only the
//! launcher's App update page (client/updater/apk.rs) downloads an APK, when the player asks for it. The request is a plain GET with the client's usual user agent: no account,
//! token or device detail. A failed check (offline, rate limit, bad JSON) is logged and tried again later.
//!
//! When it asks: never before the title screen has drawn (the first-start window is over, so Config is reachable);
//! on a config that has never checked, not until `FIRST_WAIT` of run time after that; then once a day. A failed check
//! is tried again an hour later, `RETRIES` times, then waits for the next day. Nothing is asked, saved or offered
//! while the config could not be read.

// The check itself runs in the Android build only; the rules here are tested on the host.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use super::updater;
use std::cmp::Ordering;

/// The repository whose releases are offered.
pub const REPO: &str = "Cocien/vana-thor";
/// Seconds between checks.
const DAY: u64 = 24 * 60 * 60;
/// Seconds before a failed check is tried again, and how many times before it waits for the next day.
const HOUR: u64 = 60 * 60;
const RETRIES: u8 = 3;
/// Switching Test builds asks again, this many seconds after the last request at the soonest.
const MINUTE: u64 = 60;
/// A config that has never checked: seconds of run time at the title screen or later before the first request.
const FIRST_WAIT: u64 = 5 * 60;
/// The request's time limit and the most of its answer that is read.
#[cfg(target_os = "android")]
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
#[cfg(target_os = "android")]
const ANSWER_MAX: u64 = 1024 * 1024;
/// The longest release title kept, and the longest row line shown (one line of the Update window).
const TITLE_MAX: usize = 60;
const ROW_MAX: usize = 48;

/// A newer release: its tag (`thor-0.4.1`), its title, and whether it is a pre-release (GitHub's flag, or a `-rc`
/// style version).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub tag: String,
    pub title: String,
    pub pre: bool,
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

/// A pre-release part against another: numbers by value and below words (semver); two words with the same letters
/// in front by the number after them, so `rc10` comes after `rc2`; else as text.
fn ident(a: &str, b: &str) -> Ordering {
    let split = |s: &'_ str| {
        let at = s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        (s[..at].to_string(), s[at..].parse::<u64>().ok())
    };
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => match (split(a), split(b)) {
            ((p, Some(x)), (q, Some(y))) if p == q => x.cmp(&y),
            _ => a.cmp(b),
        },
    }
}

/// Two versions (as `version` gives them) in release order: the numeric parts (missing ones count as 0, `+build`
/// ignored), then a pre-release before its release, and pre-releases part by part.
fn order(a: &str, b: &str) -> Ordering {
    fn split(s: &str) -> (Vec<u64>, Option<Vec<&str>>) {
        let s = s.split_once('+').map_or(s, |(v, _)| v);
        let (core, pre) = s.split_once('-').map_or((s, None), |(c, p)| (c, Some(p.split('.').collect())));
        (core.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect(), pre)
    }
    let ((mut x, px), (mut y, py)) = (split(a), split(b));
    let n = x.len().max(y.len());
    x.resize(n, 0);
    y.resize(n, 0);
    x.cmp(&y).then_with(|| match (&px, &py) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(p), Some(q)) => {
            p.iter().zip(q).map(|(i, j)| ident(i, j)).find(|o| o.is_ne()).unwrap_or(p.len().cmp(&q.len()))
        }
    })
}

/// Whether `tag` names a version newer than `running`. Either one not a version: false.
pub fn newer(tag: &str, running: &str) -> bool {
    match (version(tag), version(running)) {
        (Some(a), Some(b)) => order(a, b) == Ordering::Greater,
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

/// `text` in at most `max` characters: whole, or cut at the last space that leaves room for "...", or mid-word when
/// it has no space there.
fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let head: String = text.chars().take(max.saturating_sub(3)).collect();
    let at = head.rfind(' ').filter(|&i| i > 0).unwrap_or(head.len());
    format!("{}...", head[..at].trim_end())
}

/// A release's title: its name without control characters, at most `TITLE_MAX` characters; the tag when it has none.
fn title(name: Option<&str>, tag: &str) -> String {
    let t: String = name.unwrap_or("").chars().filter(|c| !c.is_control()).collect();
    let t = t.trim();
    if t.is_empty() { tag.to_string() } else { cut(t, TITLE_MAX) }
}

/// The Update window's line for a found release, "thor-0.4.0 to thor-0.4.1: its title": one line, the title cut at a
/// word when the whole is longer than `ROW_MAX` characters (left out when even a short one does not fit).
pub fn row(running: &str, tag: &str, title: &str) -> String {
    let head = format!("{running} to {tag}");
    let room = ROW_MAX.saturating_sub(head.chars().count() + 2);
    if title == tag || room < 8 { head } else { format!("{head}: {}", cut(title, room)) }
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
        let is_pre = r["prerelease"].as_bool().unwrap_or(false) || prerelease(tag);
        if is_pre && !pre {
            continue;
        }
        if newer(tag, running) && best.as_ref().is_none_or(|b| newer(tag, &b.tag)) {
            best = Some(Found { tag: tag.to_string(), title: title(r["name"].as_str(), tag), pre: is_pre });
        }
    }
    best
}

/// Whether a request is due at `now` (Unix seconds), `last` being the last request and `fails` the failed ones since
/// an answer: never with a clock before 1970; at once when none was made or the clock went back; a day after an
/// answer; an hour after each of the first `RETRIES` failures, then a day.
pub fn due(last: u64, fails: u8, now: u64) -> bool {
    if now == 0 {
        return false;
    }
    let wait = if (1..=RETRIES).contains(&fails) { HOUR } else { DAY };
    last == 0 || now < last || now - last >= wait
}

/// The release a saved check found, while it is still one to offer: newer than the running build, and a pre-release
/// (as it was flagged when found, or by its version) only where those are wanted.
pub fn kept(f: &Found, running: &str, pre: bool) -> Option<Found> {
    (f.tag.starts_with("thor-") && newer(&f.tag, running) && (pre || !(f.pre || prerelease(&f.tag)))).then(|| Found {
        tag: f.tag.clone(),
        title: title(Some(&f.title), &f.tag),
        pre: f.pre || prerelease(&f.tag),
    })
}

/// Whether the saved check knows a release to offer this build (the launcher's badge; asks nothing).
pub fn known(cfg: &crate::config::Config, running: &str) -> bool {
    let found = Found { tag: cfg.thor_update_tag.clone(), title: String::new(), pre: cfg.thor_update_tag_pre };
    cfg.thor_update_check
        && running_thor(running).is_some_and(|running| kept(&found, running, cfg.thor_update_prerelease).is_some())
}

/// The Update window's row for a found release: Update opens `url`, the release page.
pub fn release(f: &Found) -> updater::Release {
    updater::Release {
        tag: f.tag.clone(),
        url: page_url(&f.tag),
        size: 0,
        sig_url: None,
        page: Some(f.title.clone()),
        #[cfg(any(target_os = "android", test))]
        notes: String::new(),
        #[cfg(any(target_os = "android", test))]
        digest: String::new(),
    }
}

/// The config's part of the check (`thor_update_*`), as `Check::step` reads and writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    /// The config was read (or is a new one). False: nothing here is used or changed.
    pub loaded_ok: bool,
    /// "Update check" and "Test builds".
    pub check: bool,
    pub pre: bool,
    /// The last request (Unix seconds; 0 none) and the failed ones since an answer.
    pub last: u64,
    pub fails: u8,
    /// The release the last answer found (empty tag: none).
    pub found: Option<Found>,
}

/// A request to make: its generation (only the newest one's answer counts) and whether pre-releases are wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub generation: u64,
    pub pre: bool,
}

/// The check between frames (nothing of it is saved).
#[derive(Debug, Default)]
pub struct Check {
    /// The newest request's number. Turning the check off moves it on, so an answer still on its way is dropped.
    generation: u64,
    /// The saved release was looked at, with Test builds as it then was.
    started: Option<bool>,
    /// Test builds was switched: ask again (a minute after the last request at the soonest).
    again: bool,
    /// When the title screen was first seen this run (Unix seconds).
    ready_at: Option<u64>,
    /// A request's answer (its generation; None: it failed) for the game thread.
    answer: Option<(u64, Option<Option<Found>>)>,
    /// The release on offer.
    pub offer: Option<Found>,
}

impl Check {
    /// A request's answer from its thread: kept only when it is the newest request's.
    pub fn answered(&mut self, generation: u64, found: Option<Option<Found>>) {
        if generation == self.generation {
            self.answer = Some((generation, found));
        }
    }

    /// Nothing asked, on its way or on offer.
    fn stop(&mut self) {
        self.generation += 1;
        (self.started, self.again, self.answer, self.offer) = (None, false, None, None);
    }

    /// One frame. `running`: the running build's version when it is a vana-thor release. `ready`: the title screen
    /// has drawn (no first-start window). Returns the request to start, and whether `s` changed and is to be saved.
    pub fn step(&mut self, s: &mut Saved, running: Option<&str>, ready: bool, now: u64) -> (Option<Ask>, bool) {
        // A config that could not be read is not ours to judge or to write: its switch may be off.
        let Some(running) = running.filter(|_| s.loaded_ok && s.check) else {
            self.stop();
            return (None, false);
        };
        let mut save = false;
        if self.started != Some(s.pre) {
            self.again = self.started.is_some();
            self.started = Some(s.pre);
            self.offer = s.found.as_ref().and_then(|f| kept(f, running, s.pre));
            // Installed since, or pre-releases no longer wanted.
            if self.offer.is_none() && s.found.take().is_some() {
                save = true;
            }
        }
        if let Some((generation, answer)) = self.answer.take()
            && generation == self.generation
        {
            match answer {
                // Judged again here: the settings may have changed while the request was out.
                Some(found) => {
                    s.fails = 0;
                    s.found = found.and_then(|f| kept(&f, running, s.pre));
                    self.offer = s.found.clone();
                }
                None => s.fails = s.fails.saturating_add(1),
            }
            save = true;
        }
        if !ready || now == 0 {
            return (None, save);
        }
        let since = now.saturating_sub(*self.ready_at.get_or_insert(now));
        let want = if self.again { now < s.last || now - s.last >= MINUTE } else { due(s.last, s.fails, now) };
        if !want || (s.last == 0 && since < FIRST_WAIT) {
            return (None, save);
        }
        self.again = false;
        self.generation += 1;
        // Stamped before the request, so a run that ends meanwhile does not ask again at once.
        s.last = now;
        (Some(Ask { generation: self.generation, pre: s.pre }), true)
    }
}

/// One check: GitHub's answer, read with `pick`. An answer that is not a list of releases is an error, so it
/// cannot pass for "nothing newer".
#[cfg(target_os = "android")]
fn fetch(running: &str, pre: bool) -> anyhow::Result<Option<Found>> {
    use anyhow::Context;
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=30");
    // The client's own user agent (updater.rs), with a time limit of its own.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent(concat!("vana-client/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let text = agent
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .with_context(|| url.clone())?
        .body_mut()
        .with_config()
        .limit(ANSWER_MAX)
        .read_to_string()?;
    let v: serde_json::Value = serde_json::from_str(&text)?;
    anyhow::ensure!(v.is_array(), "not a release list");
    Ok(pick(&v, running, pre))
}

#[cfg(target_os = "android")]
static CHECK: std::sync::Mutex<Option<Check>> = std::sync::Mutex::new(None);

#[cfg(target_os = "android")]
fn saved(cfg: &crate::config::Config) -> Saved {
    Saved {
        loaded_ok: cfg.loaded_ok,
        check: cfg.thor_update_check,
        pre: cfg.thor_update_prerelease,
        last: cfg.thor_update_last,
        fails: cfg.thor_update_fails,
        found: (!cfg.thor_update_tag.is_empty()).then(|| Found {
            tag: cfg.thor_update_tag.clone(),
            title: cfg.thor_update_title.clone(),
            pre: cfg.thor_update_tag_pre,
        }),
    }
}

/// Every frame, on the game thread (App::thor_after_frame): `Check::step`, the request it asks for on a thread of
/// its own, the config saved when the step changed it, and the Update window's vana-thor row kept at the release on
/// offer. Never waits for the network. `ready`: the title screen has drawn.
#[cfg(target_os = "android")]
pub fn tick(cfg: &mut crate::config::Config, status: Option<&updater::Shared>, ready: bool) {
    use crate::lock::Locked;
    // The APK's version name, asked once (a JNI call).
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let running = running_thor(NAME.get_or_init(updater::running_client_version));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut guard = CHECK.lock().unwrap_or_else(|e| e.into_inner());
    let check = guard.get_or_insert_with(Check::default);
    let before = saved(cfg);
    let mut s = before.clone();
    let (ask, save) = check.step(&mut s, running, ready, now);
    // `step` leaves an unread config's values alone, so nothing is written to it here either.
    if s != before {
        cfg.thor_update_last = s.last;
        cfg.thor_update_fails = s.fails;
        let found = s.found.as_ref();
        cfg.thor_update_tag = found.map_or_else(String::new, |f| f.tag.clone());
        cfg.thor_update_title = found.map_or_else(String::new, |f| f.title.clone());
        cfg.thor_update_tag_pre = found.is_some_and(|f| f.pre);
    }
    if save
        && cfg.loaded_ok
        && let Err(e) = cfg.save()
    {
        log::warn!("saving the config: {e:#}");
    }
    if let (Some(ask), Some(running)) = (ask, running) {
        let running = running.to_string();
        std::thread::spawn(move || {
            let found = match fetch(&running, ask.pre) {
                Ok(found) => {
                    log::info!("vana-thor update check: {}", found.as_ref().map_or("up to date", |f| f.tag.as_str()));
                    Some(found)
                }
                // Offline, rate limited or not a release list: tried again later (`due`).
                Err(e) => {
                    log::warn!("vana-thor update check failed: {e:#}");
                    None
                }
            };
            if let Some(check) = CHECK.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                check.answered(ask.generation, found);
            }
        });
    }
    let Some(status) = status else { return };
    let mut status = status.locked();
    match (&check.offer, &status.client) {
        // The start-up check's thread still has the row; it is set once that has answered.
        (_, updater::Client::Checking) => {}
        (Some(f), updater::Client::Available(r)) if r.tag == f.tag && r.page.is_some() => {}
        (Some(f), _) => status.client = updater::Client::Available(release(f)),
        (None, updater::Client::Available(r)) if r.page.is_some() => status.client = updater::Client::Current,
        (None, _) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn found(tag: &str, pre: bool) -> Found {
        Found { tag: tag.into(), title: format!("vana-thor {}", version(tag).unwrap_or(tag)), pre }
    }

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
        // Missing parts count as 0; a build part is not compared.
        assert!(!newer("thor-0.4", "thor-0.4.0"));
        assert!(newer("thor-0.4.1", "thor-0.4"));
        assert!(!newer("0.4.0+b2", "0.4.0+b1"));
        // Garbage on either side is never newer.
        for bad in ["", "garbage", "thor-", "thor-x.y.z", "0.4.0 beta", "../0.5.0", "android-v9.9.9"] {
            assert!(!newer(bad, "0.3.10"), "{bad:?}");
            assert!(!newer("0.4.0", bad), "{bad:?}");
        }
    }

    /// `rc10` comes after `rc2` and `rc9`: the number after the same letters counts as a number.
    #[test]
    fn candidates_order_by_number() {
        assert!(newer("0.4.0-rc10", "0.4.0-rc2"));
        assert!(newer("thor-0.4.0-rc10", "thor-0.4.0-rc9"));
        assert!(!newer("0.4.0-rc9", "0.4.0-rc10"));
        assert!(!newer("0.4.0-rc10", "0.4.0-rc10"));
        // Dotted numbers were already numbers.
        assert!(newer("0.4.0-rc.10", "0.4.0-rc.2"));
        // Other letters in front: as text (beta before rc), and a bare word against a numbered one too.
        assert!(newer("0.4.0-rc1", "0.4.0-beta10"));
        assert!(newer("0.4.0-rc1", "0.4.0-rc"));
        // The release is still above every candidate.
        assert!(newer("0.4.0", "0.4.0-rc10"));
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
        let f = pick(&list(), "0.3.10", false).unwrap();
        assert_eq!((f.tag.as_str(), f.title.as_str(), f.pre), ("thor-0.4.1", "vana-thor 0.4.1", false));
        assert_eq!(pick(&list(), "0.4.0", false).unwrap().tag, "thor-0.4.1");
        // Up to date: the pre-releases and the draft above it are not offered.
        assert_eq!(pick(&list(), "0.4.1", false), None);
        assert_eq!(pick(&list(), "0.5.0", true), None);
    }

    #[test]
    fn prereleases_only_when_wanted() {
        // With Test builds on: GitHub's flag and the version's own suffix both count, and are remembered.
        let f = pick(&list(), "0.4.1", true).unwrap();
        assert_eq!((f.tag.as_str(), f.pre), ("thor-0.5.0-rc1", true));
        let flagged = json!([{ "tag_name": "thor-0.4.2", "name": "flagged test build", "prerelease": true }]);
        assert_eq!(pick(&flagged, "0.4.1", true).unwrap().pre, true);
        assert_eq!(pick(&flagged, "0.4.1", false), None);
        // A running test build is offered them only by the setting, not by its own name.
        assert_eq!(pick(&list(), "0.4.1-rc1", false).unwrap().tag, "thor-0.4.1");
        assert_eq!(pick(&list(), "0.5.0-rc0", false), None);
        // A full release tagged like a pre-release is one.
        let odd = json!([{ "tag_name": "thor-0.4.5-rc1", "name": "x", "prerelease": false }]);
        assert_eq!(pick(&odd, "0.4.0", false), None);
        assert_eq!(pick(&odd, "0.4.0", true).unwrap().pre, true);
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
        // A long title is cut at a word; control characters go.
        let name = "vana-thor 0.4.3 with a very long release title that goes on and on past the end of any line";
        let v = json!([{ "tag_name": "thor-0.4.3", "name": name }]);
        let long = pick(&v, "0.4.0", false).unwrap().title;
        assert!(long.chars().count() <= TITLE_MAX && long.ends_with("..."), "{long}");
        assert!(name.starts_with(long.trim_end_matches("...")) && !long.contains(" ..."), "{long}");
        assert!(name[long.len() - 3..].starts_with(' '), "cut inside a word: {long}");
        // One word with no space to cut at: cut mid-word, never over the limit (counted in characters).
        let v = json!([{ "tag_name": "thor-0.4.3", "name": "é".repeat(200) }]);
        assert_eq!(pick(&v, "0.4.0", false).unwrap().title.chars().count(), TITLE_MAX);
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

    /// The Update window's line is one line: a long title is cut at a word, and the tag is not said twice.
    #[test]
    fn the_row_fits_one_line() {
        assert_eq!(row("thor-0.4.0", "thor-0.4.1", "vana-thor 0.4.1"), "thor-0.4.0 to thor-0.4.1: vana-thor 0.4.1");
        let long = row("thor-0.3.10", "thor-0.4.1", "vana-thor 0.4.1: companion fixes and a much longer title");
        assert!(long.chars().count() <= ROW_MAX, "{long}");
        assert_eq!(long, "thor-0.3.10 to thor-0.4.1: vana-thor 0.4.1:...");
        let long = row("thor-0.4.0", "thor-0.4.1", "Companion fixes for the map and the keyboard");
        assert_eq!(long, "thor-0.4.0 to thor-0.4.1: Companion fixes...");
        assert_eq!(row("thor-0.4.0", "thor-0.4.1", "thor-0.4.1"), "thor-0.4.0 to thor-0.4.1");
        // Long version names leave no room for a title.
        let tight = row("thor-0.4.0-rc.10+build5", "thor-0.4.1-rc.11+build7", "A title");
        assert_eq!(tight, "thor-0.4.0-rc.10+build5 to thor-0.4.1-rc.11+build7");
    }

    /// A found release is the Update window's third row: offered (the title screen's Update button), named with
    /// its title, and On by default.
    #[test]
    fn the_update_window_offers_the_release() {
        let status: updater::Shared = std::sync::Arc::new(std::sync::Mutex::new(updater::Status {
            game: updater::Game::Current,
            viewer: None,
            client: updater::Client::Available(release(&found("thor-0.4.1", false))),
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
    fn when_a_request_is_due() {
        let now = 1_800_000_000;
        // Never asked; a day after an answer; not before.
        assert!(due(0, 0, now));
        assert!(!due(now, 0, now));
        assert!(!due(now - DAY + 1, 0, now));
        assert!(due(now - DAY, 0, now));
        // A clock set back does not stop the checks for ever.
        assert!(due(now + 5, 0, now));
        // A clock before 1970 reads as 0: nothing is asked, whatever is saved.
        assert!(!due(0, 0, 0) && !due(now, 0, 0) && !due(0, 2, 0));
        // A failed check is tried again an hour later, three times; then the next day.
        for fails in 1..=RETRIES {
            assert!(!due(now - HOUR + 1, fails, now) && due(now - HOUR, fails, now), "{fails}");
        }
        assert!(!due(now - HOUR, RETRIES + 1, now) && due(now - DAY, RETRIES + 1, now));
        assert!(!due(now - HOUR, u8::MAX, now));
    }

    #[test]
    fn the_launcher_badge_follows_the_saved_check() {
        let mut cfg = crate::config::Config { thor_update_tag: "thor-0.4.1".into(), ..Default::default() };
        assert!(known(&cfg, "thor-0.4.0") && !known(&cfg, "thor-0.4.1") && !known(&cfg, "1.0.17"));
        cfg.thor_update_tag_pre = true;
        assert!(!known(&cfg, "thor-0.4.0"));
        cfg.thor_update_prerelease = true;
        assert!(known(&cfg, "thor-0.4.0"));
        cfg.thor_update_check = false;
        assert!(!known(&cfg, "thor-0.4.0"));
        assert!(!known(&crate::config::Config::default(), "thor-0.4.0"));
    }

    #[test]
    fn a_saved_release_is_kept_while_it_is_newer() {
        assert_eq!(kept(&found("thor-0.4.1", false), "0.4.0", false).unwrap().tag, "thor-0.4.1");
        // Installed since.
        assert_eq!(kept(&found("thor-0.4.1", false), "0.4.1", false), None);
        // A pre-release found while those were wanted: by its version, or by GitHub's flag on a plain tag.
        assert_eq!(kept(&found("thor-0.5.0-rc1", false), "0.4.1", false), None);
        assert_eq!(kept(&found("thor-0.4.2", true), "0.4.1", false), None);
        assert_eq!(kept(&found("thor-0.4.2", true), "0.4.1", true), Some(found("thor-0.4.2", true)));
        assert!(kept(&found("thor-0.5.0-rc1", false), "0.4.1", true).unwrap().pre);
        // A hand-edited value.
        assert_eq!(kept(&found("0.9.0", false), "0.4.0", true), None);
        assert_eq!(kept(&found("thor-9/../x", false), "0.4.0", true), None);
    }

    const NOW: u64 = 1_800_000_000;
    const RUNNING: Option<&str> = Some("0.4.0");

    fn on() -> Saved {
        Saved { loaded_ok: true, check: true, last: NOW - DAY, ..Saved::default() }
    }

    /// A config that could not be read: nothing is asked, nothing is written (not even the day's stamp, which
    /// would make the pause save the defaults over the real file), nothing is offered.
    #[test]
    fn an_unread_config_is_left_alone() {
        let mut c = Check::default();
        let unread =
            Saved { loaded_ok: false, check: true, found: Some(found("thor-0.4.1", false)), ..Saved::default() };
        let mut s = unread.clone();
        for t in [NOW, NOW + FIRST_WAIT, NOW + DAY, NOW + 2 * DAY] {
            assert_eq!(c.step(&mut s, RUNNING, true, t), (None, false));
            assert_eq!(s, unread);
            assert_eq!(c.offer, None);
        }
        // An answer that somehow arrives changes nothing either.
        c.answered(c.generation, Some(Some(found("thor-0.4.2", false))));
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + 3 * DAY), (None, false));
        assert_eq!((s, c.offer.clone()), (unread, None));
    }

    /// A fresh install: nothing before the title screen, nothing in the first minutes after it, then the first
    /// request.
    #[test]
    fn a_first_start_waits_for_the_title_and_five_minutes() {
        let mut c = Check::default();
        let mut s = Saved { loaded_ok: true, check: true, ..Saved::default() };
        let fresh = s.clone();
        // The first-start window is up, however long.
        for t in [NOW, NOW + FIRST_WAIT, NOW + HOUR] {
            assert_eq!(c.step(&mut s, RUNNING, false, t), (None, false));
        }
        // The title screen: the wait starts there.
        let title = NOW + HOUR + 10;
        assert_eq!(c.step(&mut s, RUNNING, true, title), (None, false));
        assert_eq!(c.step(&mut s, RUNNING, true, title + FIRST_WAIT - 1), (None, false));
        assert_eq!(s, fresh);
        // Turned off in that time: never asked.
        let mut off = Check::default();
        let mut so = fresh.clone();
        assert_eq!(off.step(&mut so, RUNNING, true, title), (None, false));
        so.check = false;
        assert_eq!(off.step(&mut so, RUNNING, true, title + DAY), (None, false));
        assert_eq!(so.last, 0);
        // Left on: asked once, stamped and saved.
        let (ask, save) = c.step(&mut s, RUNNING, true, title + FIRST_WAIT);
        assert_eq!((ask, save, s.last), (Some(Ask { generation: 1, pre: false }), true, title + FIRST_WAIT));
        assert_eq!(c.step(&mut s, RUNNING, true, title + FIRST_WAIT + 1), (None, false));
        // A config that has checked before does not wait at the title, only for it.
        let (mut c, mut s) = (Check::default(), on());
        assert_eq!(c.step(&mut s, RUNNING, false, NOW), (None, false));
        assert!(c.step(&mut s, RUNNING, true, NOW).0.is_some());
        // A build that is not a vana-thor release never asks.
        let (mut c, mut s) = (Check::default(), on());
        assert_eq!(c.step(&mut s, None, true, NOW), (None, false));
    }

    /// The answer is saved and offered; the next request is a day later.
    #[test]
    fn an_answer_is_saved_and_offered() {
        let (mut c, mut s) = (Check::default(), on());
        let ask = c.step(&mut s, RUNNING, true, NOW).0.unwrap();
        c.answered(ask.generation, Some(Some(found("thor-0.4.1", false))));
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + 2), (None, true));
        assert_eq!((s.found.clone(), c.offer.clone(), s.fails), (Some(found("thor-0.4.1", false)), s.found.clone(), 0));
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + DAY - 1), (None, false));
        let again = c.step(&mut s, RUNNING, true, NOW + DAY).0.unwrap();
        // Nothing newer any more: the offer goes.
        c.answered(again.generation, Some(None));
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + DAY + 2), (None, true));
        assert_eq!((s.found.clone(), c.offer.clone()), (None, None));
        // The next run starts from what was saved: offered at once, before the title and without asking.
        let mut s = Saved { found: Some(found("thor-0.4.1", false)), last: NOW, ..on() };
        let mut c = Check::default();
        assert_eq!(c.step(&mut s, RUNNING, false, NOW + 60), (None, false));
        assert_eq!(c.offer, Some(found("thor-0.4.1", false)));
        // Installed since: the saved release goes, and that is saved.
        let mut c = Check::default();
        assert_eq!(c.step(&mut s, Some("0.4.1"), false, NOW + 60), (None, true));
        assert_eq!((s.found.clone(), c.offer.clone()), (None, None));
    }

    /// A failed check does not use up the day: an hour later it is tried again, three times, then the next day.
    #[test]
    fn a_failed_check_is_tried_again_later() {
        let (mut c, mut s) = (Check::default(), on());
        s.found = Some(found("thor-0.4.1", false));
        let mut t = NOW;
        for n in 1..=RETRIES + 1 {
            let ask = c.step(&mut s, RUNNING, true, t).0.expect("asked");
            c.answered(ask.generation, None);
            assert_eq!(c.step(&mut s, RUNNING, true, t + 15), (None, true));
            // The saved release stays on offer through a failure.
            assert_eq!((s.fails, c.offer.is_some()), (n, true));
            let wait = if n <= RETRIES { HOUR } else { DAY };
            assert_eq!(c.step(&mut s, RUNNING, true, t + wait - 1), (None, false), "retry {n}");
            t += wait;
        }
        // An answer clears the count.
        let ask = c.step(&mut s, RUNNING, true, t).0.unwrap();
        c.answered(ask.generation, Some(None));
        c.step(&mut s, RUNNING, true, t + 1);
        assert_eq!((s.fails, s.found.clone()), (0, None));
        // A clock before 1970 asks nothing.
        let (mut c, mut s) = (Check::default(), on());
        assert_eq!(c.step(&mut s, RUNNING, true, 0), (None, false));
    }

    /// Only the newest request's answer counts, and turning the check off drops one still on its way.
    #[test]
    fn the_latest_request_wins() {
        let (mut c, mut s) = (Check::default(), on());
        let first = c.step(&mut s, RUNNING, true, NOW).0.unwrap();
        // Test builds on while the first is out: a second request, a minute after the first at the soonest.
        s.pre = true;
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + 5), (None, false));
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + MINUTE - 1), (None, false));
        let second = c.step(&mut s, RUNNING, true, NOW + MINUTE).0.unwrap();
        assert_eq!((second.pre, second.generation > first.generation), (true, true));
        // The second answers first, then the stale first: the stale one is dropped either way round.
        c.answered(second.generation, Some(Some(found("thor-0.5.0-rc1", true))));
        c.answered(first.generation, Some(None));
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + MINUTE + 3), (None, true));
        assert_eq!(c.offer, Some(found("thor-0.5.0-rc1", true)));
        c.answered(first.generation, Some(Some(found("thor-0.4.1", false))));
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + MINUTE + 4), (None, false));
        assert_eq!(s.found, Some(found("thor-0.5.0-rc1", true)));
        // Switched back and forth quickly: one request a minute at most.
        s.pre = false;
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + MINUTE + 10), (None, true));
        s.pre = true;
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + MINUTE + 20), (None, false));
        assert!(c.step(&mut s, RUNNING, true, NOW + 2 * MINUTE).0.is_some());
        // Off with a request out: its answer is dropped, also when the check is turned on again.
        let (mut c, mut s) = (Check::default(), on());
        let out = c.step(&mut s, RUNNING, true, NOW).0.unwrap();
        s.check = false;
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + 1), (None, false));
        c.answered(out.generation, Some(Some(found("thor-0.4.1", false))));
        s.check = true;
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + 2), (None, false));
        assert_eq!((c.offer.clone(), s.found.clone()), (None, None));
    }

    /// Test builds off withdraws a pre-release offer at once, also one GitHub flagged on a plain tag and also
    /// offline; a running test build's own name does not bring them back.
    #[test]
    fn test_builds_off_withdraws_a_prerelease() {
        let mut s = Saved { pre: true, found: Some(found("thor-0.4.2", true)), last: NOW, ..on() };
        let mut c = Check::default();
        c.step(&mut s, RUNNING, true, NOW + 10);
        assert_eq!(c.offer, Some(found("thor-0.4.2", true)));
        s.pre = false;
        // No answer needed (the re-check may fail or wait its minute): gone and saved as gone.
        assert_eq!(c.step(&mut s, RUNNING, true, NOW + 20), (None, true));
        assert_eq!((c.offer.clone(), s.found.clone()), (None, None));
        // An answer from the request made with Test builds on arrives late: still not offered.
        let mut s = Saved { pre: true, ..on() };
        let mut c = Check::default();
        let ask = c.step(&mut s, RUNNING, true, NOW).0.unwrap();
        s.pre = false;
        c.step(&mut s, RUNNING, true, NOW + 1);
        c.answered(ask.generation, Some(Some(found("thor-0.4.2", true))));
        c.step(&mut s, RUNNING, true, NOW + 2);
        assert_eq!((c.offer.clone(), s.found.clone()), (None, None));
        // Running a release candidate with Test builds off: the saved pre-release is not offered.
        let mut s = Saved { found: Some(found("thor-0.5.0-rc2", true)), last: NOW, ..on() };
        let mut c = Check::default();
        c.step(&mut s, Some("0.5.0-rc1"), true, NOW + 10);
        assert_eq!(c.offer, None);
    }
}
