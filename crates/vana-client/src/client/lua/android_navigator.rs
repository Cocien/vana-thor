//! The APK supplies the Lua files. The mod manager still owns the switch, grants and per-character data.
use crate::config::{Config, ModRef};
use crate::modpack;
use anyhow::Result;
use std::{collections::BTreeMap, fs, path::Path};

const ID: &str = "navigator";
const RECEIPT: &str = ".vana-bundle";
const FILES: &[(&str, &[u8])] = &[
    ("mod.toml", include_bytes!("../../../assets/navigator/mod.toml")),
    ("init.lua", include_bytes!("../../../assets/navigator/init.lua")),
    ("transit.lua", include_bytes!("../../../assets/navigator/transit.lua")),
    ("estimate.lua", include_bytes!("../../../assets/navigator/estimate.lua")),
    ("travel_data.lua", include_bytes!("../../../assets/navigator/travel_data.lua")),
    ("chocobo.png", include_bytes!("../../../assets/navigator/chocobo.png")),
    ("walk.png", include_bytes!("../../../assets/navigator/walk.png")),
    ("ship.png", include_bytes!("../../../assets/navigator/ship.png")),
    ("crystal.png", include_bytes!("../../../assets/navigator/crystal.png")),
    ("transport-icons.txt", include_bytes!("../../../assets/navigator/transport-icons.txt")),
    ("guide.lua", include_bytes!("../../../assets/navigator/guide.lua")),
    ("links.lua", include_bytes!("../../../assets/navigator/links.lua")),
    ("panel.lua", include_bytes!("../../../assets/navigator/panel.lua")),
    ("pointer.lua", include_bytes!("../../../assets/navigator/pointer.lua")),
    ("routes.lua", include_bytes!("../../../assets/navigator/routes.lua")),
    ("walk.lua", include_bytes!("../../../assets/navigator/walk.lua")),
    ("map.png", include_bytes!("../../../assets/navigator/map.png")),
    ("accent.png", include_bytes!("../../../assets/navigator/accent.png")),
    ("panel.png", include_bytes!("../../../assets/navigator/panel.png")),
    ("lucide-license.txt", include_bytes!("../../../assets/navigator/lucide-license.txt")),
];

/// A panel request alone can't suppress the pad. Require a rendered, reachable
/// exit from this mod, even while the surface is resizing.
pub(super) fn can_take_input(rects: &[(String, String, [f32; 4])], window: [f32; 2]) -> bool {
    rects.iter().any(|(owner, id, [x, y, w, h])| {
        owner == ID
            && id == "close"
            && *w > 0.
            && *h > 0.
            && (0.0..window[0]).contains(&(x + w * 0.5))
            && (0.0..window[1]).contains(&(y + h * 0.5))
    })
}

/// Use Vana's scoped switch. A missing job must never change the account-wide default.
pub(super) fn switch(mods: &mut [ModRef], character: &str, job: Option<&str>, on: bool) -> bool {
    mods.iter_mut().find(|m| m.name == ID).is_some_and(|m| m.switch(Some(character), job, on))
}

pub(super) fn ensure(mods: &Path, data: &Path, cfg: &mut Config) -> Result<bool> {
    let migrated = migrate_bundle(mods, data, cfg)?;
    Ok(install(mods, data, cfg, FILES)? || migrated)
}

// The Android bundle has always shipped the same crossing table. Identify the previous
// package by its receipt so a renamed user mod or a local edit never gets overwritten.
fn migrate_bundle(mods: &Path, data: &Path, cfg: &mut Config) -> Result<bool> {
    if cfg.mods.iter().any(|m| m.name == ID) || mods.join(ID).try_exists()? {
        return Ok(false);
    }
    let links = include_str!("../../../assets/navigator/links.lua").replace("\r\n", "\n");
    let tables = [checksum(links.as_bytes()), checksum(links.replace('\n', "\r\n").as_bytes())];
    for entry in &mut cfg.mods {
        let old = &entry.name;
        if Path::new(old).file_name().and_then(|p| p.to_str()) != Some(old.as_str()) {
            continue;
        }
        let src = mods.join(old);
        if src.is_symlink() || !src.join(RECEIPT).is_file() {
            continue;
        }
        let receipt = fs::read(src.join(RECEIPT))?;
        let Ok(files) = serde_json::from_slice::<BTreeMap<String, String>>(&receipt) else { continue };
        if !files.get("links.lua").is_some_and(|hash| tables.contains(hash))
            || !files.contains_key("pointer.lua")
            || !files.contains_key("walk.lua")
            || !unchanged(&src, &receipt)?
        {
            continue;
        }

        let saved = data.join(old);
        let dest = data.join(ID);
        anyhow::ensure!(!saved.is_symlink() && !dest.try_exists()?, "Navigator storage already exists or is linked");
        let path = data.join("grants.json");
        let mut grants: serde_json::Map<String, serde_json::Value> = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
            Err(e) => return Err(e.into()),
        };
        let prior = grants.remove(old).unwrap_or_else(|| serde_json::json!([]));
        grants.entry(ID).or_insert(prior);
        fs::create_dir_all(data)?;
        let tmp = data.join("grants.navigator.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&grants)?)?;
        let has_storage = saved.try_exists()?;
        if has_storage {
            fs::rename(&saved, &dest)?;
        }
        let renamed = mods.join(ID);
        if let Err(e) = fs::rename(&src, &renamed) {
            if has_storage {
                fs::rename(&dest, &saved)?;
            }
            return Err(e.into());
        }
        if let Err(e) = fs::rename(&tmp, &path) {
            fs::rename(&renamed, &src)?;
            if has_storage {
                fs::rename(&dest, &saved)?;
            }
            return Err(e.into());
        }
        entry.name = ID.into();
        return Ok(true);
    }
    Ok(false)
}

fn checksum(bytes: &[u8]) -> String {
    hex::encode(ring::digest::digest(&ring::digest::SHA256, bytes))
}

// Compare the actual directory before replacing it. A manual install, local edit or additional
// file makes this the player's copy. Never promote a changed script to trusted code on startup.
fn unchanged(dir: &Path, receipt: &[u8]) -> Result<bool> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            return Ok(false);
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else { return Ok(false) };
        if name != RECEIPT {
            found.insert(name, checksum(&fs::read(entry.path())?));
        }
    }
    Ok(serde_json::to_vec(&found)? == receipt)
}

fn install(mods: &Path, data: &Path, cfg: &mut Config, files: &[(&str, &[u8])]) -> Result<bool> {
    let dest = mods.join(ID);
    let configured = cfg.mods.iter().any(|m| m.name == ID);
    let hashes: BTreeMap<_, _> = files.iter().map(|(name, text)| (*name, checksum(text))).collect();
    let receipt = serde_json::to_vec(&hashes)?;
    let current = if dest.try_exists()? {
        if dest.is_symlink() || !dest.join(RECEIPT).is_file() {
            return Ok(false);
        }
        let previous = fs::read(dest.join(RECEIPT))?;
        if configured && previous == receipt {
            return Ok(false);
        }
        if !unchanged(&dest, &previous)? {
            return Ok(false);
        }
        previous == receipt
    } else {
        if super::folder_of(mods, ID) != dest {
            return Ok(false);
        }
        false
    };
    if !current {
        let work = modpack::work_dir(mods, ID)?;
        for (name, text) in files {
            fs::write(work.join(name), text)?;
        }
        fs::write(work.join(RECEIPT), receipt)?;
        modpack::place(&work, &dest)?;
    }
    if configured {
        return Ok(false);
    }
    // Only initialise a new installation. An empty grant list is an explicit revocation.
    let path = data.join("grants.json");
    let mut grants: serde_json::Map<String, serde_json::Value> = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
        Err(e) => return Err(e.into()),
    };
    if !grants.contains_key(ID) {
        grants.insert(ID.to_owned(), serde_json::json!(["input.capture"]));
        fs::create_dir_all(data)?;
        let tmp = data.join("grants.navigator.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&grants)?)?;
        fs::rename(tmp, path)?;
    }
    cfg.mods.push(ModRef::new(ID, false));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigator_needs_a_reachable_close_button_to_take_input() {
        let win = [1280., 600.];
        let target = |owner: &str, id: &str, x: f32| (owner.to_owned(), id.to_owned(), [x, 24., 40., 40.]);
        assert!(!can_take_input(&[], win));
        assert!(!can_take_input(&[target(ID, "shade", 0.), target("other", "close", 20.)], win));
        assert!(!can_take_input(&[target(ID, "close", 1290.)], win));
        assert!(!can_take_input(&[target(ID, "close", 1200.)], [0., 0.]));
        assert!(can_take_input(&[target(ID, "close", 1200.)], win));
    }

    #[test]
    fn upgrade_preserves_scoped_switch_pins_and_revocations() -> Result<()> {
        let root = std::env::temp_dir().join(format!("vana-nav-upgrade-{}", getrandom::u64().unwrap()));
        let mods = root.join("mods");
        let data = root.join("mod-data");
        let mut cfg = Config::default();
        assert!(ensure(&mods, &data, &mut cfg)?);
        let former = "previous-navigation";
        fs::rename(mods.join(ID), mods.join(former))?;
        fs::create_dir_all(data.join(former))?;
        fs::write(data.join(former).join("A.json"), br#"{"pins":[{"zone":241}]}"#)?;
        cfg.mods[0].name = former.into();
        cfg.mods[0].set_scope(Some("A"), Some("WAR"), true, true);
        assert!(cfg.mods[0].switch(Some("A"), Some("WAR"), true));
        fs::write(data.join("grants.json"), br#"{"previous-navigation":[], "other":["input.capture"]}"#)?;
        assert!(ensure(&mods, &data, &mut cfg)?);
        assert_eq!(cfg.mods.len(), 1);
        assert_eq!(cfg.mods[0].name, ID);
        assert_eq!(cfg.mods[0].active(Some("A"), Some("WAR")), Some(true));
        assert_eq!(fs::read(data.join(ID).join("A.json"))?, br#"{"pins":[{"zone":241}]}"#);
        let grants: serde_json::Value = serde_json::from_slice(&fs::read(data.join("grants.json"))?)?;
        assert_eq!(grants, serde_json::json!({"navigator":[], "other":["input.capture"]}));
        assert!(!ensure(&mods, &data, &mut cfg)?);
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn drawer_switch_obeys_character_and_job_scope() {
        let mut mods = [ModRef::new("navigator", false), ModRef::new("other", true)];
        mods[0].set_scope(Some("A"), Some("WAR"), true, true);
        assert!(!switch(&mut mods, "A", None, true));
        assert!(switch(&mut mods, "A", Some("WAR"), true));
        assert_eq!(mods[0].active(Some("A"), Some("WAR")), Some(true));
        assert_eq!(mods[0].active(Some("B"), Some("WAR")), Some(false));
        assert_eq!(mods[0].active(Some("A"), Some("WHM")), Some(false));
        assert!(!mods[0].enabled && mods[1].enabled);
    }

    #[test]
    fn update_only_the_untouched_built_in_copy() -> Result<()> {
        let root = std::env::temp_dir().join(format!("vana-gps-update-{}", getrandom::u64().unwrap()));
        let mods = root.join("mods");
        let data = root.join("mod-data");
        let dir = mods.join(ID);
        let mut cfg = Config::default();
        let old: [(&str, &[u8]); 2] = [("mod.toml", b"name = 'Navigator'"), ("init.lua", b"-- original")];
        assert!(install(&mods, &data, &mut cfg, &old)?);
        cfg.mods[0].enabled = false;
        fs::write(data.join("grants.json"), r#"{"navigator":[]}"#)?;
        assert!(!ensure(&mods, &data, &mut cfg)?);
        assert!(dir.join("routes.lua").is_file());
        assert_eq!(fs::read(dir.join("map.png"))?, include_bytes!("../../../assets/navigator/map.png"));
        assert!(!cfg.mods[0].enabled);
        assert_eq!(fs::read_to_string(data.join("grants.json"))?, r#"{"navigator":[]}"#);
        fs::write(dir.join("init.lua"), "-- edited")?;
        assert!(!install(&mods, &data, &mut cfg, &old)?);
        assert_eq!(fs::read_to_string(dir.join("init.lua"))?, "-- edited");
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn installation_retries_after_a_grants_failure_and_leaves_manual_mods_alone() -> Result<()> {
        let root = std::env::temp_dir().join(format!("vana-gps-retry-{}", getrandom::u64().unwrap()));
        let mods = root.join("mods");
        let data = root.join("mod-data");
        let mut cfg = Config::default();
        fs::create_dir_all(&data)?;
        let grants = data.join("grants.json");
        fs::write(&grants, "{")?;
        assert!(ensure(&mods, &data, &mut cfg).is_err());
        assert_eq!(fs::read_to_string(&grants)?, "{");
        fs::write(&grants, "{}")?;
        assert!(ensure(&mods, &data, &mut cfg)?);
        let manual = root.join("manual");
        fs::create_dir_all(manual.join(ID))?;
        fs::write(manual.join(ID).join("mod.toml"), "name='Custom'")?;
        let mut other = Config::default();
        assert!(!ensure(&manual, &data, &mut other)?);
        assert!(!manual.join(ID).join("init.lua").exists());
        assert!(other.mods.iter().all(|m| m.name != ID));
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
