//! Why the game files in a folder can't load, in words for the player. Read when a folder is picked and once after a
//! failed load, never while drawing: the file tables, the shared library's index and whether the files the title
//! cannot do without are there. Nothing is hashed and no ROM folder is walked.

use super::{add_new_ids, find, library, tables};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A base or profile of the shared library, not in its library any more: its files stayed behind.
    Moved,
    /// The library's index is there; the shared files it names are not.
    SharedFilesMissing,
    /// The library's index is damaged, gone or can't be read.
    IndexUnreadable,
    /// The library's index is in a format this version does not know.
    NewerFormat,
    /// The file tables are there, the files they name are not.
    FilesMissing,
    /// No usable file tables.
    NoTables,
    /// The storage gave an error, twice or more; nothing is known about the files.
    ReadFailed,
}

impl Problem {
    /// What is wrong, then what to do.
    pub fn text(self) -> &'static str {
        match self {
            Self::Moved => {
                "These game files were moved out of the folder they were shared in. Move them back to where they \
                 were in Game/Vana, or install the game again."
            }
            Self::SharedFilesMissing => {
                "Some of the shared files this game needs are missing. Choose another game folder, or install the game \
                 again."
            }
            Self::IndexUnreadable => {
                "The list of shared files for this game is damaged or missing. Choose another game folder, or install \
                 the game again."
            }
            Self::NewerFormat => "A newer version of the app stored these game files. Update vana-thor.",
            Self::FilesMissing => {
                "Some game files are missing from this folder. Choose a complete game folder, or install the game again."
            }
            Self::NoTables => {
                "This folder does not hold a complete game. Choose the folder that contains FINAL FANTASY XI, or install \
                 the game again."
            }
            Self::ReadFailed => "The game files could not be read. Try again.",
        }
    }
}

/// How long to wait before each new look at a folder with a problem, in ms: a storage error can pass.
const WORKER: &[u64] = &[100, 400];
const UI: &[u64] = &[120];

/// The problem with the "FINAL FANTASY XI" folder `game`, its details in the log. The enabled mod packs count. For a
/// worker thread: it can wait half a second.
pub fn explain(game: &Path) -> Option<Problem> {
    explain_with(game, &crate::config::enabled_mod_dirs())
}

/// `explain`, with these mod packs.
pub fn explain_with(game: &Path, packs: &[PathBuf]) -> Option<Problem> {
    logged(game, packs, WORKER)
}

/// `explain` for a press on the UI thread, with one short wait at most.
pub fn explain_now(game: &Path) -> Option<Problem> {
    logged(game, &crate::config::enabled_mod_dirs(), UI)
}

fn logged(game: &Path, packs: &[PathBuf], waits: &[u64]) -> Option<Problem> {
    let start = std::time::Instant::now();
    let found = look_again(waits, || find_problem(game, packs));
    let ms = start.elapsed().as_millis();
    match &found {
        Some((p, detail)) => log::warn!("game files in {}: {p:?}: {detail} ({ms} ms)", game.display()),
        None => log::info!("game files in {}: no problem found ({ms} ms)", game.display()),
    }
    found.map(|f| f.0)
}

/// The problem that is still there after every wait.
fn look_again<T>(waits: &[u64], mut look: impl FnMut() -> Option<T>) -> Option<T> {
    let mut found = look()?;
    for &ms in waits {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        found = look()?;
    }
    Some(found)
}

/// Not there, as opposed to a storage error that says nothing about the file.
fn missing(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory)
}

/// Whether the file is there. Err: that could not be found out.
fn is_there(path: &Path) -> Result<bool, (Problem, String)> {
    match path.metadata() {
        Ok(m) => Ok(m.is_file()),
        Err(e) if missing(&e) => Ok(false),
        Err(e) => Err((Problem::ReadFailed, format!("{}: {e}", path.display()))),
    }
}

/// `p`, unless `e` is a storage error.
fn problem_of(e: &anyhow::Error, p: Problem) -> (Problem, String) {
    let storage = e.chain().filter_map(|c| c.downcast_ref::<io::Error>()).any(|e| !missing(e));
    (if storage { Problem::ReadFailed } else { p }, format!("{e:#}"))
}

/// What the title screen cannot open without (GameUiData::load_with).
fn needed() -> Vec<u32> {
    let lobby = super::ui::lobby_file();
    std::iter::once(lobby).chain(super::ui::companions(lobby).iter().copied()).collect()
}

/// The problem and its details, or none for a folder that can load. `packs`: the mod packs on top.
fn find_problem(game: &Path, packs: &[PathBuf]) -> Option<(Problem, String)> {
    check(game, packs).err()
}

fn check(game: &Path, packs: &[PathBuf]) -> Result<(), (Problem, String)> {
    let mut entries = tables(game).map_err(|e| problem_of(&e, Problem::NoTables))?;
    if !entries.iter().any(|e| e.0 != 0) {
        // `tables` passes over a table it can't look at.
        is_there(&game.join("VTABLE.DAT"))?;
        return Err((Problem::NoTables, "no file tables, or empty ones".into()));
    }
    let index = library::Index::open(game).map_err(|e| {
        let newer = e.is::<library::UnknownFormat>() || library::newer_index(game);
        problem_of(&e, if newer { Problem::NewerFormat } else { Problem::IndexUnreadable })
    })?;
    for pack in packs {
        if let Ok(t) = tables(pack) {
            add_new_ids(&mut entries, &t);
        }
    }
    for id in needed() {
        let Some(&(rom, packed)) = entries.get(id as usize).filter(|e| e.0 != 0) else {
            return Err((Problem::NoTables, format!("file id {id} is not in the tables")));
        };
        let shared = index.path(rom, packed);
        let path = shared.clone().unwrap_or_else(|| super::loose_path(game, rom, packed));
        let in_pack = || packs.iter().any(|p| pack_has(p, rom, packed));
        match is_there(&path) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(_) if in_pack() => continue,
            Err(e) => return Err(e),
        }
        let detail = format!("{} (file id {id}) is missing", path.display());
        // The stock files decide these two: a pack's copy of a title file does not bring the rest of the game back.
        if library::moved(game) {
            return Err((Problem::Moved, detail));
        }
        if shared.is_none() && library::newer_index(game) {
            return Err((Problem::NewerFormat, detail));
        }
        if !in_pack() {
            return Err((if shared.is_some() { Problem::SharedFilesMissing } else { Problem::FilesMissing }, detail));
        }
    }
    Ok(())
}

/// The pack has its own copy of the file at this place, its names in any case (as overlay::Overlays::scan finds it).
fn pack_has(pack: &Path, rom: u8, packed: u16) -> bool {
    let names = [format!("ROM{rom}"), "ROM".to_string()];
    names[..if rom == 1 { 2 } else { 1 }].iter().any(|name| {
        find(pack, name)
            .and_then(|d| find(&d.join((packed >> 7).to_string()), &format!("{}.DAT", packed & 0x7F)))
            .is_some_and(|f| f.is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::library::Writer;
    use super::*;
    use anyhow::Result;
    use std::fs;

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("vana-check-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        /// The library's home: `Bases` and `Library` go in it.
        fn home(&self) -> PathBuf {
            self.0.join("Game/Vana")
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn problem(game: &Path) -> Option<Problem> {
        find_problem(game, &[]).map(|p| p.0)
    }

    /// Tables that place the k-th needed file at ROM/0/k.DAT.
    fn write_tables(game: &Path) -> Vec<String> {
        let ids = needed();
        let len = *ids.iter().max().unwrap() as usize + 1;
        let (mut v, mut f) = (vec![0u8; len], vec![0u8; len * 2]);
        for (k, &id) in ids.iter().enumerate() {
            v[id as usize] = 1;
            f[id as usize * 2] = k as u8;
        }
        fs::create_dir_all(game).unwrap();
        fs::write(game.join("VTABLE.DAT"), v).unwrap();
        fs::write(game.join("FTABLE.DAT"), f).unwrap();
        fs::write(game.join("FFXiMain.dll"), b"dll").unwrap();
        (0..ids.len()).map(|k| format!("ROM/0/{k}.DAT")).collect()
    }

    /// An install with its files in place.
    fn loose(game: &Path) -> Vec<String> {
        let files = write_tables(game);
        fs::create_dir_all(game.join("ROM/0")).unwrap();
        for (k, f) in files.iter().enumerate() {
            fs::write(game.join(f), [k as u8]).unwrap();
        }
        files
    }

    fn base(home: &Path) -> PathBuf {
        let root = home.join("Bases/playonline");
        loose(&library::game_path(&root));
        root
    }

    fn pooled(home: &Path) -> PathBuf {
        let root = base(home);
        library::pool_base(&root, |_, _| Ok(())).unwrap();
        assert!(!library::game_path(&root).join("ROM/0/0.DAT").exists());
        root
    }

    fn profile(home: &Path) -> PathBuf {
        let root = home.join("Library/profiles/server");
        let files = write_tables(&library::game_path(&root));
        let mut w = Writer::open(&root).unwrap();
        for (k, f) in files.iter().enumerate() {
            assert!(w.put(Path::new(f), &mut &[k as u8][..]).unwrap());
        }
        w.commit().unwrap();
        root
    }

    #[test]
    fn working_folders_are_accepted() -> Result<()> {
        let t = Temp::new("works");
        // Loose files, wherever they are.
        let plain = t.0.join("PlayOnline/SquareEnix/FINAL FANTASY XI");
        loose(&plain);
        assert_eq!(problem(&plain), None);
        // A base before, in the middle of and after sharing.
        let root = base(&t.home());
        let game = library::game_path(&root);
        assert_eq!(problem(&game), None);
        let stopped = library::pool_base(&root, |_, _| anyhow::bail!("paused"));
        assert!(stopped.is_err() && library::needs_pooling(&root));
        assert_eq!(problem(&game), None);
        let mut w = Writer::open(&root)?;
        assert!(w.put(Path::new("ROM/0/0.DAT"), &mut &[0u8][..])?);
        w.commit()?;
        fs::remove_file(game.join("ROM/0/0.DAT"))?;
        assert!(library::needs_pooling(&root));
        assert_eq!(problem(&game), None);
        library::pool_base(&root, |_, _| Ok(()))?;
        assert!(!game.join("ROM/0/1.DAT").exists());
        assert_eq!(problem(&game), None);
        assert_eq!(problem(&library::game_path(&profile(&t.home()))), None);
        Ok(())
    }

    /// A private server's folder can lack whole ROM parts; the title needs none of them.
    #[test]
    fn missing_rom_parts_are_accepted() -> Result<()> {
        let t = Temp::new("parts");
        let game = t.0.join("FINAL FANTASY XI");
        loose(&game);
        fs::create_dir_all(game.join("ROM9"))?;
        fs::write(game.join("ROM9/VTABLE9.DAT"), [9, 9])?;
        fs::write(game.join("ROM9/FTABLE9.DAT"), [1, 0, 2, 0])?;
        assert_eq!(problem(&game), None);
        // An index that names a lost file the title does not need.
        let root = profile(&t.home());
        let mut w = Writer::open(&root)?;
        w.put(Path::new("ROM/3/3.DAT"), &mut &b"zone"[..])?;
        w.commit()?;
        fs::remove_file(w.lookup(Path::new("ROM/3/3.DAT")).unwrap())?;
        assert_eq!(problem(&library::game_path(&root)), None);
        Ok(())
    }

    #[test]
    fn a_mod_pack_can_supply_a_file() -> Result<()> {
        let t = Temp::new("pack");
        let game = t.0.join("FINAL FANTASY XI");
        let files = loose(&game);
        let pack = t.0.join("pack");
        fs::create_dir_all(pack.join("rom/0"))?;
        fs::write(pack.join("rom/0/0.dat"), b"pack")?;
        let packs = [pack];
        assert_eq!(find_problem(&game, &packs).map(|p| p.0), None);
        fs::remove_file(game.join(&files[0]))?;
        assert_eq!(problem(&game), Some(Problem::FilesMissing));
        assert_eq!(find_problem(&game, &packs).map(|p| p.0), None);
        fs::remove_file(game.join(&files[1]))?;
        assert_eq!(find_problem(&game, &packs).map(|p| p.0), Some(Problem::FilesMissing));
        Ok(())
    }

    #[test]
    fn a_moved_shared_folder() -> Result<()> {
        let t = Temp::new("moved");
        for (i, root) in [pooled(&t.home()), profile(&t.home())].into_iter().enumerate() {
            let inner = library::game_path(&root).strip_prefix(&root)?.to_path_buf();
            let to = t.0.join(format!("Copy{i}"));
            fs::rename(&root, &to)?;
            assert_eq!(problem(&to.join(&inner)), Some(Problem::Moved));
            // A pack with the title's files does not bring the rest of the game back.
            let pack = t.0.join(format!("pack{i}"));
            loose(&pack);
            assert_eq!(find_problem(&to.join(&inner), &[pack]).map(|p| p.0), Some(Problem::Moved));
        }
        Ok(())
    }

    #[test]
    fn shared_files_gone() -> Result<()> {
        let t = Temp::new("objects");
        let games = [pooled(&t.home()), profile(&t.home())].map(|r| library::game_path(&r));
        fs::remove_dir_all(t.home().join("Library/objects"))?;
        for game in &games {
            assert_eq!(problem(game), Some(Problem::SharedFilesMissing));
        }
        Ok(())
    }

    #[test]
    fn an_unreadable_or_newer_index() -> Result<()> {
        let t = Temp::new("index");
        for root in [pooled(&t.home()), profile(&t.home())] {
            let game = library::game_path(&root);
            let index = root.join(".vana-rom-v1.json");
            let good = fs::read(&index)?;
            for (bytes, want) in [
                (&b""[..], Problem::IndexUnreadable),
                (&good[..good.len() / 2], Problem::IndexUnreadable),
                (br#"{"65537":"../escape"}"#, Problem::IndexUnreadable),
                (br#"{"version":2,"files":{}}"#, Problem::NewerFormat),
            ] {
                fs::write(&index, bytes)?;
                assert_eq!(problem(&game), Some(want), "{}", String::from_utf8_lossy(bytes));
            }
            fs::remove_file(&index)?;
            assert_eq!(problem(&game), Some(Problem::IndexUnreadable));
            fs::write(root.join(".vana-rom-v2.json"), b"{}")?;
            assert_eq!(problem(&game), Some(Problem::NewerFormat));
            // Without the mark of an indexed base either.
            let _ = fs::remove_file(root.join(".vana-base-indexed"));
            assert_eq!(problem(&game), Some(Problem::NewerFormat));
        }
        Ok(())
    }

    /// Another version's index counts only when ours is truly not there.
    #[cfg(unix)]
    #[test]
    fn a_linked_index_is_not_a_newer_one() -> Result<()> {
        let t = Temp::new("link");
        for root in [pooled(&t.home()), profile(&t.home())] {
            let (game, index) = (library::game_path(&root), root.join(".vana-rom-v1.json"));
            fs::remove_file(&index)?;
            std::os::unix::fs::symlink(root.join("gone"), &index)?;
            assert_eq!(problem(&game), Some(Problem::IndexUnreadable));
            fs::write(root.join(".vana-rom-v2.json"), b"{}")?;
            assert_eq!(problem(&game), Some(Problem::IndexUnreadable));
            fs::write(root.join("other.json"), br#"{"version":2}"#)?;
            fs::remove_file(&index)?;
            std::os::unix::fs::symlink(root.join("other.json"), &index)?;
            assert_eq!(problem(&game), Some(Problem::IndexUnreadable));
        }
        Ok(())
    }

    /// A storage error says nothing about the files.
    #[cfg(unix)]
    #[test]
    fn a_read_error_is_not_damage() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let t = Temp::new("read");
        let plain = t.0.join("FINAL FANTASY XI");
        loose(&plain);
        let (base, server) = (pooled(&t.home()), profile(&t.home()));
        for (game, blocked) in [
            (plain.clone(), plain.join("VTABLE.DAT")),
            (plain.clone(), plain.join("ROM/0")),
            (plain.clone(), plain.clone()),
            (library::game_path(&base), base.join(".vana-rom-v1.json")),
            (library::game_path(&server), server.join(".vana-rom-v1.json")),
            (library::game_path(&server), t.home().join("Library/objects")),
        ] {
            let mode = fs::metadata(&blocked)?.permissions();
            fs::set_permissions(&blocked, fs::Permissions::from_mode(0))?;
            let found = problem(&game);
            fs::set_permissions(&blocked, mode)?;
            assert_eq!(found, Some(Problem::ReadFailed), "{}", blocked.display());
            assert_eq!(problem(&game), None);
        }
        Ok(())
    }

    #[test]
    fn a_problem_that_passes_is_not_named() {
        let run = |waits: &[u64], bad: usize| {
            let mut looks = 0;
            let found = look_again(waits, || {
                looks += 1;
                (looks <= bad).then_some(looks)
            });
            (found, looks)
        };
        assert_eq!(run(&[1, 1], 0), (None, 1));
        assert_eq!(run(&[1, 1], 1), (None, 2));
        assert_eq!(run(&[1, 1], 9), (Some(3), 3));
        assert!(WORKER.iter().sum::<u64>() <= 500 && UI.iter().sum::<u64>() <= 150);
    }

    #[test]
    fn tables_without_their_files() {
        let t = Temp::new("rom");
        let game = t.0.join("FINAL FANTASY XI");
        write_tables(&game);
        assert_eq!(problem(&game), Some(Problem::FilesMissing));
        // The inner folder of a shared install, copied on its own: nothing says it was shared.
        let copy = library::game_path(&t.home().join("Bases/fresh"));
        write_tables(&copy);
        assert_eq!(problem(&copy), Some(Problem::FilesMissing));
    }

    #[test]
    fn no_tables() -> Result<()> {
        let t = Temp::new("tables");
        let game = t.0.join("FINAL FANTASY XI");
        assert_eq!(problem(&game), Some(Problem::NoTables));
        loose(&game);
        for bytes in [&[][..], &[0; 8], &[11]] {
            fs::write(game.join("VTABLE.DAT"), bytes)?;
            assert_eq!(problem(&game), Some(Problem::NoTables));
        }
        loose(&game);
        fs::remove_file(game.join("FTABLE.DAT"))?;
        assert_eq!(problem(&game), Some(Problem::NoTables));
        Ok(())
    }

    #[test]
    fn texts_are_plain() {
        for p in [
            Problem::Moved,
            Problem::SharedFilesMissing,
            Problem::IndexUnreadable,
            Problem::NewerFormat,
            Problem::FilesMissing,
            Problem::NoTables,
            Problem::ReadFailed,
        ] {
            let text = p.text();
            assert!(text.len() < 170 && text.ends_with('.') && text.matches(". ").count() == 1, "{text}");
            assert!(!["DAT", "TABLE", "index", "profile", "/storage"].iter().any(|w| text.contains(w)), "{text}");
        }
    }
}
