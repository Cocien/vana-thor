//! Why the game files in a folder can't load, in words for the player. Read when a folder is picked and once after a
//! failed load, never while drawing: the file tables, the shared library's index and whether the files the title
//! cannot do without are there. Nothing is hashed and no ROM folder is walked.

use super::{add_new_ids, find, library, tables};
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
}

impl Problem {
    /// What is wrong, then what to do.
    pub fn text(self) -> &'static str {
        match self {
            Self::Moved => {
                "These game files were moved out of the folder they were shared in. Choose the original Game/Vana \
                 folder, or install the game again."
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
        }
    }
}

/// The problem with the "FINAL FANTASY XI" folder `game`, its details in the log. The enabled mod packs count.
pub fn explain(game: &Path) -> Option<Problem> {
    let (problem, detail) = find_problem(game, &crate::config::enabled_mod_dirs())?;
    log::warn!("game files in {}: {problem:?}: {detail}", game.display());
    Some(problem)
}

/// What the title screen cannot open without (GameUiData::load_with).
fn needed() -> Vec<u32> {
    let lobby = super::ui::lobby_file();
    std::iter::once(lobby).chain(super::ui::companions(lobby).iter().copied()).collect()
}

/// The problem and its details, or none for a folder that can load. `packs`: the mod packs on top.
fn find_problem(game: &Path, packs: &[PathBuf]) -> Option<(Problem, String)> {
    let mut entries = match tables(game) {
        Ok(e) if e.iter().any(|e| e.0 != 0) => e,
        Ok(_) => return Some((Problem::NoTables, "no file tables, or empty ones".into())),
        Err(e) => return Some((Problem::NoTables, format!("{e:#}"))),
    };
    let index = match library::Index::open(game) {
        Ok(i) => i,
        Err(e) => {
            let newer = library::newer_index(game);
            return Some((if newer { Problem::NewerFormat } else { Problem::IndexUnreadable }, format!("{e:#}")));
        }
    };
    for pack in packs {
        if let Ok(t) = tables(pack) {
            add_new_ids(&mut entries, &t);
        }
    }
    for id in needed() {
        let Some(&(rom, packed)) = entries.get(id as usize).filter(|e| e.0 != 0) else {
            return Some((Problem::NoTables, format!("file id {id} is not in the tables")));
        };
        let shared = index.path(rom, packed);
        let path = shared.clone().unwrap_or_else(|| super::loose_path(game, rom, packed));
        if path.is_file() {
            continue;
        }
        let detail = format!("{} (file id {id}) is missing", path.display());
        // The stock files decide these two: a pack's copy of a title file does not bring the rest of the game back.
        if library::moved(game) {
            return Some((Problem::Moved, detail));
        }
        if shared.is_none() && library::newer_index(game) {
            return Some((Problem::NewerFormat, detail));
        }
        if !packs.iter().any(|p| pack_has(p, rom, packed)) {
            return Some((if shared.is_some() { Problem::SharedFilesMissing } else { Problem::FilesMissing }, detail));
        }
    }
    None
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
        ] {
            let text = p.text();
            assert!(text.len() < 170 && text.ends_with('.') && text.matches(". ").count() == 1, "{text}");
            assert!(!["DAT", "TABLE", "index", "profile", "/storage"].iter().any(|w| text.contains(w)), "{text}");
        }
    }
}
