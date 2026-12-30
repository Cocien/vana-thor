//! DAT overlays (not retail: XIPivot's job built in). Mods are folders laid out like the game (ROM*/<dir>/<file>.DAT and
//! game-root files), listed highest priority first. An overlaid DAT is rebuilt from the current stock file: its
//! textures (D3s), menu sprite sheets (Msb) and bump maps (Bp) come from the highest-priority mod that has them, and
//! so does each spell record (mgc_) a mod changed; every other chunk stays stock, so SE's updates survive packs made
//! years ago. A file that is not a chunk container is replaced whole. Merged files are cached, keyed by every source's
//! size and time. Beside each build, `<build>.keys` pairs each image a mod replaced with the stock image's content key,
//! so the material pack (material.rs) finds a copy by the stock image it was indexed for.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// Chunk kinds taken from mods (names from FFXiMain's table at 0x103542a8).
const MERGED: [u8; 3] = [0x20, 0x31, 0x5d];
/// File 81's spell records (mgc_, see `actions`): merged record by record, the index being the spell id. Retail reads
/// a spell's jobs and levels from here alone (FUN_1022cde0), so a server that changes them ships this file (XIPivot
/// replaces it whole); a record is taken where the mod's differs from stock and holds that spell, so the spells SE
/// adds since stay stock. A full table copied from an older stock still pins its copy of a spell SE changed since,
/// as XIPivot pins the whole file.
const SPELLS: u8 = 0x49;
const SPELL_SIZE: usize = 100;
/// Hashed into the spell file's merged build key (only that file merges differently since spell records were taken,
/// so every other build keeps its key): bump it when `merge` takes something new from that file.
const MERGE_VERSION: u32 = 2;

pub struct Overlays {
    /// File id -> the mods' copies, highest priority first.
    by_id: HashMap<u32, Vec<PathBuf>>,
    dirs: Vec<PathBuf>,
    cache: PathBuf,
    /// Builds whose stock keys went to material.rs in this process.
    keyed: std::sync::Mutex<std::collections::HashSet<String>>,
}

impl Overlays {
    /// Every ROM*/<dir>/<file>.DAT of the mods that the tables know (`ids`: (rom, dir << 7 | file) -> id).
    pub fn scan(dirs: &[PathBuf], ids: &HashMap<(u8, u16), u32>, cache: PathBuf) -> Self {
        let mut by_id: HashMap<u32, Vec<PathBuf>> = HashMap::new();
        let mut unknown = 0;
        for dir in dirs {
            let Ok(roms) = std::fs::read_dir(dir) else { continue };
            for rom in roms.flatten() {
                let name = rom.file_name().to_string_lossy().to_ascii_uppercase();
                let Some(n) =
                    name.strip_prefix("ROM").and_then(|s| if s.is_empty() { Some(1u8) } else { s.parse().ok() })
                else {
                    continue;
                };
                let Ok(subs) = std::fs::read_dir(rom.path()) else { continue };
                for sub in subs.flatten() {
                    let Some(d) = sub.file_name().to_str().and_then(|s| s.parse::<u16>().ok()) else { continue };
                    let Ok(files) = std::fs::read_dir(sub.path()) else { continue };
                    for f in files.flatten() {
                        let fname = f.file_name().to_string_lossy().to_ascii_uppercase();
                        let Some(file) = fname.strip_suffix(".DAT").and_then(|s| s.parse::<u16>().ok()) else {
                            continue;
                        };
                        match ids.get(&(n, d << 7 | file)) {
                            Some(&id) => by_id.entry(id).or_default().push(f.path()),
                            None => unknown += 1,
                        }
                    }
                }
            }
        }
        log::info!(
            "overlays: {} mods, {} files overlaid, {unknown} files at paths the game has no id for",
            dirs.len(),
            by_id.len()
        );
        Self { by_id, dirs: dirs.to_vec(), cache, keyed: Default::default() }
    }

    pub fn has(&self, id: u32) -> bool {
        self.by_id.contains_key(&id)
    }

    /// A game-root file (cursors and the like) from the highest-priority mod that has it.
    pub fn root_file(&self, name: &str) -> Option<PathBuf> {
        self.dirs.iter().map(|d| d.join(name)).find(|p| p.is_file())
    }

    /// The file to read for `id`: a merged build in the cache, a mod's whole file, or None (stock).
    pub fn resolve(&self, id: u32, stock: &Path) -> Option<PathBuf> {
        let mods = self.by_id.get(&id)?;
        // A file only the packs have (an id their tables add): nothing to merge into.
        if !stock.is_file() {
            return mods.first().cloned();
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        if id == super::actions::FILE {
            MERGE_VERSION.hash(&mut h);
        }
        for p in std::iter::once(stock).chain(mods.iter().map(PathBuf::as_path)) {
            p.hash(&mut h);
            let m = std::fs::metadata(p).ok()?;
            (m.len(), m.modified().ok()).hash(&mut h);
        }
        let stem = format!("{id}-{:016x}", h.finish());
        let out = self.cache.join(format!("{stem}.DAT"));
        if out.is_file() {
            self.stock_keys(&out, stock, None);
            return Some(out);
        }
        let stock_bytes = std::fs::read(stock).ok()?;
        let mod_bytes: Vec<Vec<u8>> = mods.iter().filter_map(|p| std::fs::read(p).ok()).collect();
        let Some(merged) = merge(&stock_bytes, &mod_bytes) else {
            // Not chunk containers: the highest-priority mod's file as it is.
            return mods.first().cloned();
        };
        let _ = std::fs::create_dir_all(&self.cache);
        self.prune(id, &stem);
        // A name of this writer's: threads or clients building the same file never share one.
        static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = self.cache.join(format!("{stem}.{}-{n}.tmp", std::process::id()));
        if std::fs::write(&tmp, &merged).and_then(|_| std::fs::rename(&tmp, &out)).is_err() {
            let _ = std::fs::remove_file(&tmp);
            // Another writer may have put it in place first.
            return if out.is_file() { Some(out) } else { mods.first().cloned() };
        }
        self.stock_keys(&out, stock, Some((&stock_bytes, &merged)));
        Some(out)
    }

    /// Hands a build's stock keys (`build_keys`) to material.rs, once a process, while a material pack is open.
    fn stock_keys(&self, build: &Path, stock: &Path, bytes: Option<(&[u8], &[u8])>) {
        use crate::lock::Locked;
        if !crate::material::available() {
            return;
        }
        let stem = build.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if self.keyed.locked().contains(&stem) {
            return;
        }
        let Some(pairs) = build_keys(build, stock, bytes) else { return };
        crate::material::add_stock_keys(&pairs);
        self.keyed.locked().insert(stem);
    }

    /// Older builds of `id` go but the newest other one (another config's, a client running beside this one, may still
    /// read it), never this build's (`stem`; another thread may be writing it); a temporary file left 10 min goes.
    fn prune(&self, id: u32, stem: &str) {
        let Ok(rd) = std::fs::read_dir(&self.cache) else { return };
        let prefix = format!("{id}-");
        let mut builds = Vec::new();
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            // A build's keys go with the build.
            if !name.starts_with(&prefix)
                || (name.starts_with(stem) && name.ends_with(".DAT"))
                || name.ends_with(".keys")
            {
                continue;
            }
            let age = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
            if name.ends_with(".tmp") {
                if age.is_some_and(|a| a.as_secs() > 600) {
                    let _ = std::fs::remove_file(e.path());
                }
            } else {
                builds.push((age.unwrap_or_default(), e.path()));
            }
        }
        builds.sort();
        for (_, p) in builds.into_iter().skip(1) {
            let _ = std::fs::remove_file(p.with_extension("keys"));
            let _ = std::fs::remove_file(p);
        }
    }
}

/// A chunk's whole bytes (header included) and its match key.
struct Raw<'a> {
    bytes: &'a [u8],
    kind: u8,
    key: (Vec<[u8; 4]>, [u8; 4], u8, Vec<u8>, usize),
}

/// Chunks with keys: the folder path, the 4cc, the kind, a texture's name (D3s data + 1, 16 bytes: what the game
/// looks textures up by) and the n-th such chunk. None when it is not a well-formed chunk container.
fn raw(b: &[u8]) -> Option<Vec<Raw<'_>>> {
    let (mut out, mut at, mut stack) = (Vec::new(), 0, Vec::new());
    let mut seen: HashMap<(Vec<[u8; 4]>, [u8; 4], u8, Vec<u8>), usize> = HashMap::new();
    while at < b.len() {
        let w = u32::from_le_bytes(b.get(at + 4..at + 8)?.try_into().ok()?);
        let size = ((w >> 7) & 0x7ffff) as usize * 16;
        if size < 16 || at + size > b.len() {
            return None;
        }
        let (name, kind) = (b[at..at + 4].try_into().ok()?, (w & 0x7f) as u8);
        if kind == 1 {
            stack.push(name);
        }
        let tex =
            if kind == 0x20 { b.get(at + 17..at + 33).map(<[u8]>::to_vec).unwrap_or_default() } else { Vec::new() };
        let k = (stack.clone(), name, kind, tex);
        let n = seen.entry(k.clone()).or_default();
        *n += 1;
        out.push(Raw { bytes: &b[at..at + size], kind, key: (k.0, k.1, k.2, k.3, *n) });
        if kind == 0 {
            stack.pop();
        }
        at += size;
    }
    Some(out)
}

/// (the build's image content key, the stock image's) for each image a mod replaced in `merged` (dat::zone::Texture::
/// content_key over both as the loaders parse them).
pub fn image_stock_keys(stock: &[u8], merged: &[u8]) -> Vec<(u64, u64)> {
    let (Some(base), Some(built)) = (raw(stock), raw(merged)) else { return Vec::new() };
    let stock_images: HashMap<_, &[u8]> = base.iter().filter(|c| c.kind == 0x20).map(|c| (&c.key, c.bytes)).collect();
    let key = |b: &[u8]| super::zone::parse_img(&b[16..]).ok().map(|t| t.content_key());
    built
        .iter()
        .filter(|c| c.kind == 0x20)
        .filter_map(|c| {
            let s = stock_images.get(&c.key).filter(|s| **s != c.bytes)?;
            Some((key(c.bytes)?, key(s)?))
        })
        .collect()
}

/// A build's stock keys: from `<build>.keys`, else worked out from the stock file and the build (`bytes` when just
/// merged; a build cached before the keys were kept) and saved there. None when the files cannot be read.
fn build_keys(build: &Path, stock: &Path, bytes: Option<(&[u8], &[u8])>) -> Option<Vec<(u64, u64)>> {
    let path = build.with_extension("keys");
    if let Some(p) = std::fs::read(&path).ok().and_then(|b| read_keys(&b)) {
        return Some(p);
    }
    let read;
    let (s, m) = match bytes {
        Some(b) => b,
        None => {
            read = (std::fs::read(stock).ok()?, std::fs::read(build).ok()?);
            (&read.0[..], &read.1[..])
        }
    };
    let p = image_stock_keys(s, m);
    static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_extension(format!("keys.{}-{n}.tmp", std::process::id()));
    if std::fs::write(&tmp, write_keys(&p)).and_then(|_| std::fs::rename(&tmp, &path)).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    Some(p)
}

/// `<build>.keys`: u64 pairs, little-endian.
fn write_keys(pairs: &[(u64, u64)]) -> Vec<u8> {
    pairs.iter().flat_map(|(a, b)| a.to_le_bytes().into_iter().chain(b.to_le_bytes())).collect()
}

fn read_keys(b: &[u8]) -> Option<Vec<(u64, u64)>> {
    if !b.len().is_multiple_of(16) {
        return None;
    }
    let u = |w: &[u8]| u64::from_le_bytes(w.try_into().unwrap());
    Some(b.as_chunks::<16>().0.iter().map(|e| (u(&e[..8]), u(&e[8..]))).collect())
}

/// A D3s chunk holds its image: a sane size and at least half a byte a pixel (DXT1's) after the 57-byte header. A
/// broken one (a size field wrapped past 8 MB left an 80-byte stub in our pack) is passed over, so the next mod's
/// or the stock image stays.
fn image_ok(chunk: &[u8]) -> bool {
    let p = chunk.get(16..).unwrap_or_default();
    let (Some(w), Some(h)) = (p.get(21..25), p.get(25..29)) else { return false };
    let (w, h) =
        (u32::from_le_bytes(w.try_into().unwrap()) as usize, u32::from_le_bytes(h.try_into().unwrap()) as usize);
    (1..=4096).contains(&w) && (1..=4096).contains(&h) && p.len() >= 57 + w * h / 2
}

/// The stock file with the mods' D3s / Msb / Bp chunks in place of stock ones of the same key, and their changed
/// spell records in place of stock's; `mods` highest priority first. Chunks a mod has that stock lacks are left out
/// (the stock file was restructured since).
pub fn merge(stock: &[u8], mods: &[Vec<u8>]) -> Option<Vec<u8>> {
    let base = raw(stock)?;
    let parsed: Vec<Vec<Raw>> = mods.iter().map(|m| raw(m)).collect::<Option<_>>()?;
    let mut take: HashMap<&(Vec<[u8; 4]>, [u8; 4], u8, Vec<u8>, usize), &[u8]> = HashMap::new();
    let mut spells: HashMap<&(Vec<[u8; 4]>, [u8; 4], u8, Vec<u8>, usize), Vec<&[u8]>> = HashMap::new();
    for m in parsed.iter().rev() {
        for c in m.iter() {
            if c.kind == SPELLS {
                spells.entry(&c.key).or_default().push(c.bytes);
            } else if MERGED.contains(&c.kind) && (c.kind != 0x20 || image_ok(c.bytes)) {
                take.insert(&c.key, c.bytes);
            }
        }
    }
    let mut out = Vec::with_capacity(stock.len());
    for c in &base {
        if let Some(ms) = spells.get(&c.key).filter(|_| c.kind == SPELLS) {
            out.extend_from_slice(&spell_records(c.bytes, ms));
            continue;
        }
        out.extend_from_slice(take.get(&c.key).copied().filter(|_| MERGED.contains(&c.kind)).unwrap_or(c.bytes));
    }
    Some(out)
}

/// A stock spell chunk (header included) with each record that a mod's chunk changes taken from it; `mods` lowest
/// priority first, so the highest one's change wins. A mod's record is taken only when it holds the spell of its
/// index: an empty one (a slot SE filled since, or one `slim` cleared) leaves stock's. Records past either chunk's end
/// stay as they are.
fn spell_records(stock: &[u8], mods: &[&[u8]]) -> Vec<u8> {
    let mut out = stock.to_vec();
    let n = (stock.len() - 16) / SPELL_SIZE;
    for m in mods {
        for k in 1..n.min((m.len() - 16) / SPELL_SIZE) {
            let at = 16 + k * SPELL_SIZE;
            let r = &m[at..at + SPELL_SIZE];
            if r != &stock[at..at + SPELL_SIZE] && spell_id(r) == k {
                out[at..at + SPELL_SIZE].copy_from_slice(r);
            }
        }
    }
    out
}

/// A masked spell record's id (+0).
fn spell_id(r: &[u8]) -> usize {
    let mut r = r.to_vec();
    super::actions::unmask(&mut r);
    u16::from_le_bytes([r[0], r[1]]) as usize
}

/// A pack's spell chunk with every record stock has the same (and the padding) zeroed, so no stock data goes out with
/// it; `merge` passes the empty records over. None when no record differs.
fn slim_spells(stock: &[u8], full: &[u8]) -> Option<Vec<u8>> {
    let mut out = full.to_vec();
    out[16..].fill(0);
    let mut changed = false;
    for k in 0..(full.len() - 16) / SPELL_SIZE {
        let at = 16 + k * SPELL_SIZE;
        let r = &full[at..at + SPELL_SIZE];
        if stock.get(at..at + SPELL_SIZE).is_none_or(|b| b != r) {
            out[at..at + SPELL_SIZE].copy_from_slice(r);
            changed = true;
        }
    }
    changed.then_some(out)
}

/// A pack's `full` copy of a stock file cut to what `merge` takes from it: the D3s chunks that differ from stock's of
/// the same key and the spell chunk's changed records (`slim_spells`), inside the folder markers that key them. Also
/// the number of those chunks kept.
pub fn slim(stock: &[u8], full: &[u8]) -> Option<(Vec<u8>, usize)> {
    let base: HashMap<_, &[u8]> = raw(stock)?.into_iter().map(|c| (c.key, c.bytes)).collect();
    let (mut out, mut kept) = (Vec::new(), 0);
    for c in raw(full)? {
        if c.kind == SPELLS {
            if let Some(s) = base.get(&c.key).and_then(|b| slim_spells(b, c.bytes)) {
                kept += 1;
                out.extend_from_slice(&s);
            }
            continue;
        }
        let keep = match c.kind {
            0 | 1 => true,
            0x20 => image_ok(c.bytes) && base.get(&c.key).is_some_and(|b| *b != c.bytes),
            _ => false,
        };
        if keep {
            kept += (c.kind == 0x20) as usize;
            out.extend_from_slice(c.bytes);
        }
    }
    Some((out, kept))
}

#[cfg(test)]
mod tests {
    use super::{Overlays, merge, slim};

    fn chunk(name: &[u8; 4], kind: u8, data: &[u8]) -> Vec<u8> {
        let size = (16 + data.len()).div_ceil(16) * 16;
        let mut c = name.to_vec();
        c.extend_from_slice(&(kind as u32 | ((size / 16) as u32) << 7).to_le_bytes());
        c.extend_from_slice(&[0; 8]);
        c.extend_from_slice(data);
        c.resize(size, 0);
        c
    }

    /// Textures come from the mods (the higher one first), a mod's stale model does not.
    #[test]
    fn textures_only_highest_first() {
        let tex = |n: u8| {
            let mut d = vec![0u8; 64];
            d[1..5].copy_from_slice(b"tex1");
            d[21..25].copy_from_slice(&1u32.to_le_bytes());
            d[25..29].copy_from_slice(&1u32.to_le_bytes());
            d[30] = n;
            d
        };
        let stock = [
            chunk(b"fold", 1, &[]),
            chunk(b"img1", 0x20, &tex(1)),
            chunk(b"mdl1", 0x2e, &[1; 16]),
            chunk(b"end\0", 0, &[]),
        ]
        .concat();
        let low = [
            chunk(b"fold", 1, &[]),
            chunk(b"img1", 0x20, &tex(2)),
            chunk(b"mdl1", 0x2e, &[9; 16]),
            chunk(b"end\0", 0, &[]),
        ]
        .concat();
        let high = [chunk(b"fold", 1, &[]), chunk(b"img1", 0x20, &tex(3)), chunk(b"end\0", 0, &[])].concat();
        let m = merge(&stock, &[high.clone(), low]).unwrap();
        let expect = [
            chunk(b"fold", 1, &[]),
            chunk(b"img1", 0x20, &tex(3)),
            chunk(b"mdl1", 0x2e, &[1; 16]),
            chunk(b"end\0", 0, &[]),
        ]
        .concat();
        assert_eq!(m, expect);
        assert!(merge(b"not a dat", &[high]).is_none());
    }

    /// A build's `.keys` file reads back as written; a cut one is refused (worked out again).
    #[test]
    fn stock_keys_file() {
        let pairs = [(1u64, 2u64), (u64::MAX, 7)];
        let b = super::write_keys(&pairs);
        assert_eq!(super::read_keys(&b).unwrap(), pairs);
        assert!(super::read_keys(&b[..20]).is_none());
        assert!(super::image_stock_keys(b"not a dat", b"not a dat").is_empty());
    }

    /// A build cached without `.keys` gets them from the stock file and the build, saved beside it and read back from
    /// there after; pruning the build takes its keys too.
    #[test]
    fn cached_build_gets_keys() {
        let dir = std::env::temp_dir().join(format!("vana-overlay-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let img = |v: u8| {
            let mut d = vec![0u8; 57];
            d[0] = 0x01;
            d[1..5].copy_from_slice(b"tex1");
            d[21..25].copy_from_slice(&1u32.to_le_bytes());
            d[25..29].copy_from_slice(&1u32.to_le_bytes());
            d[31] = 32;
            d.extend_from_slice(&[v, v, v, 255]);
            chunk(b"img1", 0x20, &d)
        };
        let (stock, hd) = (dir.join("stock.DAT"), dir.join("hd.DAT"));
        std::fs::write(&stock, img(1)).unwrap();
        std::fs::write(&hd, img(2)).unwrap();
        let o = Overlays {
            by_id: [(7, vec![hd.clone()])].into(),
            dirs: Vec::new(),
            cache: dir.join("cache"),
            keyed: Default::default(),
        };
        let build = o.resolve(7, &stock).unwrap();
        let keys = build.with_extension("keys");
        let _ = std::fs::remove_file(&keys);
        let want = super::image_stock_keys(&std::fs::read(&stock).unwrap(), &std::fs::read(&build).unwrap());
        assert_eq!(want.len(), 1);
        assert_eq!(super::build_keys(&build, &stock, None).unwrap(), want);
        assert_eq!(super::read_keys(&std::fs::read(&keys).unwrap()).unwrap(), want);
        // Read back, not worked out again.
        std::fs::write(&keys, super::write_keys(&[(5, 6)])).unwrap();
        assert_eq!(super::build_keys(&build, &stock, None).unwrap(), [(5, 6)]);
        // A newer build of the same file: the older one and its keys go once a third replaces them.
        o.prune(7, "7-0000000000000000");
        let builds = |ext: &str| {
            std::fs::read_dir(dir.join("cache"))
                .unwrap()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(ext))
                .count()
        };
        assert_eq!((builds(".DAT"), builds(".keys")), (1, 1), "the newest other build stays with its keys");
        let newer = dir.join("cache/7-1111111111111111.DAT");
        std::fs::copy(&build, &newer).unwrap();
        // Times set apart: a tie would leave which build is newer to the file system's clock.
        let now = std::time::SystemTime::now();
        let at =
            |p: &std::path::Path, t| std::fs::File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
        at(&build, now - std::time::Duration::from_secs(60));
        at(&newer, now);
        o.prune(7, "7-0000000000000000");
        assert_eq!(builds(".keys"), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A mod's image too small for its size is passed over: the next mod's (or stock) stays.
    #[test]
    fn broken_image_skipped() {
        let tex = |n: u8, w: u32, h: u32, len: usize| {
            let mut d = vec![0u8; len];
            d[1..5].copy_from_slice(b"tex1");
            d[21..25].copy_from_slice(&w.to_le_bytes());
            d[25..29].copy_from_slice(&h.to_le_bytes());
            d[30] = n;
            d
        };
        let stock = [chunk(b"img1", 0x20, &tex(1, 8, 8, 57 + 32))].concat();
        let low = [chunk(b"img1", 0x20, &tex(2, 16, 16, 57 + 128))].concat();
        let high = [chunk(b"img1", 0x20, &tex(3, 2048, 4096, 80))].concat();
        assert_eq!(merge(&stock, &[high.clone(), low.clone()]).unwrap(), low);
        assert_eq!(merge(&stock, &[high]).unwrap(), stock);
    }

    /// Two configs (other mods) and several threads resolving one id over one cache each read their build whole.
    #[test]
    fn shared_cache_builds_stay_readable() {
        let dir = std::env::temp_dir().join(format!("vana-overlay-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tex = |n: u8| {
            let mut d = vec![0u8; 4096];
            d[1..5].copy_from_slice(b"tex1");
            d[21..25].copy_from_slice(&1u32.to_le_bytes());
            d[25..29].copy_from_slice(&1u32.to_le_bytes());
            d[30] = n;
            d
        };
        let file = |name: &str, n: u8| {
            let p = dir.join(name);
            std::fs::write(&p, [chunk(b"img1", 0x20, &tex(n)), chunk(b"end\0", 0, &[])].concat()).unwrap();
            p
        };
        let (stock, a, b) = (file("stock.DAT", 1), file("a.DAT", 2), file("b.DAT", 3));
        let cache = dir.join("cache");
        let config = |m: &std::path::Path| Overlays {
            by_id: [(7, vec![m.to_path_buf()])].into(),
            dirs: Vec::new(),
            cache: cache.clone(),
            keyed: Default::default(),
        };
        let want = |m: &std::path::Path| merge(&std::fs::read(&stock).unwrap(), &[std::fs::read(m).unwrap()]).unwrap();
        std::thread::scope(|s| {
            for k in 0..8 {
                let m = if k % 2 == 0 { &a } else { &b };
                let (o, want, stock) = (config(m), want(m), &stock);
                s.spawn(move || {
                    for _ in 0..40 {
                        let p = o.resolve(7, stock).unwrap();
                        assert_eq!(std::fs::read(&p).unwrap(), want);
                    }
                });
            }
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A slim copy drops the stock chunks and the unchanged images, and merges to the same bytes as the full one.
    #[test]
    fn slim_merges_the_same() {
        let tex = |name: &[u8; 4], n: u8| {
            let mut d = vec![0u8; 64];
            d[1..5].copy_from_slice(name);
            d[21..25].copy_from_slice(&1u32.to_le_bytes());
            d[25..29].copy_from_slice(&1u32.to_le_bytes());
            d[30] = n;
            d
        };
        let stock = [
            chunk(b"fold", 1, &[]),
            chunk(b"img1", 0x20, &tex(b"tex1", 1)),
            chunk(b"img2", 0x20, &tex(b"tex2", 1)),
            chunk(b"mdl1", 0x2e, &[1; 16]),
            chunk(b"end\0", 0, &[]),
        ]
        .concat();
        let full = [
            chunk(b"fold", 1, &[]),
            chunk(b"img1", 0x20, &tex(b"tex1", 7)),
            chunk(b"img2", 0x20, &tex(b"tex2", 1)),
            chunk(b"mdl1", 0x2e, &[1; 16]),
            chunk(b"end\0", 0, &[]),
        ]
        .concat();
        let (s, kept) = slim(&stock, &full).unwrap();
        assert_eq!(kept, 1);
        assert_eq!(
            s,
            [chunk(b"fold", 1, &[]), chunk(b"img1", 0x20, &tex(b"tex1", 7)), chunk(b"end\0", 0, &[])].concat()
        );
        assert_eq!(merge(&stock, &[s]).unwrap(), merge(&stock, &[full]).unwrap());
    }

    /// A masked spell record for slot `id` (bytes 2, 11 and 12 zero: every other byte rotated right by one), `mark`
    /// at +0x20; id 0 is an empty slot.
    fn spell(id: u16, mark: u8) -> Vec<u8> {
        let mut r = [0u8; 100];
        r[0..2].copy_from_slice(&id.to_le_bytes());
        r[0x20] = mark;
        r.iter().map(|b| b.rotate_right(1)).collect()
    }

    /// A spell chunk + a model chunk; `marks[k]` is slot k's record (None empty), slot 0 always empty.
    fn spell_file(marks: &[Option<u8>], model: u8) -> Vec<u8> {
        let rs: Vec<u8> = std::iter::once(spell(0, 0))
            .chain(marks.iter().enumerate().map(|(k, m)| m.map_or(spell(0, 0), |m| spell(k as u16 + 1, m))))
            .flatten()
            .collect();
        [chunk(b"mgc_", 0x49, &rs), chunk(b"mdl1", 0x2e, &[model; 16]), chunk(b"end\0", 0, &[])].concat()
    }

    /// Spell records (chunk 0x49, 100 bytes each) are taken one by one where a mod changed them: the higher mod wins
    /// a record both change, a record no mod changes stays stock, a mod's short chunk (made before SE added spells)
    /// leaves the new ones stock, an empty slot in a mod (filled by SE since) leaves stock's, and the rest of the file
    /// stays stock. A slim copy holds only the changed records and merges the same.
    #[test]
    fn spell_records_merged_one_by_one() {
        let (a, b, c, d) = (Some(1), Some(2), Some(3), Some(4));
        let stock = spell_file(&[a, b, c, d, a], 1);
        let low = spell_file(&[Some(7), b, Some(8), d, None], 9);
        let high = spell_file(&[a, b, Some(9)], 9);
        let both = spell_file(&[Some(7), b, Some(9), d, a], 1);
        assert_eq!(merge(&stock, &[high.clone(), low.clone()]).unwrap(), both);
        assert_eq!(merge(&stock, std::slice::from_ref(&high)).unwrap(), spell_file(&[a, b, Some(9), d, a], 1));
        let (s, kept) = slim(&stock, &low).unwrap();
        assert_eq!(kept, 1);
        let at = s.windows(4).position(|w| w == b"mgc_").unwrap() + 16;
        for k in 0..6 {
            let (st, lo) = (&stock[16 + k * 100..16 + (k + 1) * 100], &low[16 + k * 100..16 + (k + 1) * 100]);
            let r = &s[at + k * 100..at + (k + 1) * 100];
            if st == lo {
                assert!(r.iter().all(|&b| b == 0), "slot {k}: stock's record zeroed");
            } else {
                assert_eq!(r, lo, "slot {k}: the pack's record kept");
            }
        }
        assert_eq!(merge(&stock, &[s]).unwrap(), merge(&stock, &[low]).unwrap());
        assert_eq!(slim(&stock, &stock).unwrap().1, 0);
    }

    /// A merged build of the spell file cached before the merge took spell records (a key without MERGE_VERSION) is
    /// not read again; another file's build keeps its key and is.
    #[test]
    fn older_merge_builds_not_reused() {
        use std::hash::{Hash, Hasher};
        let dir = std::env::temp_dir().join(format!("vana-overlay-ver-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("cache")).unwrap();
        let (stock, pack) = (dir.join("stock.DAT"), dir.join("pack.DAT"));
        std::fs::write(&stock, spell_file(&[Some(1), Some(2)], 1)).unwrap();
        std::fs::write(&pack, spell_file(&[Some(5), Some(2)], 1)).unwrap();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for p in [&stock, &pack] {
            p.as_path().hash(&mut h);
            let m = std::fs::metadata(p).unwrap();
            (m.len(), m.modified().ok()).hash(&mut h);
        }
        let key = h.finish();
        let spells = super::super::actions::FILE;
        let old = dir.join("cache").join(format!("{spells}-{key:016x}.DAT"));
        let other = dir.join("cache").join(format!("7-{key:016x}.DAT"));
        // The spell file's old build is stale (stock's bytes); the other file's is what its merge makes.
        std::fs::write(&old, std::fs::read(&stock).unwrap()).unwrap();
        let merged = merge(&std::fs::read(&stock).unwrap(), &[std::fs::read(&pack).unwrap()]).unwrap();
        std::fs::write(&other, &merged).unwrap();
        let o = Overlays {
            by_id: [(spells, vec![pack.clone()]), (7, vec![pack.clone()])].into(),
            dirs: Vec::new(),
            cache: dir.join("cache"),
            keyed: Default::default(),
        };
        let p = o.resolve(spells, &stock).unwrap();
        assert_ne!(p, old);
        assert_eq!(std::fs::read(&p).unwrap(), spell_file(&[Some(5), Some(2)], 1));
        assert_eq!(o.resolve(7, &stock).unwrap(), other);
        assert_eq!(std::fs::read(&other).unwrap(), merged);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
