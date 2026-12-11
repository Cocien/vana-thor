//! What this character has seen and defeated, per monster kind.
//!
//! A kind is a name in a zone. Seen means it was in the entity list or on Wide Scan. Defeated
//! follows LandSandBoat's battle messages (`data/enums/msg_basic.yaml`, `CMobEntity::Die`,
//! `CCharEntity::Die`): 6 is "<actor> defeats <target>" with the actor the last attacker and the
//! target the mob; 20 is "<target> falls to the ground" with the actor the dying entity itself
//! (no last attacker, which is how a damage-over-time tick kills); 97 is "<target> was defeated
//! by <actor>" and the target is the player. The record sits beside the config, one file per character.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::World;
use super::gmdata::{self, Catalog};

const KIND_CAP: usize = 4096;
const NAME_CAP: usize = 48;
/// One saved line: `S`, a zone, a name of `NAME_CAP` chars (four bytes each), a defeat count and a date.
const LINE_CAP: usize = 2 + 1 + 5 + 1 + NAME_CAP * 4 + 1 + 10 + 1 + 10 + 1;
const FILE_CAP: u64 = 16 + (KIND_CAP * LINE_CAP) as u64;
const SAVE_GAP: Duration = Duration::from_secs(1);
const OBSERVE_GAP: Duration = Duration::from_secs(1);

/// Whether this message is a defeat we record.
///
/// `actor_ours` is message 6's last attacker (you, your party, or your pet). `claim_ours` is
/// message 20's claim (you or your party). Message 97 is the player's own death and never counts.
/// `actor_is_target` is the layout LSB uses for message 20 (the mob, or the player, is both).
pub fn counts_defeat(
    message: u16,
    actor_ours: bool,
    target_is_mob: bool,
    actor_is_target: bool,
    claim_ours: bool,
) -> bool {
    match message {
        6 => actor_ours && target_is_mob,
        20 => target_is_mob && actor_is_target && claim_ours,
        _ => false,
    }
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
    /// `(zone, ascii-lowercase name)` to the row in `kinds`.
    index: HashMap<(u16, String), usize>,
    dirty: bool,
    seq: u64,
    who: String,
    path: PathBuf,
    saved_at: Option<Instant>,
    looked: Option<Instant>,
    /// The file on disk could not be read and was renamed aside. The tab says so.
    bad: bool,
    /// Do not write: a read failed and the old file is still at `path`.
    hold: bool,
}

impl Book {
    pub fn generation(&self) -> u64 {
        self.seq
    }

    /// Mixed into the page key so a file kept aside redraws the note.
    pub fn mark(&self) -> u64 {
        u64::from(self.bad) | u64::from(self.hold) << 1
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
        let at = *self.index.get(&index_key(zone, name))?;
        self.kinds.get(at)
    }

    fn find_mut(&mut self, zone: u16, name: &str) -> Option<&mut Kind> {
        let at = *self.index.get(&index_key(zone, name))?;
        self.kinds.get_mut(at)
    }

    /// Records a kind that was on screen or on Wide Scan. A bad name is ignored.
    /// A kind already recorded does not allocate a row (the lookup key is the only new string).
    pub fn see(&mut self, zone: u16, name: &str) {
        let name = name.trim();
        if !name_ok(name) {
            return;
        }
        let key = index_key(zone, name);
        if self.index.contains_key(&key) || self.kinds.len() >= KIND_CAP {
            return;
        }
        let at = self.kinds.len();
        self.kinds.push(Kind { zone, name: name.to_string(), defeats: 0, first: String::new() });
        self.index.insert(key, at);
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

    /// One made-up battle event, in LSB's actor and target roles. See [`counts_defeat`].
    pub fn apply(
        &mut self,
        zone: u16,
        name: &str,
        message: u16,
        actor_ours: bool,
        target_is_mob: bool,
        actor_is_target: bool,
        claim_ours: bool,
        date: &str,
    ) {
        if counts_defeat(message, actor_ours, target_is_mob && !name.is_empty(), actor_is_target, claim_ours) {
            self.defeat(zone, name, date);
        }
    }
}

fn index_key(zone: u16, name: &str) -> (u16, String) {
    (zone, name.trim().to_ascii_lowercase())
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

fn header_ok(text: &str) -> bool {
    text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).is_some_and(|l| l == "V1")
}

/// Moves `path` to `path.bad` so a later save cannot replace it. False when the rename failed.
fn aside(path: &Path) -> bool {
    let mut name = path.as_os_str().to_owned();
    name.push(".bad");
    let dest = PathBuf::from(name);
    let _ = std::fs::remove_file(&dest);
    std::fs::rename(path, dest).is_ok()
}

pub fn load_at(path: &Path) -> Book {
    let Ok(meta) = std::fs::metadata(path) else { return Book::default() };
    if !meta.is_file() {
        return Book::default();
    }
    if meta.len() > FILE_CAP {
        let mut book = Book::default();
        book.bad = true;
        book.hold = !aside(path);
        return book;
    }
    let Ok(bytes) = std::fs::read(path) else {
        let mut book = Book::default();
        book.hold = true;
        return book;
    };
    let Ok(text) = String::from_utf8(bytes) else {
        let mut book = Book::default();
        book.bad = true;
        book.hold = !aside(path);
        return book;
    };
    if !header_ok(&text) {
        let mut book = Book::default();
        book.bad = true;
        book.hold = !aside(path);
        return book;
    }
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
    if book.hold {
        return false;
    }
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
    let mut file = match std::fs::File::create(&tmp) {
        Ok(f) => f,
        Err(_) => {
            let _ = std::fs::remove_file(&tmp);
            return false;
        }
    };
    if file.write_all(text.as_bytes()).is_err() || file.sync_all().is_err() {
        drop(file);
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    drop(file);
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

/// Seen mobs in this zone, from the entity list and Wide Scan. At most once a second, and not
/// when the Bestiary tab is hidden. A kind already in the book does not add a row.
/// Desktop play does not write the record; the companion is the handheld build.
pub fn observe(w: &mut World, tab_on: bool) {
    #[cfg(not(any(test, target_os = "android")))]
    {
        let _ = (w, tab_on);
        return;
    }
    #[cfg(any(test, target_os = "android"))]
    {
        if w.name.is_empty() {
            return;
        }
        ensure_loaded(w);
        if !tab_on || w.pos_zone == 0 {
            return;
        }
        let now = Instant::now();
        if w.bestiary.looked.is_some_and(|t| now.saturating_duration_since(t) < OBSERVE_GAP) {
            return;
        }
        w.bestiary.looked = Some(now);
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
            flush(&mut book, &path, now, false);
        }
        w.bestiary = book;
    }
}

fn flush(book: &mut Book, path: &Path, now: Instant, force: bool) {
    if !book.dirty || book.hold {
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

fn claim_ours(w: &World, claim: u32) -> bool {
    claim != 0 && (claim == w.my_id || w.party.party().any(|m| m.id == claim))
}

/// A defeat message. Message 6 counts when the actor is us and the target is still that mob.
/// Message 20 counts when the mob itself is the actor and the target, and the claim is ours.
/// Message 97 is our death and does not count.
pub fn on_battle(w: &mut World, actor: u32, actor_index: u16, target: u32, message: u16) {
    #[cfg(not(any(test, target_os = "android")))]
    {
        let _ = (w, actor, actor_index, target, message);
        return;
    }
    #[cfg(any(test, target_os = "android"))]
    {
        if !matches!(message, 6 | 20) || w.name.is_empty() || w.pos_zone == 0 {
            return;
        }
        let Some(ent) = w.entities.get(&target) else { return };
        if !ent.mob || ent.name.is_empty() {
            return;
        }
        let name = ent.name.clone();
        let claim = ent.claim;
        let actor_ours = ours(w, actor, actor_index);
        let ours_claim = claim_ours(w, claim);
        if !counts_defeat(message, actor_ours, true, actor == target, ours_claim) {
            return;
        }
        ensure_loaded(w);
        let date = today();
        w.bestiary.defeat(w.pos_zone, &name, &date);
        let path = w.bestiary.path.clone();
        flush(&mut w.bestiary, &path, Instant::now(), true);
    }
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
    // Header counts are the whole record and this zone. Family, NM and zone filters change the rows only.
    if let Some(cat) = cat {
        for m in cat.all_mobs() {
            total += 1;
            let kind = book.find(m.zone, &m.name);
            let seen = kind.is_some();
            let defeats = kind.map(|k| k.defeats).unwrap_or(0);
            if seen {
                seen_n += 1;
            }
            if defeats > 0 {
                dead_n += 1;
            }
            if m.zone == zone {
                zone_total += 1;
                if seen {
                    zone_seen += 1;
                }
                if defeats > 0 {
                    zone_dead += 1;
                }
            }
        }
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
            let kind = book.find(m.zone, &m.name);
            let defeats = kind.map(|k| k.defeats).unwrap_or(0);
            if kind.is_none() {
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
        for k in &book.kinds {
            total += 1;
            seen_n += 1;
            if k.defeats > 0 {
                dead_n += 1;
            }
            if k.zone == zone {
                zone_total += 1;
                zone_seen += 1;
                if k.defeats > 0 {
                    zone_dead += 1;
                }
            }
        }
        let mut kinds: Vec<&Kind> = book.kinds.iter().filter(|k| (all_zones || k.zone == zone) && !nm_only).collect();
        kinds.sort_by(|a, b| {
            (a.zone != zone)
                .cmp(&(b.zone != zone))
                .then(a.zone.cmp(&b.zone))
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        for k in kinds {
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
    let mut note = String::new();
    if book.bad {
        note.push_str("The old record could not be read and was kept aside. ");
    } else if book.hold {
        note.push_str("The old record could not be read, so it was left in place. ");
    }
    if cat.is_none() {
        note.push_str("Monster families need gm-data, see README.");
    }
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
        // 6: actor is the last attacker, target is the mob.
        assert!(counts_defeat(6, true, true, false, false));
        assert!(!counts_defeat(6, false, true, false, true), "another party's kill");
        // 20: actor and target are the mob. Count only when the claim is ours.
        assert!(counts_defeat(20, false, true, true, true));
        assert!(!counts_defeat(20, false, true, true, false), "another party's claim");
        assert!(!counts_defeat(20, true, false, true, true), "the player fell");
        // 97: the player was defeated. Never a monster defeat.
        assert!(!counts_defeat(97, true, true, false, true));
        assert!(!counts_defeat(97, false, false, false, false));
        assert!(!counts_defeat(1, true, true, false, false));
        book.apply(100, "Wild Rabbit", 6, true, true, false, false, "2026-01-02");
        assert_eq!(book.defeats(100, "Wild Rabbit"), 1);
        book.apply(100, "Wild Rabbit", 97, false, false, false, false, "2026-01-03");
        assert_eq!(book.defeats(100, "Wild Rabbit"), 1);
        book.apply(100, "Forest Hare", 20, false, true, true, true, "2026-01-03");
        assert!(book.seen(100, "Forest Hare"));
        assert_eq!(book.defeats(100, "Forest Hare"), 1);
        book.apply(100, "Forest Hare", 20, false, true, true, false, "2026-01-03");
        assert_eq!(book.defeats(100, "Forest Hare"), 1);
        book.apply(101, "Forest Hare", 6, true, true, false, false, "2026-01-04");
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
        let bad = load_at(&path);
        assert_eq!(bad.seen_count(), 0);
        assert!(bad.bad);
        assert!(!bad.hold);
        let mut aside = path.as_os_str().to_owned();
        aside.push(".bad");
        let aside = PathBuf::from(aside);
        assert!(aside.is_file());
        assert!(!path.exists());
        // A later save must not replace the file that was kept aside.
        let mut fresh = Book::default();
        fresh.see(100, "Forest Hare");
        assert!(save_at(&path, &fresh));
        assert!(aside.is_file());
        assert!(std::fs::read(&aside).unwrap().starts_with(b"nope"));
        std::fs::write(&path, b"V1\nbad line\nS\t100\tWild Rabbit\t2\t2026-02-01\nS\tnope\n").unwrap();
        let loaded = load_at(&path);
        assert_eq!(loaded.defeats(100, "Wild Rabbit"), 2);
        assert_eq!(loaded.seen_count(), 1);
        std::fs::write(&path, vec![b'x'; (FILE_CAP as usize) + 8]).unwrap();
        let huge = load_at(&path);
        assert_eq!(huge.seen_count(), 0);
        assert!(huge.bad);
        assert!(aside.is_file());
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
        assert!(page.head.contains("This zone 1/2"));
        let nms = view(&book, Some(&cat), 100, false, 0, true);
        assert!(nms.rows.iter().all(|r| r.unseen || r.text.starts_with("NM ")));
        // Overall counts stay overall when the row list is filtered, and when another zone is in the book.
        let wide = gmdata::parse(
            "V1\nZ\t100\tWest\nZ\t101\tEast\nM\t100\t0\t1\t2\t1\tWild Rabbit\tRabbit\nM\t101\t0\t1\t2\t1\tBeetle\tBeetle\n",
        )
        .unwrap();
        let filtered = view(&book, Some(&wide), 100, false, 0, true);
        assert!(filtered.head.contains("Seen 1/2"));
        assert!(filtered.head.contains("This zone 1/1"));
        assert!(filtered.rows.is_empty());
        let zone_page = view(&book, Some(&wide), 100, false, 0, false);
        assert!(zone_page.head.contains("Seen 1/2"));
        assert!(zone_page.head.contains("This zone 1/1"));
        assert_eq!(zone_page.rows.len(), 1);
    }
}
