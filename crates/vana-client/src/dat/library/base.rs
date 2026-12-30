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
    let mut writer = retry_io(|| Writer::open(root))?;
    let resuming = has_index(root);
    retry_io(|| Ok(fs::write(&pending, b"v1")?))?;
    let files = retry_io(|| loose_files(&game))?;
    let mut batch = Vec::new();
    let mut bytes = 0;
    for (i, rel) in files.iter().enumerate() {
        if i % 32 == 0 {
            progress(i, files.len())?;
        }
        let path = game.join(rel);
        bytes += retry_io(|| writer.import_file(rel, &path)).with_context(|| format!("Sharing {}", rel.display()))?;
        batch.push((rel, path));
        if bytes >= 256 << 20 || batch.len() >= 4096 || i + 1 == files.len() {
            retry_io(|| writer.commit())?;
            for (rel, path) in batch.drain(..) {
                retry_io(|| {
                    writer.verify_import(rel, &path)?;
                    fs::remove_file(&path)?;
                    Ok(())
                })
                .with_context(|| format!("Sharing {}", rel.display()))?;
            }
            bytes = 0;
        }
    }
    if files.is_empty() && !has_index(root) {
        retry_io(|| writer.commit())?;
    }
    // Files released before an interruption no longer appear in the loose list.
    if resuming && let Some(missing) = retry_io(|| writer.missing_paths())?.first() {
        anyhow::bail!("Missing shared DAT {}. Restore the original file and resume.", missing.display());
    }
    fs::remove_file(pending)?;
    progress(files.len(), files.len())
}

// Only retry storage errors. A content disagreement needs a good copy.
fn retry_io<T>(mut operation: impl FnMut() -> Result<T>) -> Result<T> {
    use std::io::ErrorKind;
    for ms in [50, 150, 450] {
        match operation() {
            Err(e)
                if e.downcast_ref::<std::io::Error>().is_some_and(|io| {
                    matches!(
                        io.kind(),
                        ErrorKind::Interrupted
                            | ErrorKind::WouldBlock
                            | ErrorKind::TimedOut
                            | ErrorKind::ResourceBusy
                            | ErrorKind::NotFound
                            | ErrorKind::Other
                    ) || cfg!(unix) && io.raw_os_error() == Some(5) // EIO
                }) =>
            {
                std::thread::sleep(std::time::Duration::from_millis(ms))
            }
            result => return result,
        }
    }
    operation()
}

#[test]
fn storage_retries_are_bounded_and_skip_content_errors() {
    let mut attempts = 0;
    let run = retry_io(|| {
        attempts += 1;
        if attempts < 3 {
            return Err(std::io::Error::from(std::io::ErrorKind::WouldBlock).into());
        }
        Ok(attempts)
    });
    assert_eq!(run.unwrap(), 3);

    for (error, expected) in [(Some(std::io::ErrorKind::TimedOut), 4), (None, 1)] {
        let mut count = 0;
        let result: Result<()> = retry_io(|| {
            count += 1;
            if let Some(kind) = error {
                return Err(std::io::Error::from(kind).into());
            }
            anyhow::bail!("Source contents changed")
        });
        assert!(result.is_err());
        assert_eq!(count, expected);
    }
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
    fs::remove_file(&object)?;
    assert!(pool_base(&base, |_, _| Ok(())).is_err());
    assert!(!object.exists() && !base.join(".vana-object.tmp").exists());
    assert_eq!(fs::read(&source)?, b"longer");
    fs::write(&source, b"good")?;
    pool_base(&base, |_, _| Ok(()))?;
    assert!(!needs_pooling(&base) && !source.exists());
    assert_eq!(fs::read(Index::open(&game)?.lookup(rel).unwrap())?, b"good");
    fs::write(base.join(PENDING), b"v1")?;
    fs::write(&source, b"good")?;
    fs::write(&object, b"oops")?;
    pool_base(&base, |_, _| Ok(()))?;
    assert_eq!(fs::read(&object)?, b"good");
    assert!(!needs_pooling(&base) && !source.exists());
    fs::remove_dir_all(temp)?;
    Ok(())
}

#[test]
fn sharing_rechecks_objects_even_when_source_metadata_is_unchanged() -> Result<()> {
    let temp = std::env::temp_dir().join(format!("vana-share-batch-{}", std::process::id()));
    let base = temp.join("Game/Vana/Bases/playonline");
    let game = game_path(&base);
    fs::create_dir_all(game.join("ROM/0"))?;
    for i in 0..33u8 {
        fs::write(game.join(format!("ROM/0/{i}.DAT")), [i])?;
    }
    pool_base(&base, |done, _| {
        if done == 32 {
            let mut count = 0;
            for dir in fs::read_dir(temp.join("Game/Vana/Library/objects"))? {
                for entry in fs::read_dir(dir?.path())? {
                    let path = entry?.path();
                    match count {
                        0 => fs::remove_file(path)?,
                        1 => fs::write(path, [255])?,
                        _ => (),
                    }
                    count += 1;
                }
            }
            assert!(count >= 2);
        }
        Ok(())
    })?;
    let index = Index::open(&game)?;
    for i in 0..33u8 {
        let rel = PathBuf::from(format!("ROM/0/{i}.DAT"));
        assert_eq!(fs::read(index.lookup(&rel).unwrap())?, [i]);
        assert!(!game.join(rel).exists());
    }
    fs::remove_dir_all(temp)?;
    Ok(())
}

#[test]
fn same_size_same_time_edit_survives_sharing_and_resume() -> Result<()> {
    let temp = std::env::temp_dir().join(format!("vana-share-edit-{}", std::process::id()));
    let base = temp.join("Game/Vana/Bases/playonline");
    let game = game_path(&base);
    fs::create_dir_all(game.join("ROM/0"))?;
    for i in 0..33u8 {
        fs::write(game.join(format!("ROM/0/{i}.DAT")), [i])?;
    }
    let mut changed = None;
    let result = pool_base(&base, |done, _| {
        if done == 32 {
            let dir = fs::read_dir(temp.join("Game/Vana/Library/objects"))?.next().unwrap()?.path();
            let object = fs::read_dir(dir)?.next().unwrap()?.path();
            let id = fs::read(&object)?[0];
            let source = game.join(format!("ROM/0/{id}.DAT"));
            let time = source.metadata()?.modified()?;
            fs::write(&source, [255])?;
            fs::File::options().write(true).open(&source)?.set_modified(time)?;
            changed = Some((source, object, id));
        }
        Ok(())
    });
    let (source, object, id) = changed.unwrap();
    assert!(result.is_err() && needs_pooling(&base));
    assert!(pool_base(&base, |_, _| Ok(())).is_err());
    assert_eq!(fs::read(&source)?, [255]);
    assert_eq!(fs::read(&object)?, [id]);
    fs::write(&source, [id])?;
    pool_base(&base, |_, _| Ok(()))?;
    assert!(!source.exists() && !needs_pooling(&base));
    fs::remove_dir_all(temp)?;
    Ok(())
}

#[test]
fn resume_keeps_checkpoint_if_both_copies_are_missing() -> Result<()> {
    let temp = std::env::temp_dir().join(format!("vana-share-incomplete-{}", std::process::id()));
    let base = temp.join("Game/Vana/Bases/playonline");
    let rel = Path::new("ROM/0/12.DAT");
    let source = game_path(&base).join(rel);
    fs::create_dir_all(source.parent().unwrap())?;
    let mut writer = Writer::open(&base)?;
    writer.put(rel, &mut &b"good"[..])?;
    writer.commit()?;
    fs::write(base.join(PENDING), b"v1")?;
    fs::remove_file(writer.lookup(rel).unwrap())?;
    let err = pool_base(&base, |_, _| Ok(())).unwrap_err();
    assert!(format!("{err:#}").contains("12.DAT") && needs_pooling(&base));
    fs::write(&source, b"good")?;
    pool_base(&base, |_, _| Ok(()))?;
    assert_eq!(fs::read(writer.lookup(rel).unwrap())?, b"good");
    assert!(!needs_pooling(&base));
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
    // Block the repair. Neither the source nor the other owner's object may be lost.
    let blocked = base.join(".vana-object.tmp");
    fs::create_dir(&blocked)?;
    assert!(pool_base(&base, |_, _| Ok(())).is_err());
    assert_eq!(fs::read(game.join(rel))?, bytes);
    assert_eq!(fs::read(&object)?, b"corrupted");
    assert!(!has_index(&base));
    fs::remove_dir(blocked)?;
    pool_base(&base, |_, _| Ok(()))?;
    assert_eq!(fs::read(&object)?, bytes);
    assert_eq!(Index::open(&game)?.lookup(rel).as_ref(), Some(&object));
    fs::remove_file(base.join(MANIFEST))?;
    assert!(pool_base(&base, |_, _| Ok(())).is_err());
    server.forget(rel);
    server.finish()?;
    assert_eq!(fs::read(object)?, bytes);
    fs::remove_dir_all(temp)?;
    Ok(())
}
