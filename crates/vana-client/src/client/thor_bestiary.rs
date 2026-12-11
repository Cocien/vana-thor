//! What this character has seen and defeated, per monster kind.
//!
//! A kind is a name in a zone. Seen means it was in the entity list or on Wide Scan. Defeated means
//! a defeat message for that mob, from you, your party, or your pet. The record sits beside the
//! config, one file per character.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::World;
use super::gmdata::{self, Catalog};

const KIND_CAP: usize = 4096;
const NAME_CAP: usize = 48;
const FILE_CAP: u64 = 512 * 1024;
const SAVE_GAP: Duration = Duration::from_secs(1);

/// Defeat messages the loot tracker treats as a kill (6, 20, 97).
pub fn counts_kill(ours: bool, mob: bool, message: u16) -> bool {
    ours && mob && matches!(message, 6 | 20 | 97)
}

/// A monster in the entity list counts as seen. A player or NPC does not.
pub fn from_entity(mob: bool) -> bool {
    mob
}

/// Wide Scan kind 2 is a monster.
pub fn from_scan(kind: u8) -> bool {
    kind == 2
}

#[derive(Clone, Debug, PartialEq)]
struct Kind {
    zone: u16,
    name: String,
    defeats: u32,
    first: String,
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    kinds: Vec<Kind>,
    dirty: bool,
    seq: u64,
    who: String,
    path: PathBuf,
    saved_at: Option<Instant>,
}

impl Book {
    pub fn generation(&self) -> u64 {
        self.seq
    }

    pub fn seen(&self, zone: u16, name: &str) -> bool {
        self.find(zone, name).is_some()
    }

    pub fn defeats(&self, zone: u16, name: &str) -> u32 {
        self.find(zone, name).map(|k| k.defeats).unwrap_or(0)
    }

    pub fn seen_count(&self) -> usize {
        self.kinds.len()
    }

    pub fn defeated_count(&self) -> usize {
        self.kinds.iter().filter(|k| k.defeats > 0).count()
    }

    fn find(&self, zone: u16, name: &str) -> Option<&Kind> {
        self.kinds.iter().find(|k| k.zone == zone && k.name.eq_ignore_ascii_case(name))
    }

    fn find_mut(&mut self, zone: u16, name: &str) -> Option<&mut Kind> {
        self.kinds.iter_mut().find(|k| k.zone == zone && k.name.eq_ignore_ascii_case(name))
    }

    /// Records a kind that was on screen or on Wide Scan. A bad name is ignored.
    /// A kind already recorded does not allocate.
    pub fn see(&mut self, zone: u16, name: &str) {
        let name = name.trim();
        if !name_ok(name) || self.find(zone, name).is_some() || self.kinds.len() >= KIND_CAP {
            return;
        }
        self.kinds.push(Kind { zone, name: name.to_string(), defeats: 0, first: String::new() });
        self.dirty = true;
        self.seq = self.seq.wrapping_add(1);
    }

    /// A kill of a kind we accept. The first one keeps its date.
    pub fn defeat(&mut self, zone: u16, name: &str, date: &str) {
        let name = name.trim();
        if !name_ok(name) {
            return;
        }
        if self.find(zone, name).is_none() {
            self.see(zone, name);
        }
        let Some(kind) = self.find_mut(zone, name) else { return };
        kind.defeats = kind.defeats.saturating_add(1);
        if kind.first.is_empty() {
            kind.first = date.chars().filter(|c| c.is_ascii_digit() || *c == '-').take(10).collect();
        }
        self.dirty = true;
        self.seq = self.seq.wrapping_add(1);
    }

    /// One made-up battle event. Another party's kill (`ours` false) does not count.
    pub fn apply(&mut self, zone: u16, name: &str, ours: bool, mob: bool, message: u16, date: &str) {
        if counts_kill(ours, mob && !name.is_empty(), message) {
            self.defeat(zone, name, date);
        }
    }
}

fn name_ok(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= NAME_CAP && !name.chars().any(|c| c.is_control() || c == '\t')
}

/// `who` is `clean(world)-clean(name)`. Compared without building a new string.
fn who_matches(who: &str, world: &str, name: &str) -> bool {
    let Some(rest) = eat_alnum(who, world) else { return false };
    let Some(rest) = rest.strip_prefix('-') else { return false };
    eat_alnum(rest, name) == Some("")
}

fn eat_alnum<'a>(mut rest: &'a str, raw: &str) -> Option<&'a str> {
    for c in raw.chars().filter(|c| c.is_ascii_alphanumeric()) {
        let mut chars = rest.chars();
        if chars.next() != Some(c) {
            return None;
        }
        rest = chars.as_str();
    }
    Some(rest)
}

fn clean_key(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// `thor-bestiary/{world}-{character}.txt` beside the config file.
pub fn record_path(world: &str, name: &str) -> PathBuf {
    let parent = crate::config::config_path().parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    parent.join("thor-bestiary").join(format!("{}-{}.txt", clean_key(world), clean_key(name)))
}

pub fn load_at(path: &Path) -> Book {
    let Ok(meta) = std::fs::metadata(path) else { return Book::default() };
    if !meta.is_file() || meta.len() > FILE_CAP {
        return Book::default();
    }
    let Ok(text) = std::fs::read_to_string(path) else { return Book::default() };
    parse(&text)
}

pub fn parse(text: &str) -> Book {
    let mut book = Book::default();
    let mut header = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !header {
            if line != "V1" {
                return Book::default();
            }
            header = true;
            continue;
        }
        let mut cols = line.split('\t');
        if cols.next() != Some("S") {
            continue;
        }
        let Ok(zone) = cols.next().unwrap_or("").parse::<u16>() else { continue };
        let name = cols.next().unwrap_or("");
        let defeats: u32 = cols.next().unwrap_or("0").parse().unwrap_or(0);
        let first = cols.next().unwrap_or("");
        if cols.next().is_some() {
            continue;
        }
        book.see(zone, name);
        if defeats > 0 {
            if let Some(kind) = book.find_mut(zone, name) {
                kind.defeats = defeats;
                kind.first = first.chars().filter(|c| c.is_ascii_digit() || *c == '-').take(10).collect();
            }
        }
    }
    book.dirty = false;
    book
}

pub fn save_at(path: &Path, book: &Book) -> bool {
    let Some(parent) = path.parent() else { return false };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let mut text = String::from("V1\n");
    for kind in &book.kinds {
        text.push_str(&format!("S\t{}\t{}\t{}\t{}\n", kind.zone, kind.name, kind.defeats, kind.first));
    }
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    if std::fs::write(&tmp, text).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

fn today() -> String {
    let unix = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    match crate::dat::msgfmt::earth_parts(unix) {
        Some(p) => format!("{:04}-{:02}-{:02}", p[0], p[1], p[2]),
        None => String::new(),
    }
}

fn ours(w: &World, actor: u32, actor_index: u16) -> bool {
    if actor == w.my_id {
        return true;
    }
    if w.my_pet != 0 && actor_index == w.my_pet {
        return true;
    }
    w.party.party().any(|m| m.id == actor)
}

/// Loads this character's file once. A kill that arrives before the first look must not write an
/// empty book over the saved record.
fn ensure_loaded(w: &mut World) {
    if w.name.is_empty() || who_matches(&w.bestiary.who, &w.world_name, &w.name) {
        return;
    }
    if w.bestiary.dirty && !w.bestiary.path.as_os_str().is_empty() {
        let path = w.bestiary.path.clone();
        let _ = save_at(&path, &w.bestiary);
    }
    let path = record_path(&w.world_name, &w.name);
    let mut loaded = load_at(&path);
    loaded.who = format!("{}-{}", clean_key(&w.world_name), clean_key(&w.name));
    loaded.path = path;
    w.bestiary = loaded;
}

/// Seen mobs in this zone, from the entity list and Wide Scan. Saves at most once a second.
/// A kind already in the book does not allocate.
pub fn observe(w: &mut World) {
    if w.name.is_empty() {
        return;
    }
    ensure_loaded(w);
    if w.pos_zone == 0 {
        return;
    }
    let zone = w.pos_zone;
    let mut book = std::mem::take(&mut w.bestiary);
    for e in w.entities.values() {
        if from_entity(e.mob) {
            book.see(zone, &e.name);
        }
    }
    for e in w.scan.entries.values() {
        if from_scan(e.kind) {
            book.see(zone, &e.name);
        }
    }
    if book.dirty {
        let path = book.path.clone();
        flush(&mut book, &path, Instant::now(), false);
    }
    w.bestiary = book;
}

fn flush(book: &mut Book, path: &Path, now: Instant, force: bool) {
    if !book.dirty {
        return;
    }
    if !force && book.saved_at.is_some_and(|t| now.saturating_duration_since(t) < SAVE_GAP) {
        return;
    }
    if save_at(path, book) {
        book.dirty = false;
        book.saved_at = Some(now);
    }
}

/// A defeat message. The target has to still be a named mob. Another party's actor does not count.
pub fn on_battle(w: &mut World, actor: u32, actor_index: u16, target: u32, message: u16) {
    if !matches!(message, 6 | 20 | 97) || w.name.is_empty() {
        return;
    }
    let Some(name) = w.entities.get(&target).filter(|e| e.mob && !e.name.is_empty()).map(|e| e.name.clone()) else {
        return;
    };
    if !ours(w, actor, actor_index) {
        return;
    }
    ensure_loaded(w);
    let date = today();
    w.bestiary.defeat(w.pos_zone, &name, &date);
    let path = w.bestiary.path.clone();
    flush(&mut w.bestiary, &path, Instant::now(), true);
}

#[derive(Clone, Debug)]
pub struct Row {
    pub unseen: bool,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct View {
    pub head: String,
    pub note: String,
    pub families: Vec<String>,
    pub rows: Vec<Row>,
}

/// The page for these filters. `family` 0 is every family. Current zone's rows come first.
pub fn view(book: &Book, cat: Option<&Catalog>, zone: u16, all_zones: bool, family: usize, nm_only: bool) -> View {
    let zone_name = |id: u16| cat.and_then(|c| c.zone_name(id)).unwrap_or("").to_string();
    let mut families = vec!["All".to_string()];
    if let Some(cat) = cat {
        let mut names: Vec<String> = cat
            .all_mobs()
            .iter()
            .filter(|m| all_zones || m.zone == zone)
            .filter(|m| !m.family.is_empty())
            .map(|m| m.family.clone())
            .collect();
        names.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
        names.dedup();
        families.extend(names);
    }
    let family_name = families.get(family).cloned().unwrap_or_else(|| "All".into());
    let want_family = family != 0 && family_name != "All";
    let mut rows = Vec::new();
    let mut seen_n = 0usize;
    let mut dead_n = 0usize;
    let mut zone_seen = 0usize;
    let mut zone_dead = 0usize;
    let mut total = 0usize;
    let mut zone_total = 0usize;
    if let Some(cat) = cat {
        let mut mobs: Vec<&gmdata::Mob> = cat
            .all_mobs()
            .iter()
            .filter(|m| all_zones || m.zone == zone)
            .filter(|m| !nm_only || m.nm)
            .filter(|m| !want_family || m.family.eq_ignore_ascii_case(&family_name))
            .collect();
        mobs.sort_by(|a, b| {
            (a.zone != zone)
                .cmp(&(b.zone != zone))
                .then(a.zone.cmp(&b.zone))
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        for m in mobs {
            total += 1;
            if m.zone == zone {
                zone_total += 1;
            }
            let kind = book.find(m.zone, &m.name);
            let seen = kind.is_some();
            let defeats = kind.map(|k| k.defeats).unwrap_or(0);
            if seen {
                seen_n += 1;
                if m.zone == zone {
                    zone_seen += 1;
                }
            }
            if defeats > 0 {
                dead_n += 1;
                if m.zone == zone {
                    zone_dead += 1;
                }
            }
            if !seen {
                rows.push(Row { unseen: true, text: "???".into() });
                continue;
            }
            let place = zone_name(m.zone);
            let fam = if m.family.is_empty() { String::new() } else { format!("  {}", m.family) };
            let levels = gmdata::level_span(m.lo, m.hi);
            let beat = if defeats > 0 {
                let when = kind.map(|k| k.first.as_str()).unwrap_or("");
                format!("  defeated {defeats}  {when}")
            } else {
                String::new()
            };
            let nm = if m.nm { "NM " } else { "" };
            rows.push(Row { unseen: false, text: format!("{nm}{}{fam}  {place}  {levels}{beat}", m.name) });
        }
    } else {
        let mut kinds: Vec<&Kind> =
            book.kinds.iter().filter(|k| all_zones || k.zone == zone).filter(|_| !nm_only).collect();
        kinds.sort_by(|a, b| {
            (a.zone != zone)
                .cmp(&(b.zone != zone))
                .then(a.zone.cmp(&b.zone))
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        for k in kinds {
            total += 1;
            seen_n += 1;
            if k.zone == zone {
                zone_seen += 1;
                zone_total += 1;
            }
            if k.defeats > 0 {
                dead_n += 1;
                if k.zone == zone {
                    zone_dead += 1;
                }
            }
            let beat = if k.defeats > 0 { format!("  defeated {}  {}", k.defeats, k.first) } else { String::new() };
            rows.push(Row { unseen: false, text: format!("{}  zone {}{beat}", k.name, k.zone) });
        }
    }
    let head = if cat.is_some() {
        format!(
            "Seen {seen_n}/{total}  Defeated {dead_n}/{total}  This zone {zone_seen}/{zone_total}  Defeated {zone_dead}"
        )
    } else {
        format!("Seen {seen_n}  Defeated {dead_n}  This zone {zone_seen}  Defeated {zone_dead}")
    };
    let note = if cat.is_none() { "Monster families need gm-data, see README.".into() } else { String::new() };
    View { head, note, families, rows }
}

/// The filter row above the list, and the list under it.
pub fn bar(body: [f32; 4], target: f32, gap: f32) -> ([f32; 4], [[f32; 4]; 3]) {
    let h = target.min((body[3] - gap).max(1.0) * 0.4).max(1.0);
    let y = body[1];
    let list_y = y + h + gap;
    let list = [body[0], list_y, body[2], (body[1] + body[3] - list_y).max(1.0)];
    let w = ((body[2] - gap * 2.0) / 3.0).max(1.0);
    let mut buttons = [[0.0; 4]; 3];
    for i in 0..3 {
        buttons[i] = [body[0] + (w + gap) * i as f32, y, w, h];
    }
    (list, buttons)
}

pub const FILTERS: [&str; 3] = ["Zone", "Family", "NMs"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seen_and_defeated_from_made_up_events() {
        let mut book = Book::default();
        assert!(from_entity(true));
        assert!(!from_entity(false));
        assert!(from_scan(2));
        assert!(!from_scan(1));
        book.see(100, "Wild Rabbit");
        book.see(100, "wild rabbit");
        assert_eq!(book.seen_count(), 1);
        assert_eq!(book.defeated_count(), 0);
        assert!(counts_kill(true, true, 6));
        assert!(counts_kill(true, true, 20));
        assert!(counts_kill(true, true, 97));
        assert!(!counts_kill(false, true, 6), "another party's kill");
        assert!(!counts_kill(true, false, 97));
        assert!(!counts_kill(true, true, 1));
        book.apply(100, "Wild Rabbit", true, true, 6, "2026-01-02");
        assert_eq!(book.defeats(100, "Wild Rabbit"), 1);
        book.apply(100, "Wild Rabbit", false, true, 97, "2026-01-03");
        assert_eq!(book.defeats(100, "Wild Rabbit"), 1);
        book.apply(100, "Forest Hare", true, true, 20, "2026-01-03");
        assert!(book.seen(100, "Forest Hare"));
        assert_eq!(book.defeats(100, "Forest Hare"), 1);
        book.apply(101, "Forest Hare", true, true, 6, "2026-01-04");
        assert_eq!(book.defeats(100, "Forest Hare"), 1);
        assert_eq!(book.defeats(101, "Forest Hare"), 1);
        book.see(100, "bad\tname");
        assert!(!book.seen(100, "bad\tname"));
    }

    #[test]
    fn the_record_round_trips_and_rejects_a_bad_file() {
        let dir = std::env::temp_dir().join(format!("thor-beast-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("A-B.txt");
        let mut book = Book::default();
        book.see(100, "Wild Rabbit");
        book.defeat(100, "Wild Rabbit", "2026-01-02");
        book.see(100, "Forest Hare");
        assert!(save_at(&path, &book));
        let loaded = load_at(&path);
        assert_eq!(loaded.defeats(100, "Wild Rabbit"), 1);
        assert!(loaded.seen(100, "Forest Hare"));
        assert_eq!(loaded.defeated_count(), 1);
        assert!(!loaded.dirty);
        std::fs::write(&path, b"nope\nS\t100\tWild Rabbit\t1\t2026-01-02\n").unwrap();
        assert_eq!(load_at(&path).seen_count(), 0);
        std::fs::write(&path, b"V1\nbad line\nS\t100\tWild Rabbit\t2\t2026-02-01\nS\tnope\n").unwrap();
        let loaded = load_at(&path);
        assert_eq!(loaded.defeats(100, "Wild Rabbit"), 2);
        assert_eq!(loaded.seen_count(), 1);
        std::fs::write(&path, vec![b'x'; (FILE_CAP as usize) + 8]).unwrap();
        assert_eq!(load_at(&path).seen_count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_catalog_lists_only_what_was_seen() {
        let mut book = Book::default();
        book.see(100, "Wild Rabbit");
        book.defeat(100, "Wild Rabbit", "2026-01-02");
        let page = view(&book, None, 100, false, 0, false);
        assert!(page.note.contains("gm-data"));
        assert_eq!(page.rows.len(), 1);
        assert!(page.rows[0].text.contains("Wild Rabbit"));
        assert!(!page.rows[0].unseen);
        let cat = gmdata::parse(
            "V1\nZ\t100\tWest Ronfaure\nM\t100\t0\t2\t4\t1\tWild Rabbit\tRabbit\nM\t100\t1\t3\t5\t9\tJack\n",
        )
        .unwrap();
        let page = view(&book, Some(&cat), 100, false, 0, false);
        assert!(page.note.is_empty());
        assert!(page.rows.iter().any(|r| r.unseen && r.text == "???"));
        assert!(page.rows.iter().any(|r| r.text.contains("Wild Rabbit") && r.text.contains("Rabbit")));
        assert!(page.head.contains("Seen 1/2"));
        let nms = view(&book, Some(&cat), 100, false, 0, true);
        assert!(nms.rows.iter().all(|r| r.unseen || r.text.starts_with("NM ")));
    }
}
