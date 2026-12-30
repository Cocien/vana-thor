//! The launcher's App update page: vana-thor's own releases (client/thor_update.rs) and one private, verified APK.
use super::{Release, release_from_json};
use crate::client::thor_update;
use crate::lock::Locked;
use anyhow::{Context, Result, ensure};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(super) fn notes(body: &str) -> String {
    // The first release section is for players. Leave links and installation instructions on GitHub.
    let mut lines = Vec::new();
    for line in body.lines().map(str::trim) {
        if line.is_empty() || line.contains("](") {
            continue;
        }
        if line.starts_with('#') {
            if !lines.is_empty() {
                break;
            }
            continue;
        }
        let line = line.trim_start_matches("- ").trim_start_matches("* ").replace(['`', '*'], "");
        lines.push(line);
    }
    lines.join("\n\n").chars().take(1800).collect()
}

/// The release's APK, as release notes and the README name it: `vana-thor-0.4.1.apk` in `thor-0.4.1`.
fn file_name(tag: &str) -> String {
    format!("vana-{tag}.apk")
}

/// vana-thor's newest release above `running` (client/thor_update.rs picks it: `thor-` tags only), with its APK.
/// An answer that is no release list, or a release without a checkable APK, is an error.
fn select(list: &serde_json::Value, running: &str, pre: bool) -> Result<Option<Release>> {
    let rows = list.as_array().context("Missing release list")?;
    let Some(found) = thor_update::pick(list, running, pre) else { return Ok(None) };
    let file = file_name(&found.tag);
    let r = rows
        .iter()
        .find(|row| row["tag_name"].as_str() == Some(&found.tag) && row["draft"] != true)
        .and_then(|row| release_from_json(row, &file))
        .context("No published Android APK")?;
    ensure!(
        r.url == format!("https://github.com/{}/releases/download/{}/{file}", thor_update::REPO, r.tag),
        "Unexpected APK source"
    );
    ensure!((1..=512 * 1024 * 1024).contains(&r.size), "Invalid APK size");
    ensure!(
        r.digest.strip_prefix("sha256:").is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())),
        "Missing APK digest"
    );
    Ok(Some(r))
}

fn http(timeout: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(concat!("vana-client/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(timeout)))
        .timeout_connect(Some(Duration::from_secs(12)))
        .timeout_recv_body(Some(Duration::from_secs(30)))
        .build()
        .into()
}

/// A newer vana-thor release; None when there is none, or when this is no vana-thor release build. `pre`: test builds
/// too.
pub(in crate::client) fn check(manual: bool, pre: bool) -> Result<Option<Release>> {
    type Last = (Instant, bool, Option<Release>);
    static LAST: Mutex<Option<Last>> = Mutex::new(None);
    let name = super::running_client_version();
    let Some(running) = thor_update::running_thor(&name) else { return Ok(None) };
    // Only background workers acquire this lock, never the UI.
    let mut last = LAST.locked();
    if !manual
        && let Some((at, with_pre, release)) = &*last
        && *with_pre == pre
        && at.elapsed() < Duration::from_secs(1800)
    {
        return Ok(release.clone());
    }
    let url = format!("https://api.github.com/repos/{}/releases?per_page=30", thor_update::REPO);
    let body =
        http(20).get(&url).header("Accept", "application/vnd.github+json").call()?.body_mut().read_to_string()?;
    let release = select(&serde_json::from_str(&body)?, running, pre)?;
    *last = Some((Instant::now(), pre, release.clone()));
    Ok(release)
}

pub(in crate::client) fn verified(path: &Path, r: &Release) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else { return false };
    if file.metadata().map(|m| m.len()).ok() != Some(r.size) {
        return false;
    }
    let mut sha = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = [0u8; 32 * 1024];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => sha.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    format!("sha256:{}", hex::encode(sha.finish())).eq_ignore_ascii_case(&r.digest)
}

/// Whether the file at `path` may be installed over `running`: the release's own bytes, a newer release (never a final
/// back to its test build), and `matches`: our package, our signing certificate, not an older version code, and the
/// version name the tag names.
fn acceptable(path: &Path, r: &Release, running: &str, matches: impl FnOnce(&Path) -> Result<bool>) -> Result<()> {
    ensure!(verified(path, r), "APK verification failed");
    ensure!(thor_update::newer(&r.tag, running), "Update is no longer newer");
    ensure!(matches(path)?, "Incompatible APK");
    Ok(())
}

/// The release tag of the APK at `dest`, in a file beside it.
#[cfg(any(target_os = "android", test))]
fn tag_file(dest: &Path) -> std::path::PathBuf {
    dest.with_extension("tag")
}

/// Deletes a downloaded APK that is no newer than the running client: it was installed, or never will be.
#[cfg(any(target_os = "android", test))]
fn tidy(dest: &Path, running: &str) {
    let tag = std::fs::read_to_string(tag_file(dest)).unwrap_or_default();
    if !thor_update::newer(&tag, running) {
        for file in [dest.to_owned(), tag_file(dest), dest.with_extension("part.apk")] {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// At the start of the client, before a check or download can run.
#[cfg(target_os = "android")]
pub(in crate::client) fn tidy_installed() {
    match crate::android_fs::update_apk_path() {
        Ok(dest) => {
            tidy(&dest, &super::running_client_version());
            // Where earlier builds kept it.
            if let (Some(cache), Some(name)) = (dest.parent().and_then(Path::parent), dest.file_name()) {
                let _ = std::fs::remove_file(cache.join(name));
            }
        }
        Err(e) => log::warn!("update cache: {e:#}"),
    }
}

/// Hands the downloaded APK to Android's installer, checked again first: it may have waited there for days. A file that
/// fails is deleted.
#[cfg(target_os = "android")]
pub(in crate::client) fn install(path: &Path, r: &Release) -> Result<()> {
    let checked =
        acceptable(path, r, &super::running_client_version(), |p| crate::android_fs::matches_update(p, &r.tag));
    if checked.is_err() {
        let _ = std::fs::remove_file(path);
    }
    checked?;
    crate::android_fs::install_apk(path)
}

/// Downloads into a file beside `dest`, which takes its name only when `accept` is happy with it.
fn stage(
    mut reader: impl Read,
    dest: &Path,
    r: &Release,
    progress: impl Fn(u64, u64) -> bool,
    accept: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let part = dest.with_extension("part.apk");
    let result = (|| {
        let mut file = std::io::BufWriter::new(std::fs::File::create(&part)?);
        let mut buf = [0u8; 32 * 1024];
        let mut done = 0;
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            done += n as u64;
            ensure!(done <= r.size, "APK larger than expected");
            file.write_all(&buf[..n])?;
            ensure!(progress(done, r.size), "Download cancelled");
        }
        file.flush()?;
        drop(file);
        ensure!(done == r.size, "APK verification failed");
        accept(&part)?;
        std::fs::rename(&part, dest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(part);
    }
    result
}

#[cfg(target_os = "android")]
pub(in crate::client) fn obtain(r: &Release, progress: impl Fn(u64, u64) -> bool) -> Result<std::path::PathBuf> {
    static WRITER: Mutex<()> = Mutex::new(());
    let _writer = WRITER.locked();
    let running = super::running_client_version();
    ensure!(thor_update::newer(&r.tag, &running), "Update is no longer newer");
    let accept = |p: &Path| acceptable(p, r, &running, |p| crate::android_fs::matches_update(p, &r.tag));
    let dest = crate::android_fs::update_apk_path()?;
    ensure!(progress(0, r.size), "Download cancelled");
    if accept(&dest).is_err() {
        let _ = std::fs::remove_file(&dest);
        let reader = http(600).get(&r.url).call()?.into_body().into_reader();
        std::fs::write(tag_file(&dest), &r.tag)?;
        stage(reader, &dest, r, progress, accept)?;
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(tag: &str) -> serde_json::Value {
        let file = file_name(tag);
        json!({"tag_name":tag,"draft":false,"prerelease":false,
            "body":"**[Download](https://example.org)**\n### Changes\n- Faster setup\n### Installation\nOther notes",
            "assets":[{"name":file,"size":3,
            "browser_download_url":format!("https://github.com/Cocien/vana-thor/releases/download/{tag}/{file}"),
            "digest":"sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}]})
    }

    #[test]
    fn offers_only_newer_vana_thor_releases_from_our_repository() {
        let mut draft = row("thor-0.9.0");
        draft["draft"] = json!(true);
        let list = json!([row("android-v9.0.0"), draft, row("thor-0.5.0-rc1"), row("thor-0.4.1"), row("thor-0.4.0")]);
        let r = select(&list, "0.4.0", false).unwrap().unwrap();
        assert_eq!((r.tag.as_str(), r.notes.as_str()), ("thor-0.4.1", "Faster setup"));
        assert_eq!(select(&list, "0.4.0", true).unwrap().unwrap().tag, "thor-0.5.0-rc1");
        assert!(select(&list, "0.4.1", false).unwrap().is_none());
        // Upstream's APK, even inside a release of ours or under our tag in another repository.
        let upstream = "vana-client-android-aarch64.apk";
        let mut other = row("thor-0.4.1");
        other["assets"][0]["name"] = json!(upstream);
        assert!(select(&json!([other]), "0.4.0", false).is_err());
        let mut other = row("thor-0.4.1");
        other["assets"][0]["browser_download_url"] =
            json!("https://github.com/arusiasotto/vana-client/releases/download/thor-0.4.1/vana-thor-0.4.1.apk");
        assert!(select(&json!([other]), "0.4.0", false).is_err());
        let mut broken = row("thor-0.4.1");
        broken["assets"][0]["digest"] = json!(null);
        assert!(select(&json!([broken]), "0.4.0", false).is_err());
        assert!(select(&json!({"message":"rate limit"}), "0.4.0", false).is_err());
    }

    #[test]
    fn interrupted_or_incorrect_apk_never_replaces_the_verified_copy() {
        let dest = std::env::temp_dir().join(format!("vana-update-{}.apk", std::process::id()));
        let r = select(&json!([row("thor-0.4.1")]), "0.4.0", false).unwrap().unwrap();
        let accept = |p: &Path| acceptable(p, &r, "0.4.0", |_| Ok(true));
        stage(&b"abc"[..], &dest, &r, |_, _| true, accept).unwrap();
        for input in [b"bad".as_slice(), b"ab", b"abcd"] {
            assert!(stage(input, &dest, &r, |_, _| true, accept).is_err());
        }
        assert!(stage(&b"abc"[..], &dest, &r, |_, _| false, accept).is_err());
        assert_eq!(std::fs::read(&dest).unwrap(), b"abc");
        std::fs::remove_file(&dest).unwrap();
        // Another package or signer: the right bytes, and still never under the final name.
        let foreign = |p: &Path| acceptable(p, &r, "0.4.0", |_| Ok(false));
        assert!(stage(&b"abc"[..], &dest, &r, |_, _| true, foreign).is_err());
        assert!(!dest.exists() && !dest.with_extension("part.apk").exists());
    }

    #[test]
    fn a_downloaded_apk_goes_once_it_is_not_newer_than_the_client() {
        let dir = std::env::temp_dir().join(format!("vana-tidy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("vana-client-update.apk");
        for (tag, running, kept) in [
            (Some("thor-0.8.0"), "thor-0.7.3", true),
            (Some("thor-0.8.0"), "thor-0.8.0", false),
            (Some("thor-0.8.0-rc1"), "thor-0.8.0", false),
            (None, "thor-0.7.3", false),
        ] {
            std::fs::write(&dest, b"abc").unwrap();
            if let Some(tag) = tag {
                std::fs::write(tag_file(&dest), tag).unwrap();
            }
            tidy(&dest, running);
            assert_eq!((dest.exists(), tag_file(&dest).exists()), (kept, kept), "{tag:?} {running}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// What the Install button checks again: the bytes, the package and that the release is still newer. An rc and its
    /// final share a version code, so only this check keeps a final from going back to its rc.
    #[test]
    fn an_apk_is_checked_again_before_it_is_installed() {
        let path = std::env::temp_dir().join(format!("vana-install-{}.apk", std::process::id()));
        std::fs::write(&path, b"abc").unwrap();
        let of = |tag: &str| select(&json!([row(tag)]), "0.4.0", true).unwrap().unwrap();
        let ok = |tag: &str, running: &str| acceptable(&path, &of(tag), running, |_| Ok(true)).is_ok();
        assert!(ok("thor-0.8.0", "thor-0.8.0-rc1") && ok("thor-0.8.0-rc2", "thor-0.8.0-rc1"));
        assert!(!ok("thor-0.8.0-rc1", "thor-0.8.0") && !ok("thor-0.8.0-rc1", "thor-0.8.0-rc2"));
        assert!(!ok("thor-0.8.0", "thor-0.8.0") && !ok("thor-0.8.0", "thor-0.9.0"));
        std::fs::write(&path, b"abd").unwrap();
        assert!(!ok("thor-0.8.0", "thor-0.7.3"));
        std::fs::remove_file(path).unwrap();
    }
}
