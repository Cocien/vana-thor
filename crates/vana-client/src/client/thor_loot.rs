//! Treasure pool rows for the companion tab.
//!
//! Time left is the slot's StartTime on the server clock plus the pool's five minutes
//! (LandSandBoat `treasure_livetime`). Lot and Pass go through the game's own c2s 0x041 / 0x042.

use super::treasure::Slot;

/// Five minutes, in the server clock's milliseconds.
pub const POOL_MS: u32 = 5 * 60 * 1000;

/// Milliseconds left before the pool drops the item. `now` and `start` are the same clock
/// (the map session's ms count, which zone-in sets from the server). A start in the future,
/// or one already five minutes old, has nothing left.
pub fn time_left_ms(start: u32, now: u32) -> u32 {
    let age = now.wrapping_sub(start);
    if age >= POOL_MS { 0 } else { POOL_MS - age }
}

/// `m:ss` from [`time_left_ms`].
pub fn format_left(ms: u32) -> String {
    let secs = ms / 1000;
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// One pool slot the tab can show or act on. Built from [`Slot`].
#[derive(Clone, Debug)]
pub struct PoolSlot {
    pub index: u8,
    pub state: u8,
    pub item: u16,
    pub qty: u32,
    pub start: u32,
    pub acted: u32,
    pub own_lot: i16,
    pub high_lot: u16,
    pub high_name: String,
}

impl PoolSlot {
    pub fn from_slot(index: u8, s: &Slot) -> Self {
        Self {
            index,
            state: s.state,
            item: s.item,
            qty: s.qty,
            start: s.start,
            acted: s.acted,
            own_lot: s.own_lot,
            high_lot: s.high_lot,
            high_name: s.high_name.clone(),
        }
    }
}

/// Still in the pool, and we have not lotted or passed. Matches the treasure window's own tests.
pub fn eligible(s: &PoolSlot) -> bool {
    s.state == 2 && s.item != 0 && !lotted(s) && !passed(s)
}

fn lotted(s: &PoolSlot) -> bool {
    s.own_lot > 0 || (s.own_lot == 0 && s.acted == 2)
}

fn passed(s: &PoolSlot) -> bool {
    s.own_lot == -1 || (s.own_lot == 0 && s.acted == 1)
}

/// Slots Lot all and Pass all may send for: in the pool, not yet answered, oldest StartTime first.
pub fn targets(slots: &[PoolSlot]) -> Vec<u8> {
    let mut rows: Vec<&PoolSlot> = slots.iter().filter(|s| eligible(s)).collect();
    rows.sort_by(|a, b| a.start.cmp(&b.start).then(a.index.cmp(&b.index)));
    rows.into_iter().map(|s| s.index).collect()
}

/// Our lot, or Pass, for the row.
pub fn mine_label(s: &PoolSlot) -> String {
    if passed(s) {
        "Pass".into()
    } else if s.own_lot > 0 {
        format!("You {}", s.own_lot)
    } else if lotted(s) {
        "Lot".into()
    } else {
        "—".into()
    }
}

/// The highest lot on the row.
pub fn high_label(s: &PoolSlot) -> String {
    if s.high_lot > 0 && !s.high_name.is_empty() {
        format!("{} {}", s.high_name, s.high_lot)
    } else if s.high_lot > 0 {
        s.high_lot.to_string()
    } else {
        "No lots".into()
    }
}

/// The list above the Lot / Pass row, and the four buttons. The buttons stay when the pool is empty.
pub fn bar(body: [f32; 4], target: f32, gap: f32) -> ([f32; 4], [[f32; 4]; 4]) {
    let h = target.min((body[3] - gap).max(1.0) * 0.45).max(1.0);
    let y = body[1] + (body[3] - h).max(0.0);
    let list_h = (y - gap - body[1]).max(1.0);
    let list = [body[0], body[1], body[2], list_h];
    let w = ((body[2] - gap * 3.0) / 4.0).max(1.0);
    let mut buttons = [[0.0; 4]; 4];
    for i in 0..4 {
        buttons[i] = [body[0] + (w + gap) * i as f32, y, w, h];
    }
    (list, buttons)
}

pub const LOT_LABELS: [&str; 4] = ["Lot", "Pass", "Lot all", "Pass all"];

/// Rows the tab lists: in the pool, oldest first.
pub fn listed(slots: &[PoolSlot]) -> Vec<PoolSlot> {
    let mut rows: Vec<PoolSlot> = slots.iter().filter(|s| s.state == 2 && s.item != 0).cloned().collect();
    rows.sort_by(|a, b| a.start.cmp(&b.start).then(a.index.cmp(&b.index)));
    rows
}

/// Loot Rules' own switches, in the order its mod.toml declares them. Missing keys keep those defaults.
pub const RULE_KEYS: [&str; 4] = ["on", "pass_rest", "drop", "stack"];
const RULE_DEFAULTS: [bool; 4] = [false, false, true, false];
pub const RULE_LABELS: [&str; 4] = ["Loot Rules", "Pass Everything Else", "Drop Listed Items", "Stack Loot"];
pub const INSTALL_LABEL: &str = "Install loot-rules";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub on: bool,
    pub pass_rest: bool,
    pub drop: bool,
    pub stack: bool,
}

impl Rules {
    pub const fn defaults() -> Self {
        Self { on: RULE_DEFAULTS[0], pass_rest: RULE_DEFAULTS[1], drop: RULE_DEFAULTS[2], stack: RULE_DEFAULTS[3] }
    }

    pub fn get(self, i: usize) -> bool {
        [self.on, self.pass_rest, self.drop, self.stack][i]
    }

    pub fn set(&mut self, i: usize, v: bool) {
        match i {
            0 => self.on = v,
            1 => self.pass_rest = v,
            2 => self.drop = v,
            3 => self.stack = v,
            _ => {}
        }
    }
}

impl Default for Rules {
    fn default() -> Self {
        Self::defaults()
    }
}

/// `mod-data` beside an `FFXI_CONFIG` copy, else the data dir's. The same place the mod host writes.
fn mod_data() -> std::path::PathBuf {
    match std::env::var_os("FFXI_CONFIG") {
        Some(p) => std::path::PathBuf::from(p).with_file_name("mod-data"),
        None => crate::config::data_dir().join("mod-data"),
    }
}

/// Loot Rules' account settings file (`settings.json`). Character scope is not used: the mod declares none.
pub fn rules_file() -> std::path::PathBuf {
    mod_data().join("loot-rules").join("settings.json")
}

fn rules_from(v: &serde_json::Value) -> Rules {
    let mut r = Rules::defaults();
    for (i, key) in RULE_KEYS.iter().enumerate() {
        if let Some(b) = v.get(*key).and_then(|x| x.as_bool()) {
            r.set(i, b);
        }
    }
    r
}

/// The switches in `settings.json`. A missing file, a non-object, or a bad value keeps the mod's defaults.
pub fn read_rules_at(path: &std::path::Path) -> Rules {
    let Ok(meta) = std::fs::metadata(path) else { return Rules::defaults() };
    if !meta.is_file() || meta.len() > 64 * 1024 {
        return Rules::defaults();
    }
    let Ok(bytes) = std::fs::read(path) else { return Rules::defaults() };
    serde_json::from_slice(&bytes).map(|v: serde_json::Value| rules_from(&v)).unwrap_or_else(|_| Rules::defaults())
}

pub fn read_rules() -> Rules {
    read_rules_at(&rules_file())
}

/// Writes one switch into the mod's settings object. Other keys already in the file stay.
pub fn write_rule_at(path: &std::path::Path, key: &str, value: bool) -> Result<(), String> {
    if !RULE_KEYS.contains(&key) {
        return Err("not a loot-rules setting".into());
    }
    let mut v = if path.is_file() {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(serde_json::Value::Null)
    } else {
        serde_json::Value::Null
    };
    if !v.is_object() {
        v = serde_json::json!({});
    }
    v[key] = serde_json::Value::Bool(value);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn write_rule(key: &str, value: bool) -> Result<(), String> {
    write_rule_at(&rules_file(), key, value)
}

/// The mod folder is present (`mods/<id>/mod.toml`).
pub fn mod_installed(id: &str) -> bool {
    crate::config::mods_dir().join(id).join("mod.toml").is_file()
}

/// Starts the catalogue install of loot-rules. Tests do not download.
pub fn begin_install() -> std::sync::mpsc::Receiver<Result<String, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    if cfg!(test) {
        let _ = tx.send(Err("install is not run from tests".into()));
        return rx;
    }
    std::thread::spawn(move || {
        let _ = tx.send(install_loot_rules());
    });
    rx
}

fn install_loot_rules() -> Result<String, String> {
    let text = include_str!("../../../../catalogue/mods.json");
    let entries = super::catalogue::parse(text, false).map_err(|e| format!("{e:#}"))?;
    let entry = entries.into_iter().find(|e| e.id == "loot-rules").ok_or("loot-rules is not in the catalogue")?;
    let progress = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    super::catalogue::install(
        &entry,
        &super::catalogue::root_of(&entry),
        &progress,
        super::catalogue::Source::Standard,
        &[],
    )
    .map_err(|e| format!("{e:#}"))
}

/// One drop the tracker recorded: the item, who it came from, and who received it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub item: String,
    pub from: String,
    pub who: String,
}

const DROP_CAP: usize = 24;
const DROP_FILE_CAP: u64 = 256 * 1024;

fn clean_key(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// The character storage file the mod host uses (`character-{world}-{name}.json`).
pub fn tracker_character_file(world: &str, name: &str) -> std::path::PathBuf {
    mod_data().join("loot-tracker").join(format!("character-{}-{}.json", clean_key(world), clean_key(name)))
}

pub fn tracker_account_file() -> std::path::PathBuf {
    mod_data().join("loot-tracker").join("account.json")
}

fn push_drop(out: &mut Vec<Drop>, v: &serde_json::Value) {
    if out.len() >= DROP_CAP {
        return;
    }
    let Some(obj) = v.as_object() else { return };
    let item = obj.get("item").and_then(|x| x.as_str()).unwrap_or("").trim();
    if item.is_empty() || item.len() > 80 {
        return;
    }
    let from = obj.get("from").and_then(|x| x.as_str()).unwrap_or("").trim();
    let who = obj.get("who").and_then(|x| x.as_str()).unwrap_or("").trim();
    let who = if who.is_empty() { "—" } else { who };
    if out.iter().any(|d| d.item == item && d.from == from && d.who == who) {
        return;
    }
    out.push(Drop {
        item: item.chars().take(80).collect(),
        from: from.chars().take(80).collect(),
        who: who.chars().take(80).collect(),
    });
}

fn drops_in(v: &serde_json::Value, out: &mut Vec<Drop>) {
    for key in ["recent", "drops"] {
        if let Some(rows) = v.get(key).and_then(|x| x.as_array()) {
            for row in rows {
                push_drop(out, row);
            }
        }
    }
}

/// Rows from a tracker storage file. A missing, huge, or unreadable file is no rows.
pub fn drops_from_file(path: &std::path::Path) -> Vec<Drop> {
    let Ok(meta) = std::fs::metadata(path) else { return Vec::new() };
    if !meta.is_file() || meta.len() > DROP_FILE_CAP {
        return Vec::new();
    }
    let Ok(bytes) = std::fs::read(path) else { return Vec::new() };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return Vec::new() };
    let mut out = Vec::new();
    drops_in(&v, &mut out);
    out
}

/// The tracker's saved rows: the character file, then the account file, newest-looking order kept as stored.
pub fn saved_drops(world: &str, name: &str) -> Vec<Drop> {
    let mut out = drops_from_file(&tracker_character_file(world, name));
    if out.len() < DROP_CAP {
        for row in drops_from_file(&tracker_account_file()) {
            if out.len() >= DROP_CAP {
                break;
            }
            if !out.iter().any(|d| d.item == row.item && d.from == row.from && d.who == row.who) {
                out.push(row);
            }
        }
    }
    out
}

/// A Loot window line: `Forest Hare: 1 killed — Hare Meat x1`. The mod does not name who received it.
pub fn drops_from_line(line: &str) -> Vec<Drop> {
    let Some((from, rest)) = line.split_once(':') else { return Vec::new() };
    let from = from.trim();
    if from.is_empty() {
        return Vec::new();
    }
    let Some((_, items)) = rest.split_once('\u{2014}') else { return Vec::new() };
    let mut out = Vec::new();
    for part in items.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let item = match part.rfind(" x") {
            Some(i) if part[i + 2..].chars().all(|c| c.is_ascii_digit()) => &part[..i],
            _ => part,
        };
        let item = item.trim();
        if item.is_empty() || out.len() >= DROP_CAP {
            continue;
        }
        out.push(Drop { item: item.to_string(), from: from.to_string(), who: "—".into() });
    }
    out
}

pub fn drops_from_lines(lines: &[String]) -> Vec<Drop> {
    let mut out = Vec::new();
    for line in lines {
        for row in drops_from_line(line) {
            if out.len() >= DROP_CAP {
                return out;
            }
            out.push(row);
        }
    }
    out
}

/// Seconds and size of a file, for the dirty hash. A missing file is 0.
pub fn file_stamp(path: &std::path::Path) -> u64 {
    let Ok(meta) = std::fs::metadata(path) else { return 0 };
    let secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    meta.len() ^ secs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(index: u8, state: u8, item: u16, start: u32, acted: u32, own: i16) -> PoolSlot {
        PoolSlot { index, state, item, qty: 1, start, acted, own_lot: own, high_lot: 0, high_name: String::new() }
    }

    #[test]
    fn time_left_is_five_minutes_from_the_start() {
        assert_eq!(time_left_ms(1_000, 1_000), POOL_MS);
        assert_eq!(format_left(POOL_MS), "5:00");
        assert_eq!(time_left_ms(1_000, 1_000 + 1_000), POOL_MS - 1_000);
        assert_eq!(format_left(POOL_MS - 1_000), "4:59");
        assert_eq!(time_left_ms(1_000, 1_000 + POOL_MS), 0);
        assert_eq!(format_left(0), "0:00");
        assert_eq!(time_left_ms(1_000, 1_000 + POOL_MS + 50_000), 0);
        // The clock is a wrapping millisecond count.
        assert_eq!(time_left_ms(u32::MAX - 500, 1_000), POOL_MS - 1_501);
    }

    #[test]
    fn lot_all_and_pass_all_skip_answered_and_gone_slots() {
        let slots = vec![
            slot(0, 2, 100, 50, 0, 0),
            slot(1, 2, 101, 10, 2, 0),
            slot(2, 3, 102, 5, 0, 0),
            slot(3, 2, 103, 20, 1, 0),
            slot(4, 2, 0, 1, 0, 0),
            slot(5, 2, 105, 40, 0, -1),
            slot(6, 2, 106, 30, 0, 40),
            slot(7, 2, 107, 15, 0, 0),
        ];
        // 7 (start 15), then 0 (start 50). 5 is passed. 1 and 6 are lotted, 3 passed, 2 gone, 4 empty.
        assert_eq!(targets(&slots), vec![7, 0]);
        assert!(!eligible(&slots[1]));
        assert!(!eligible(&slots[2]));
        assert!(!eligible(&slots[3]));
        assert!(!eligible(&slots[5]));
        assert!(!eligible(&slots[6]));
        assert_eq!(mine_label(&slots[3]), "Pass");
        assert_eq!(mine_label(&slots[6]), "You 40");
        let mut named = slots[0].clone();
        named.high_lot = 80;
        named.high_name = "Alice".into();
        assert_eq!(high_label(&named), "Alice 80");
        assert_eq!(high_label(&slots[0]), "No lots");
    }

    #[test]
    fn loot_rules_settings_round_trip_the_mod_file() {
        let dir = std::env::temp_dir().join(format!("thor-rules-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("mod-data").join("loot-rules").join("settings.json");
        assert_eq!(read_rules_at(&file), Rules::defaults());
        assert!(Rules::defaults().drop);
        assert!(!Rules::defaults().on);
        write_rule_at(&file, "on", true).unwrap();
        write_rule_at(&file, "drop", false).unwrap();
        write_rule_at(&file, "pass_rest", true).unwrap();
        let got = read_rules_at(&file);
        assert!(got.on && got.pass_rest && !got.drop && !got.stack);
        assert!(write_rule_at(&file, "nope", true).is_err());
        std::fs::write(&file, b"not json").unwrap();
        assert_eq!(read_rules_at(&file), Rules::defaults());
        std::fs::write(&file, vec![b'x'; 70_000]).unwrap();
        assert_eq!(read_rules_at(&file), Rules::defaults());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tracker_rows_come_from_its_file_and_skip_bad_ones() {
        let dir = std::env::temp_dir().join(format!("thor-drops-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("character-Test-Alice.json");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &file,
            r#"{"recent":[{"item":"Hare Meat","from":"Forest Hare","who":"Alice"},{"item":""},{"no":1},{"item":"Beetle Jaw","from":"Beetle"}],"drops":[{"item":"Hare Meat","from":"Forest Hare","who":"Alice"}]}"#,
        )
        .unwrap();
        let rows = drops_from_file(&file);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].who, "Alice");
        assert_eq!(rows[1].who, "—");
        std::fs::write(&file, b"{").unwrap();
        assert!(drops_from_file(&file).is_empty());
        std::fs::write(&file, vec![b'y'; (DROP_FILE_CAP as usize) + 8]).unwrap();
        assert!(drops_from_file(&file).is_empty());
        let lines = vec!["Forest Hare: 1 killed — Hare Meat x1, Beetle Jaw x2".to_string()];
        let live = drops_from_lines(&lines);
        assert_eq!(live.len(), 2);
        assert_eq!(live[0].item, "Hare Meat");
        assert_eq!(live[0].from, "Forest Hare");
        assert_eq!(live[0].who, "—");
        assert_eq!(live[1].item, "Beetle Jaw");
        assert!(drops_from_line("Forest Hare: 1 killed").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
