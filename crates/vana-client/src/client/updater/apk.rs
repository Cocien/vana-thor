//! The launcher and title screen share one release lookup and one private, verified APK.
use super::{Release, newer_client, release_from_json};
use anyhow::{Context, Result, ensure};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const FILE: &str = "vana-client-android-aarch64.apk";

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

fn select(list: &serde_json::Value, repo: &str) -> Result<Release> {
    let mut best: Option<Release> = None;
    for row in list.as_array().context("Missing release list")? {
        if row["draft"] != false {
            continue;
        }
        let Some(tag) = row["tag_name"].as_str() else { continue };
        // The Android workflow publishes both release candidates and final builds.
        let Some(version) = tag.strip_prefix("android-v") else { continue };
        let core = match version.split_once('-') {
            None => version,
            Some((core, suffix))
                if suffix.strip_prefix("rc").and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| n > 0) =>
            {
                core
            }
            _ => continue,
        };
        if core.split('.').count() != 3 || core.split('.').any(|n| n.parse::<u32>().is_err()) {
            continue;
        }
        if let Some(release) = release_from_json(row, FILE)
            && best.as_ref().is_none_or(|b| newer_client(tag, &b.tag))
        {
            best = Some(release);
        }
    }
    let r = best.context("No published Android APK")?;
    ensure!(r.url == format!("https://github.com/{repo}/releases/download/{}/{FILE}", r.tag), "Unexpected APK source");
    ensure!((1..=512 * 1024 * 1024).contains(&r.size), "Invalid APK size");
    ensure!(
        r.digest.strip_prefix("sha256:").is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())),
        "Missing APK digest"
    );
    Ok(r)
}

fn http(timeout: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent("Vana-Client-Android")
        .timeout_global(Some(Duration::from_secs(timeout)))
        .timeout_connect(Some(Duration::from_secs(12)))
        .timeout_recv_body(Some(Duration::from_secs(30)))
        .build()
        .into()
}

pub(in crate::client) fn check(manual: bool) -> Result<Release> {
    static LAST: Mutex<Option<(Instant, Release)>> = Mutex::new(None);
    // Only background workers acquire this lock, never the UI.
    let mut last = LAST.lock().unwrap();
    if !manual
        && let Some((at, release)) = &*last
        && at.elapsed() < Duration::from_secs(1800)
    {
        return Ok(release.clone());
    }
    let repo = super::client_release_repo();
    let url = std::env::var("VANA_RELEASES_API")
        .unwrap_or_else(|_| format!("https://api.github.com/repos/{repo}/releases?per_page=30"));
    let body =
        http(20).get(&url).header("Accept", "application/vnd.github+json").call()?.body_mut().read_to_string()?;
    let release = select(&serde_json::from_str(&body)?, &repo)?;
    *last = Some((Instant::now(), release.clone()));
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

fn stage(mut reader: impl Read, dest: &Path, r: &Release, progress: impl Fn(u64, u64) -> bool) -> Result<()> {
    let part = dest.with_extension("apk.part");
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
        ensure!(done == r.size && verified(&part, r), "APK verification failed");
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
    let _writer = WRITER.lock().unwrap();
    ensure!(newer_client(&r.tag, &super::running_client_version()), "Update is no longer newer");
    let dest = crate::android_fs::update_apk_path()?;
    ensure!(progress(0, r.size), "Download cancelled");
    if !verified(&dest, r) {
        let reader = http(600).get(&r.url).call()?.into_body().into_reader();
        stage(reader, &dest, r, progress)?;
    }
    ensure!(crate::android_fs::matches_update(&dest, super::release_tag_version(&r.tag))?, "Incompatible APK");
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(build: u32) -> serde_json::Value {
        let tag = format!("android-v1.0.17-rc{build}");
        json!({"tag_name":tag,"draft":false,"prerelease":false,
            "body":"**[Download](https://example.org)**\n### Changes\n- Faster setup\n### Installation\nOther notes",
            "assets":[{"name":FILE,"size":3,"browser_download_url":format!("https://github.com/test/vana/releases/download/{tag}/{FILE}"),
            "digest":"sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}]})
    }

    #[test]
    fn offers_published_android_rcs_from_the_configured_repository() {
        let mut preview = row(100);
        preview["prerelease"] = json!(true);
        let mut draft = row(101);
        draft["draft"] = json!(true);
        let mut other = row(103);
        other["tag_name"] = json!("android-v1.0.18-other1");
        let r = select(&json!([preview, other, draft, row(99)]), "test/vana").unwrap();
        assert_eq!(r.tag, "android-v1.0.17-rc100");
        assert_eq!(r.notes, "Faster setup");
        assert!(select(&json!([row(100)]), "another/vana").is_err());
        let mut stable = row(100);
        stable["tag_name"] = json!("android-v1.0.17");
        stable["assets"][0]["browser_download_url"] =
            json!(format!("https://github.com/test/vana/releases/download/android-v1.0.17/{FILE}"));
        assert_eq!(select(&json!([row(101), stable]), "test/vana").unwrap().tag, "android-v1.0.17");
        let mut broken = row(101);
        broken["assets"][0]["digest"] = json!(null);
        assert!(select(&json!([broken]), "test/vana").is_err());
    }

    #[test]
    fn interrupted_or_incorrect_apk_never_replaces_the_verified_copy() {
        let dest = std::env::temp_dir().join(format!("vana-update-{}.apk", std::process::id()));
        let r = select(&json!([row(64)]), "test/vana").unwrap();
        stage(&b"abc"[..], &dest, &r, |_, _| true).unwrap();
        for input in [b"bad".as_slice(), b"ab", b"abcd"] {
            assert!(stage(input, &dest, &r, |_, _| true).is_err());
        }
        assert!(stage(&b"abc"[..], &dest, &r, |_, _| false).is_err());
        assert_eq!(std::fs::read(&dest).unwrap(), b"abc");
        assert!(!dest.with_extension("apk.part").exists());
        std::fs::remove_file(dest).unwrap();
    }
}
