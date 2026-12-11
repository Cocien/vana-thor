//! The companion's crossbar, on Hotbars' gamepad sets.
//!
//! Slots are that mod's `pads` in `macros-<world>.json`. Nothing here sends a packet: a slot still
//! fires from the mod when a trigger and a button are held. This module only chooses a layer, dims
//! a slot, and reads or writes the mod's file.

use std::path::{Path, PathBuf};

/// Hotbars' folder name and manifest id.
pub const MOD_ID: &str = "hotbar";
/// A macros file larger than this is left alone.
const FILE_CAP: u64 = 2 * 1024 * 1024;

pub const SIDES: [Side; 3] = [Side::Lt, Side::Rt, Side::Both];
pub const SIDE_NAME: [&str; 3] = ["LT", "RT", "LT + RT"];
pub const SIDE_KEY: [&str; 3] = ["lt", "rt", "lr"];
/// D-pad, then the face buttons, in the order Hotbars lays the two diamonds.
pub const BUTTONS: [&str; 8] = ["up", "right", "down", "left", "y", "b", "a", "x"];
pub const BUTTON_HINT: [&str; 8] = ["Up", "R", "Dn", "L", "Y", "B", "A", "X"];

const JOBS: [&str; 23] = [
    "-", "WAR", "MNK", "WHM", "BLM", "RDM", "THF", "PLD", "DRK", "BST", "BRD", "RNG", "SAM", "NIN", "DRG", "SMN",
    "BLU", "COR", "PUP", "DNC", "SCH", "GEO", "RUN",
];

/// One trigger layer. Both held is the third set, as Hotbars' `lr`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Lt = 0,
    Rt = 1,
    Both = 2,
}

impl Side {
    pub fn from_index(i: u8) -> Option<Self> {
        match i {
            0 => Some(Self::Lt),
            1 => Some(Self::Rt),
            2 => Some(Self::Both),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        SIDE_KEY[self as usize]
    }
}

/// The layer a pair of triggers selects. Neither held is none: the buttons stay the game's.
pub fn layer(lt: bool, rt: bool) -> Option<Side> {
    match (lt, rt) {
        (true, true) => Some(Side::Both),
        (true, false) => Some(Side::Lt),
        (false, true) => Some(Side::Rt),
        (false, false) => None,
    }
}

/// Why a slot is dim. Recast wins, then a reason it cannot be used, then MP, then TP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dim {
    Ready,
    Recast(u32),
    Cant,
    LowMp,
    LowTp,
}

/// `recast_secs` is what is left. `tp_need` is 0 when the action does not spend TP. `can` is false
/// when the job cannot cast it, the ability is not known, or a pet command has no pet.
pub fn dim(recast_secs: f32, mp_cost: u32, mp: u32, tp_need: u32, tp: u32, can: bool) -> Dim {
    if recast_secs > 0.0 {
        let secs = recast_secs.ceil().clamp(1.0, 5999.0) as u32;
        return Dim::Recast(secs);
    }
    if !can {
        return Dim::Cant;
    }
    if mp_cost > mp {
        return Dim::LowMp;
    }
    if tp_need > 0 && tp < tp_need {
        return Dim::LowTp;
    }
    Dim::Ready
}

/// "12" or "1:05", the way Hotbars prints a recast.
pub fn recast_text(secs: u32) -> String {
    if secs >= 60 { format!("{}:{:02}", secs / 60, secs % 60) } else { secs.to_string() } }

/// Main job abbreviation and the sub key (`"-"` with no sub). None until the main job is known.
pub fn job_pair(main: u8, sub: u8) -> Option<(&'static str, &'static str)> {
    let main = JOBS.get(main as usize).copied().filter(|s| *s != "-")?;
    let sub = if sub == 0 { "-" } else { JOBS.get(sub as usize).copied().unwrap_or("-") };
    Some((main, sub))
}

/// `/ma "Cure" <t>`. A quote in the name is dropped so the line stays one command.
pub fn action_line(cmd: &str, name: &str, target: &str) -> String {
    let name: String = name.chars().filter(|c| *c != '"' && *c != '\n' && *c != '\r').take(48).collect();
    let target: String = target.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
    if target.is_empty() {
        format!("/{cmd} \"{name}\"")
    } else {
        format!("/{cmd} \"{name}\" <{target}>")
    }
}

/// Enemy (bit 0x20) aims at the target. A spell that can hit the caster and not an enemy aims at self.
pub fn aim(targets: u16) -> &'static str {
    if targets & 0x20 != 0 { "t" } else if targets & 0x01 != 0 { "me" } else { "t" } }

/// What a slot stores. A library pick keeps the reference the mod already uses.
#[derive(Clone, Debug, PartialEq)]
pub enum Put {
    Clear,
    Macro { name: String, lines: Vec<String> },
    Ref(String),
}

/// One diamond slot after a read. `face` is filled by [`bind_face`].
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub name: String,
    pub lines: Vec<String>,
    pub face: Face,
}

/// Ids the client already has, so the page can draw an icon and judge MP, TP and recast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Face {
    pub spell: Option<u16>,
    pub ability: Option<u16>,
    pub item: Option<u16>,
    pub mp: u32,
    pub tp_need: u32,
    pub timer: Option<u16>,
    pub pet: bool,
}

/// The active set, and the library the picker lists.
#[derive(Clone, Debug)]
pub struct Book {
    pub slots: Vec<Slot>,
    pub library: Vec<LibRow>,
    pub missing: bool,
    /// A file that could not be read. The bytes were kept aside when `aside` is set.
    pub bad: Option<&'static str>,
}

impl Book {
    fn empty(missing: bool, bad: Option<&'static str>) -> Self {
        Self { slots: empty_slots(), library: Vec::new(), missing, bad }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LibRow {
    pub id: String,
    pub name: String,
}

fn empty_slots() -> Vec<Slot> {
    (0..24)
        .map(|_| Slot { name: String::new(), lines: Vec::new(), face: Face::default() })
        .collect()
}

/// `mod-data/hotbar`, beside the config the same way the mod host writes.
pub fn hotbar_dir() -> PathBuf {
    let root = match std::env::var_os("FFXI_CONFIG") {
        Some(p) => PathBuf::from(p).with_file_name("mod-data"),
        None => crate::config::data_dir().join("mod-data"),
    };
    root.join(MOD_ID)
}

/// The world's macros file. A blank world is `macros.json`, matching Hotbars before the server name arrives.
pub fn macros_path(dir: &Path, world: &str) -> PathBuf {
    if world.is_empty() {
        return dir.join("macros.json");
    }
    let clean: String = world
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(64)
        .collect();
    dir.join(format!("macros-{clean}.json"))
}

pub fn sticky_path(dir: &Path) -> PathBuf {
    dir.join("sticky.json")
}

/// Hotbars' character settings file (`settings-character-<world>-<name>.json`).
pub fn mode_path(dir: &Path, world: &str, name: &str) -> PathBuf {
    let clean = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).take(32).collect::<String>();
    dir.join(format!("settings-character-{}-{}.json", clean(world), clean(name)))
}

/// The Mode setting in that file. None when the file is missing or has no mode.
pub fn read_mode(path: &Path) -> Option<String> {
    let v = read_value(path).ok()?;
    v.get("mode").and_then(|m| m.as_str()).map(str::to_string)
}

/// A bool in a settings file. None when the file or the key is missing.
pub fn read_bool(path: &Path, key: &str) -> Option<bool> {
    read_value(path).ok()?.get(key).and_then(|v| v.as_bool())
}

/// What the Crossbar tab says while the triggers belong to Hotbars.
pub const HOLD: &str = "Hold LT, RT, or both, then a button. Those triggers belong to the crossbar.";

/// Seconds and size, for the dirty hash. A missing file is 0. This does not read the bytes.
pub fn file_stamp(path: &Path) -> u64 {
    let Ok(meta) = std::fs::metadata(path) else { return 0 };
    let secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    secs.wrapping_shl(32) | (meta.len() & 0xffff_ffff)
}

fn read_value(path: &Path) -> Result<serde_json::Value, &'static str> {
    let meta = std::fs::metadata(path).map_err(|_| "missing")?;
    if meta.len() > FILE_CAP {
        return Err("large");
    }
    let bytes = std::fs::read(path).map_err(|_| "unreadable")?;
    if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        return Ok(serde_json::json!({}));
    }
    serde_json::from_slice(&bytes).map_err(|_| "corrupt")
}

/// Reads one job pair's crossbar and its library. A missing file is an empty set. A corrupt file
/// is renamed `.bad` and comes back empty, so a later edit does not overwrite the copy.
pub fn load(dir: &Path, world: &str, main: &str, sub: &str) -> Book {
    let path = macros_path(dir, world);
    let root = match read_value(&path) {
        Ok(v) => v,
        Err("missing") => return Book::empty(true, None),
        Err("large") => return Book::empty(false, Some("Hotbars' macro file is too large to read.")),
        Err(_) => {
            let aside = path.with_extension("json.bad");
            let kept = std::fs::rename(&path, &aside).is_ok();
            return Book::empty(
                false,
                Some(if kept {
                    "Hotbars' macro file could not be read. A copy was kept aside."
                } else {
                    "Hotbars' macro file could not be read."
                }),
            );
        }
    };
    let sticky = read_value(&sticky_path(dir)).unwrap_or(serde_json::Value::Null);
    let mut book = Book { slots: empty_slots(), library: library_of(&root, &sticky, main), missing: false, bad: None };
    let Some(pads) = root.get(main).and_then(|j| j.get("pads")).and_then(|p| p.get(sub)).and_then(|s| s.as_object())
    else {
        return book;
    };
    for (i, slot) in book.slots.iter_mut().enumerate() {
        let side = SIDE_KEY[i / 8];
        let button = BUTTONS[i % 8];
        let Some(cell) = pads.get(side).and_then(|s| s.get(button)) else { continue };
        if let Some(filled) = slot_of(cell, &root, &sticky, main) {
            *slot = filled;
        }
    }
    book
}

fn library_of(root: &serde_json::Value, sticky: &serde_json::Value, main: &str) -> Vec<LibRow> {
    let mut out = Vec::new();
    let mut push = |id: &str, entry: &serde_json::Value| {
        if out.len() >= 200 {
            return;
        }
        let name = entry.get("name").and_then(|n| n.as_str()).unwrap_or("").trim();
        if name.is_empty() {
            return;
        }
        out.push(LibRow { id: id.to_string(), name: name.chars().take(48).collect() });
    };
    if let Some(lib) = root.get(main).and_then(|j| j.get("library")).and_then(|l| l.as_object()) {
        let mut ids: Vec<&String> = lib.keys().collect();
        ids.sort_by(|a, b| id_order(a, b));
        for id in ids {
            if let Some(entry) = lib.get(id) {
                push(id, entry);
            }
        }
    }
    if let Some(lib) = sticky.get("library").and_then(|l| l.as_object()) {
        let mut ids: Vec<&String> = lib.keys().filter(|id| id.starts_with('s')).collect();
        ids.sort();
        for id in ids {
            if let Some(entry) = lib.get(id) {
                push(id, entry);
            }
        }
    }
    out
}

fn id_order(a: &str, b: &str) -> std::cmp::Ordering {
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y),
        _ => a.cmp(b),
    }
}

fn slot_of(cell: &serde_json::Value, root: &serde_json::Value, sticky: &serde_json::Value, main: &str) -> Option<Slot> {
    let obj = cell.as_object()?;
    if let Some(id) = obj.get("ref").and_then(|r| r.as_str()) {
        let entry = entry_of(root, sticky, main, id)?;
        let lines = entry_lines(&entry);
        let name = entry.get("name").and_then(|n| n.as_str()).unwrap_or("").trim().to_string();
        return Some(Slot { name: if name.is_empty() { lines.first().cloned().unwrap_or_default() } else { name }, lines, face: Face::default() });
    }
    let lines = string_list(obj.get("lines"));
    let name = obj.get("name").and_then(|n| n.as_str()).unwrap_or("").trim().to_string();
    if name.is_empty() && lines.is_empty() {
        return None;
    }
    Some(Slot { name: if name.is_empty() { lines.first().cloned().unwrap_or_default() } else { name }, lines, face: Face::default() })
}

fn entry_of(root: &serde_json::Value, sticky: &serde_json::Value, main: &str, id: &str) -> Option<serde_json::Value> {
    if id.starts_with('s') {
        return sticky.get("library").and_then(|l| l.get(id)).cloned();
    }
    root.get(main).and_then(|j| j.get("library")).and_then(|l| l.get(id)).cloned()
}

fn entry_lines(entry: &serde_json::Value) -> Vec<String> {
    if let Some(group) = entry.get("group").and_then(|g| g.as_array()) {
        if let Some(first) = group.first() {
            return entry_lines(first);
        }
    }
    let mut out = Vec::new();
    if let Some(line) = entry.get("action").and_then(command_of) {
        out.push(line);
    }
    out.extend(string_list(entry.get("lines")));
    out.truncate(6);
    out
}

fn command_of(action: &serde_json::Value) -> Option<String> {
    let kind = action.get("kind").and_then(|k| k.as_str()).unwrap_or("");
    let name = action.get("name").and_then(|n| n.as_str()).unwrap_or("").trim();
    if name.is_empty() {
        return None;
    }
    let target = action.get("target").and_then(|t| t.as_str()).unwrap_or("").trim();
    let cmd = match kind {
        "ma" | "trust" => "ma",
        "ja" => "ja",
        "ws" => "ws",
        "pet" => "pet",
        "item" => "item",
        "equip" => {
            if target.is_empty() {
                return None;
            }
            return Some(format!("/equip {target} \"{}\"", name.replace('"', "")));
        }
        _ => return None,
    };
    Some(action_line(cmd, name, target))
}

fn string_list(v: Option<&serde_json::Value>) -> Vec<String> {
    let Some(arr) = v.and_then(|v| v.as_array()) else { return Vec::new() };
    arr.iter()
        .filter_map(|l| l.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(6)
        .map(|s| s.chars().take(120).collect())
        .collect()
}

/// The first `/ma`, `/ja`, `/ws`, `/pet` or `/item` on the slot. The name keeps the line's own case.
pub fn first_command(lines: &[String]) -> Option<(&'static str, String)> {
    for line in lines {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        let kind = if lower.starts_with("/magic ") || lower.starts_with("/ma ") {
            "ma"
        } else if lower.starts_with("/jobability ") || lower.starts_with("/ja ") {
            "ja"
        } else if lower.starts_with("/weaponskill ") || lower.starts_with("/ws ") {
            "ws"
        } else if lower.starts_with("/pet ") {
            "pet"
        } else if lower.starts_with("/item ") {
            "item"
        } else {
            continue;
        };
        let rest = trimmed.split_once(' ').map(|(_, r)| r).unwrap_or("");
        let name = quoted_name(rest);
        if !name.is_empty() {
            return Some((kind, name));
        }
    }
    None
}

fn quoted_name(rest: &str) -> String {
    let rest = rest.trim();
    if let Some(inner) = rest.strip_prefix('"') {
        inner.split('"').next().unwrap_or("").trim().to_string()
    } else {
        rest.split_whitespace().next().unwrap_or("").to_string()
    }
}

/// Fills `face` from the slot's lines. The lookups are the client's own tables.
pub fn bind_face(
    lines: &[String],
    spell: impl Fn(&str) -> Option<(u16, u32)>,
    ability: impl Fn(&str, &str) -> Option<AbilFacts>,
    item: impl Fn(&str) -> Option<u16>,
) -> Face {
    let Some((kind, name)) = first_command(lines) else { return Face::default() };
    match kind {
        "ma" => spell(&name).map(|(id, mp)| Face { spell: Some(id), mp, ..Face::default() }).unwrap_or_default(),
        "ja" | "ws" | "pet" => ability(&name, kind)
            .map(|a| Face {
                ability: Some(a.id),
                tp_need: if a.weaponskill { 1000 } else { 0 },
                timer: a.timer,
                pet: kind == "pet" || a.pet,
                ..Face::default()
            })
            .unwrap_or_default(),
        "item" => item(&name).map(|id| Face { item: Some(id), ..Face::default() }).unwrap_or_default(),
        _ => Face::default(),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AbilFacts {
    pub id: u16,
    pub timer: Option<u16>,
    pub weaponskill: bool,
    pub pet: bool,
}

/// Writes one slot and leaves the rest of the file. A missing file is created. A file that is too
/// large or not JSON is not replaced.
pub fn write_slot(dir: &Path, world: &str, main: &str, sub: &str, index: u8, put: &Put) -> Result<(), String> {
    if main.len() != 3 || !(sub == "-" || sub.len() == 3) {
        return Err("the job is not known yet".into());
    }
    let index = index as usize;
    if index >= 24 {
        return Err("that slot is not on the crossbar".into());
    }
    let path = macros_path(dir, world);
    let mut root = if path.is_file() {
        match read_value(&path) {
            Ok(v) => v,
            Err("large") => return Err("Hotbars' macro file is too large to change".into()),
            Err("missing") => serde_json::json!({}),
            Err(_) => return Err("Hotbars' macro file could not be read".into()),
        }
    } else {
        serde_json::json!({})
    };
    if !root.is_object() {
        return Err("Hotbars' macro file is not a macro book".into());
    }
    let side = SIDE_KEY[index / 8];
    let button = BUTTONS[index % 8];
    let pads = object_path(&mut root, &[main, "pads", sub, side])?;
    match put {
        Put::Clear => {
            if let Some(row) = pads.as_object_mut() {
                row.remove(button);
            }
        }
        Put::Ref(id) => {
            let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).take(12).collect();
            if id.is_empty() {
                return Err("that library entry has no id".into());
            }
            pads[button] = serde_json::json!({ "ref": id });
        }
        Put::Macro { name, lines } => {
            let name: String = name.chars().filter(|c| *c != '\n' && *c != '\r').take(48).collect();
            let lines: Vec<String> = lines.iter().map(|l| l.chars().take(120).collect()).filter(|s: &String| !s.is_empty()).take(6).collect();
            if name.is_empty() || lines.is_empty() {
                return Err("that action has no name".into());
            }
            pads[button] = serde_json::json!({ "name": name, "lines": lines });
        }
    }
    write_json(&path, &root)
}

fn object_path<'a>(root: &'a mut serde_json::Value, keys: &[&str]) -> Result<&'a mut serde_json::Value, String> {
    if keys.is_empty() {
        return if root.is_object() { Ok(root) } else { Err("Hotbars' macro file is not a macro book".into()) };
    }
    if !root.is_object() {
        return Err("Hotbars' macro file is not a macro book".into());
    }
    let key = keys[0];
    let obj = root.as_object_mut().ok_or("Hotbars' macro file is not a macro book")?;
    if !obj.get(key).is_some_and(|c| c.is_object()) {
        if obj.contains_key(key) {
            return Err("Hotbars' macro file is not a macro book".into());
        }
        obj.insert(key.to_string(), serde_json::json!({}));
    }
    let child = obj.get_mut(key).ok_or("Hotbars' macro file is not a macro book")?;
    object_path(child, &keys[1..])
}

fn write_json(path: &Path, v: &serde_json::Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let body = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    if body.len() as u64 > FILE_CAP {
        return Err("that would make Hotbars' macro file too large".into());
    }
    let tmp = path.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&tmp, body) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

/// One diamond. `rect` is in layout units, already shifted by `scroll`, and only when it meets `body`.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub index: u8,
    pub rect: [f32; 4],
}

/// The three layers, fitted to `body` when they can be, otherwise taller so the page scrolls.
/// Cells that miss `body` after `scroll` are left out.
pub fn board(body: [f32; 4], scroll: f32) -> (Vec<Cell>, f32) {
    let gap = 3.0_f32;
    let head = 16.0_f32;
    let margin = 4.0_f32;
    let inner_w = (body[2] - margin * 2.0).max(1.0);
    let inner_h = (body[3] - margin * 2.0).max(1.0);
    // Two diamonds of 3 columns, one gap between them, two gaps inside each.
    let cell_w = ((inner_w - gap * 5.0) / 6.0).floor().max(8.0);
    let cell_h = ((inner_h - head * 3.0 - gap * 8.0) / 9.0).floor();
    let cell = if cell_h >= 8.0 { cell_w.min(cell_h).min(72.0) } else { cell_w.min(36.0) };
    let diamond = cell * 3.0 + gap * 2.0;
    let row_w = diamond * 2.0 + gap;
    let row_h = head + diamond;
    let total = margin + 3.0 * row_h + 2.0 * gap;
    let spots: [(f32, f32); 4] = [(1.0, 0.0), (2.0, 1.0), (1.0, 2.0), (0.0, 1.0)];
    let mut cells = Vec::with_capacity(24);
    for layer in 0..3 {
        let top = body[1] + margin + layer as f32 * (row_h + gap) - scroll;
        let left = body[0] + (body[2] - row_w).max(margin) / 2.0;
        for diamond_i in 0..2 {
            let dx = left + diamond_i as f32 * (diamond + gap);
            for k in 0..4 {
                let (sx, sy) = spots[k];
                let index = (layer * 8 + diamond_i * 4 + k) as u8;
                let rect = [dx + sx * (cell + gap), top + head + sy * (cell + gap), cell, cell];
                if meets(rect, body) {
                    cells.push(Cell { index, rect });
                }
            }
        }
    }
    (cells, (total - body[3]).max(0.0))
}

fn meets(r: [f32; 4], body: [f32; 4]) -> bool {
    r[0] < body[0] + body[2] && r[0] + r[2] > body[0] && r[1] < body[1] + body[3] && r[1] + r[3] > body[1]
}

/// The list above a Back button. Rects are clipped to the list.
pub fn split_list(body: [f32; 4], target: f32, gap: f32) -> ([f32; 4], [f32; 4]) {
    let back_h = target.min(body[3] * 0.22).max(1.0);
    let back = [body[0], body[1] + body[3] - back_h, body[2], back_h];
    let list_h = (body[3] - back_h - gap).max(1.0);
    ([body[0], body[1], body[2], list_h], back)
}

pub fn visible_rows(list: [f32; 4], row_h: f32, n: usize, scroll: f32) -> Vec<(u16, [f32; 4])> {
    let mut out = Vec::new();
    let row_h = row_h.max(1.0);
    let scroll = scroll.max(0.0);
    let mut y = list[1] - (scroll % row_h);
    let bottom = list[1] + list[3];
    for i in (scroll / row_h).floor() as usize..n {
        if y >= bottom {
            break;
        }
        let top = y.max(list[1]);
        let h = (y + row_h - 1.0).min(bottom) - top;
        if h > 1.0
            && let Ok(id) = u16::try_from(i)
        {
            out.push((id, [list[0], top, list[2], h]));
        }
        y += row_h;
    }
    out
}

/// The catalogue install of Hotbars, the same fetch the Mods window uses. Tests do not download.
pub fn begin_install() -> std::sync::mpsc::Receiver<Result<String, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    if cfg!(test) {
        let _ = tx.send(Err("install is not run from tests".into()));
        return rx;
    }
    if !super::modsui::install_lock() {
        let _ = tx.send(Err("another install is already running".into()));
        return rx;
    }
    std::thread::spawn(move || {
        let result = install_hotbar();
        super::modsui::install_unlock();
        let _ = tx.send(result);
    });
    rx
}

fn install_hotbar() -> Result<String, String> {
    let entries = super::catalogue::fetch_from(super::catalogue::Source::Standard, super::catalogue::List::Mods, &[])
        .map_err(|e| format!("{e:#}"))?;
    let entry = entries.into_iter().find(|e| e.id == MOD_ID).ok_or("hotbar is not in the catalogue")?;
    let progress = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    super::catalogue::install(&entry, &super::catalogue::root_of(&entry), &progress, super::catalogue::Source::Standard, &[])
        .map_err(|e| format!("{e:#}"))
}

pub fn mod_installed() -> bool {
    crate::config::mods_dir().join(MOD_ID).join("mod.toml").is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_follows_the_triggers() {
        assert_eq!(layer(false, false), None);
        assert_eq!(layer(true, false), Some(Side::Lt));
        assert_eq!(layer(false, true), Some(Side::Rt));
        assert_eq!(layer(true, true), Some(Side::Both));
    }

    #[test]
    fn dimming_from_recast_mp_and_tp() {
        assert_eq!(dim(0.0, 8, 40, 0, 0, true), Dim::Ready);
        assert_eq!(dim(12.2, 8, 0, 1000, 0, false), Dim::Recast(13));
        assert_eq!(dim(0.0, 88, 40, 0, 3000, true), Dim::LowMp);
        assert_eq!(dim(0.0, 0, 100, 1000, 500, true), Dim::LowTp);
        assert_eq!(dim(0.0, 0, 100, 0, 3000, false), Dim::Cant);
        assert_eq!(dim(0.0, 0, 0, 0, 0, true), Dim::Ready);
        assert_eq!(recast_text(65), "1:05");
        assert_eq!(recast_text(9), "9");
    }

    #[test]
    fn a_slot_round_trips_through_the_mod_file() {
        let dir = std::env::temp_dir().join(format!("thor-cross-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let missing = load(&dir, "Asura", "WHM", "BLM");
        assert!(missing.missing && missing.slots.iter().all(|s| s.name.is_empty()));
        let put = Put::Macro { name: "Cure".into(), lines: vec!["/ma \"Cure\" <t>".into()] };
        write_slot(&dir, "Asura", "WHM", "BLM", 0, &put).unwrap();
        write_slot(&dir, "Asura", "WHM", "BLM", 9, &Put::Ref("4".into())).unwrap();
        let book = load(&dir, "Asura", "WHM", "BLM");
        assert_eq!(book.slots[0].name, "Cure");
        assert_eq!(book.slots[0].lines, vec!["/ma \"Cure\" <t>".to_string()]);
        assert!(book.slots[9].name.is_empty(), "a missing library id does not invent a name");
        // The reference is still in the file for the mod.
        let raw = std::fs::read_to_string(macros_path(&dir, "Asura")).unwrap();
        assert!(raw.contains("\"ref\""), "{raw}");
        assert!(raw.contains("WHM"));
        write_slot(&dir, "Asura", "WHM", "BLM", 0, &Put::Clear).unwrap();
        let cleared = load(&dir, "Asura", "WHM", "BLM");
        assert!(cleared.slots[0].name.is_empty());
        let after = std::fs::read_to_string(macros_path(&dir, "Asura")).unwrap();
        assert!(after.contains("\"ref\""), "clearing one slot leaves the other: {after}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_library_reference_resolves_and_a_bad_file_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("thor-cross-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = macros_path(&dir, "Asura");
        std::fs::write(
            &path,
            r#"{"WHM":{"library":{"3":{"name":"Cure","action":{"kind":"ma","name":"Cure","target":"t"},"lines":["/p curing"]}},"pads":{"-":{"lt":{"up":{"ref":"3"}}}}}}"#,
        )
        .unwrap();
        let book = load(&dir, "Asura", "WHM", "-");
        assert_eq!(book.slots[0].name, "Cure");
        assert_eq!(book.slots[0].lines[0], "/ma \"Cure\" <t>");
        assert_eq!(book.slots[0].lines[1], "/p curing");
        assert_eq!(book.library[0].id, "3");
        std::fs::write(&path, b"{not json").unwrap();
        let bad = load(&dir, "Asura", "WHM", "-");
        assert!(bad.bad.is_some());
        assert!(bad.slots.iter().all(|s| s.name.is_empty()));
        assert!(path.with_extension("json.bad").is_file());
        write_slot(&dir, "Asura", "WHM", "-", 4, &Put::Macro { name: "Fire".into(), lines: vec!["/ma \"Fire\" <t>".into()] })
            .unwrap();
        let again = load(&dir, "Asura", "WHM", "-");
        assert!(again.bad.is_none());
        assert_eq!(again.slots[4].name, "Fire");
        assert!(path.with_extension("json.bad").is_file(), "the copy stays");
        let huge = dir.join("macros-Huge.json");
        std::fs::write(&huge, vec![b'{' ; (FILE_CAP as usize) + 8]).unwrap();
        let big = load(&dir, "Huge", "WHM", "-");
        assert!(big.bad.is_some());
        assert!(huge.is_file(), "an oversized file is not renamed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_diamonds_stay_inside_and_do_not_overlap() {
        let body = [0.0, 40.0, 420.0, 520.0];
        let (cells, max) = board(body, 0.0);
        assert_eq!(cells.len(), 24);
        assert_eq!(max, 0.0);
        for i in 0..cells.len() {
            let a = cells[i].rect;
            assert!(a[0] >= body[0] - 0.1 && a[1] >= body[1] - 0.1);
            assert!(a[0] + a[2] <= body[0] + body[2] + 0.1);
            assert!(a[1] + a[3] <= body[1] + body[3] + 0.1);
            for b in cells.iter().skip(i + 1) {
                let c = b.rect;
                let overlap = a[0] < c[0] + c[2] - 0.4 && c[0] < a[0] + a[2] - 0.4 && a[1] < c[1] + c[3] - 0.4
                    && c[1] < a[1] + a[3] - 0.4;
                assert!(!overlap, "{a:?} {c:?}");
            }
        }
        let (short, max) = board([0.0, 0.0, 200.0, 70.0], 0.0);
        assert!(short.len() < 24 && short.len() > 0);
        assert!(max > 0.0);
        let (scrolled, _) = board([0.0, 0.0, 200.0, 70.0], max);
        assert!(!scrolled.is_empty());
    }

    #[test]
    fn a_line_names_its_action() {
        assert_eq!(first_command(&["/echo hi".into(), "/ma \"Cure II\" <t>".into()]).unwrap().1, "Cure II");
        assert_eq!(first_command(&["/ws \"Raging Axe\" <t>".into()]).unwrap().0, "ws");
        assert_eq!(aim(0x20), "t");
        assert_eq!(aim(0x01), "me");
        assert_eq!(job_pair(3, 4), Some(("WHM", "BLM")));
        assert_eq!(job_pair(0, 1), None);
        assert_eq!(job_pair(1, 0), Some(("WAR", "-")));
        let face = bind_face(
            &["/ma \"Cure\" <t>".into()],
            |n| (n == "Cure").then_some((1, 8)),
            |_, _| None,
            |_| None,
        );
        assert_eq!(face.spell, Some(1));
        assert_eq!(face.mp, 8);
        let ws = bind_face(
            &["/ws \"Raging Axe\" <t>".into()],
            |_| None,
            |n, _| (n == "Raging Axe").then_some(AbilFacts { id: 0x20, timer: None, weaponskill: true, pet: false }),
            |_| None,
        );
        assert_eq!(ws.tp_need, 1000);
    }
}
