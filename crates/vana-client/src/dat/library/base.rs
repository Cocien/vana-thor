//! Convert only Vana's managed Square Enix installs. During conversion a base can
//! have indexed and loose files at the same time. DatIndex resolves both.
use super::*;
use anyhow::Context;

const PENDING: &str = ".vana-pooling";

pub(crate) fn needs_pooling(root: &Path) -> bool {
    is_base(root) && (!has_index(root) || root.join(PENDING).exists())
}

fn loose_files(game: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for n in 1..=crate::dat::MAX_ROM {
        let rom = if n == 1 { "ROM".to_string() } else { format!("ROM{n}") };
        let dir = game.join(&rom);
        ensure!(!dir.is_symlink(), "Linked ROM directory");
        if !dir.try_exists()? {
            continue;
        }
        for sub in fs::read_dir(dir)? {
            let sub = sub?;
            if !sub.file_type()?.is_dir() {
                continue;
            }
            let relative = Path::new(&rom).join(sub.file_name());
            if !numbered(&relative.join("0.DAT")) {
                continue;
            }
            for entry in fs::read_dir(sub.path())? {
                let entry = entry?;
                let path = relative.join(entry.file_name());
                if numbered(&path) && entry.file_type()?.is_file() {
                    files.push(path);
                }
            }
        }
    }
    Ok(files)
}

/// Checkpoint before releasing originals. A stopped run can repeat the last
/// batch without a second full install or another trip to the patch server.
pub(crate) fn pool_base(root: &Path, mut progress: impl FnMut(usize, usize) -> Result<()>) -> Result<()> {
    ensure!(is_base(root), "Expected a managed Square Enix base");
    if !needs_pooling(root) {
        return Ok(());
    }
    let game = game_path(root);
    let pending = root.join(PENDING);
    ensure!(
        game.is_dir() && !game.is_symlink() && !pending.is_symlink() && !root.join(INDEXED_BASE).is_symlink(),
        "Invalid base directory"
    );
    let mut writer = Writer::open(root)?;
    let resuming = has_index(root);
    fs::write(&pending, b"v1")?;
    let files = loose_files(&game)?;
    let mut batch = Vec::new();
    let mut bytes = 0;
    for (i, rel) in files.iter().enumerate() {
        if i % 32 == 0 {
            progress(i, files.len())?;
        }
        let path = game.join(rel);
        let mut file = fs::File::open(&path)?;
        let before = file.metadata()?;
        // A previous run may have committed the index but stopped before removal.
        // Preserve its digest and check the loose file against it on every retry.
        let modified = if resuming && writer.lookup(rel).is_some() {
            None
        } else {
            writer.import_file(rel, &mut file, before.len()).with_context(|| format!("Sharing {}", rel.display()))?;
            before.modified().ok()
        };
        drop(file);
        bytes += before.len();
        batch.push((rel, path, before.len(), modified));
        if bytes >= 256 << 20 || batch.len() >= 4096 || i + 1 == files.len() {
            writer.commit()?;
            for (rel, path, len, modified) in batch.drain(..) {
                release_original(&writer, rel, &path, len, modified)
                    .with_context(|| format!("Sharing {}", rel.display()))?;
            }
            bytes = 0;
        }
    }
    if files.is_empty() && !has_index(root) {
        writer.commit()?;
    }
    fs::remove_file(pending)?;
    progress(files.len(), files.len())
}

fn release_original(
    writer: &Writer,
    rel: &Path,
    path: &Path,
    len: u64,
    modified: Option<std::time::SystemTime>,
) -> Result<()> {
    let after = path.symlink_metadata()?;
    ensure!(after.is_file(), "Unexpected source file type");
    if modified.is_none() || after.len() != len || after.modified().ok() != modified {
        // A changed timestamp alone says nothing about the contents. Retry just this
        // DAT once if a write overlaps the check. Never remove an unverified source.
        let verify = || -> Result<()> {
            let start = path.symlink_metadata()?;
            ensure!(start.is_file(), "Unexpected source file type");
            writer.verify_import(rel, path)?;
            let end = path.symlink_metadata()?;
            ensure!(
                end.is_file() && start.len() == end.len() && start.modified().ok() == end.modified().ok(),
                "Source changed during verification"
            );
            Ok(())
        };
        if verify().is_err() {
            std::thread::sleep(std::time::Duration::from_millis(50));
            verify()?;
        }
    }
    fs::remove_file(path)?;
    Ok(())
}

#[test]
fn timestamp_drift_keeps_verified_dats_shareable() -> Result<()> {
    let temp = std::env::temp_dir().join(format!("vana-share-time-{}", std::process::id()));
    let base = temp.join("Game/Vana/Bases/playonline");
    let game = game_path(&base);
    fs::create_dir_all(game.join("ROM/0"))?;
    for i in 0..33u8 {
        fs::write(game.join(format!("ROM/0/{i}.DAT")), [i])?;
    }
    pool_base(&base, |done, _| {
        // Touch every path so the test is independent of directory iteration order.
        if done == 32 {
            for entry in fs::read_dir(game.join("ROM/0"))? {
                let file = fs::File::options().write(true).open(entry?.path())?;
                let time = file.metadata()?.modified()? + std::time::Duration::from_secs(60);
                file.set_modified(time)?;
            }
        }
        Ok(())
    })?;
    let index = Index::open(&game)?;
    for i in 0..33u8 {
        let rel = PathBuf::from(format!("ROM/0/{i}.DAT"));
        assert_eq!(fs::read(index.lookup(&rel).unwrap())?, [i]);
        assert!(!game.join(rel).exists());
    }
    assert!(!needs_pooling(&base));
    fs::remove_dir_all(temp)?;
    Ok(())
}

#[test]
fn resume_never_replaces_a_checkpoint_with_changed_bytes() -> Result<()> {
    let temp = std::env::temp_dir().join(format!("vana-share-resume-{}", std::process::id()));
    let base = temp.join("Game/Vana/Bases/playonline");
    let game = game_path(&base);
    let rel = Path::new("ROM/0/12.DAT");
    let source = game.join(rel);
    fs::create_dir_all(source.parent().unwrap())?;
    let mut writer = Writer::open(&base)?;
    writer.put(rel, &mut &b"good"[..])?;
    writer.commit()?;
    fs::write(base.join(PENDING), b"v1")?;
    let object = writer.lookup(rel).unwrap();
    for bytes in [b"edit".as_slice(), b"longer"] {
        fs::write(&source, bytes)?;
        let err = pool_base(&base, |_, _| Ok(())).unwrap_err();
        assert!(format!("{err:#}").contains("12.DAT"), "{err:#}");
        assert!(needs_pooling(&base));
        assert_eq!(fs::read(&source)?, bytes);
        assert_eq!(Index::open(&game)?.lookup(rel).as_ref(), Some(&object));
        assert_eq!(fs::read(&object)?, b"good");
    }
    fs::write(&source, b"good")?;
    fs::write(&object, b"oops")?;
    assert!(pool_base(&base, |_, _| Ok(())).is_err());
    assert_eq!(fs::read(&source)?, b"good");
    fs::write(&object, b"good")?;
    pool_base(&base, |_, _| Ok(()))?;
    assert!(!needs_pooling(&base) && !source.exists());
    assert_eq!(fs::read(Index::open(&game)?.lookup(rel).unwrap())?, b"good");
    fs::remove_dir_all(temp)?;
    Ok(())
}

#[test]
fn bad_objects_and_missing_base_indexes_never_release_the_only_copy() -> Result<()> {
    let temp = std::env::temp_dir().join(format!("vana-guard-{}", std::process::id()));
    let home = temp.join("Game/Vana");
    let base = home.join("Bases/retail");
    let owner = home.join("Library/profiles/other");
    let rel = Path::new("ROM/0/1.DAT");
    let game = game_path(&base);
    let bytes = vec![9; BUFFERED_DAT as usize + 1];
    fs::create_dir_all(game.join("ROM/0"))?;
    fs::write(game.join(rel), &bytes)?;
    fs::create_dir_all(game_path(&owner))?;
    let mut server = Writer::open(&owner)?;
    server.put(rel, &mut bytes.as_slice())?;
    server.commit()?;
    let object = server.lookup(rel).unwrap();
    fs::write(&object, b"corrupted")?;
    assert!(pool_base(&base, |_, _| Ok(())).is_err());
    assert_eq!(fs::read(game.join(rel))?, bytes);
    assert!(!has_index(&base));
    fs::write(&object, &bytes)?;
    pool_base(&base, |_, _| Ok(()))?;
    assert_eq!(Index::open(&game)?.lookup(rel).as_ref(), Some(&object));
    fs::remove_file(base.join(MANIFEST))?;
    assert!(pool_base(&base, |_, _| Ok(())).is_err());
    server.forget(rel);
    server.finish()?;
    assert_eq!(fs::read(object)?, bytes);
    fs::remove_dir_all(temp)?;
    Ok(())
}
