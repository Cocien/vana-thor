//! Camps tab and GM page for the companion. Commands are the chat line a player would type (`!…`).
//! Nothing here sends a packet. The game's own say path does, once the page asks it to.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// What the keyboard is filling in, instead of the chat line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    CampName,
    Goto,
    Bring,
    GotoId,
    Spawn,
    Zone,
}

/// A destructive tap waiting for a second tap on the same button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pending {
    Bring(String),
    Spawn(String),
    Zone(String),
    Maps,
    Weather(i32),
    Remove(String),
}

/// One camp spot from a `BOTCAMP` object. `id` empty is a text reply, not a spot.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub op: String,
    pub id: String,
    pub zone: u16,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub r: f32,
    pub lo: i32,
    pub hi: i32,
    pub name: String,
    pub kind: String,
    pub on: bool,
    pub dist: f32,
    pub bots: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CampMsg {
    Spot(Spot),
    Text { op: String, text: String },
}

/// Spots from the last `near` or `list` reply, plus the one-line server note.
#[derive(Clone, Debug, PartialEq)]
pub struct CampView {
    pub spots: Vec<Spot>,
    pub status: String,
    /// The next near/list spot replaces `spots`. Set when a refresh is sent.
    pub fresh: bool,
    list_op: Option<String>,
}

impl CampView {
    pub const fn new() -> Self {
        Self { spots: Vec::new(), status: String::new(), fresh: true, list_op: None }
    }
}

/// Open and Refresh. `near` is the command the page sends; it returns the closest spot.
/// Current-zone camps. `near` returns only the closest spot, so the tab asks for `list`.
pub const REFRESH: &str = "!botcamp list --json";

const RADIUS_MIN: i32 = 15;
const RADIUS_MAX: i32 = 120;

/// A system line the chat log and the Chat tab must not keep. Only a `BOTCAMP` line this page
/// can apply: the chat packet holds 150 bytes, and a cut that loses a field stays in the log.
pub fn hide_from_log(line: &str) -> bool {
    line.lines().any(|l| l.trim_start().starts_with("BOTCAMP ")) && parse_botcamp(line).is_some()
}

/// Lines that stay in the log. A `BOTCAMP` line is dropped whole, including a system header on it.
pub fn visible_log<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    lines.into_iter().filter(|l| !hide_from_log(l)).collect()
}

/// `BOTCAMP {json}` as `jsonOf` / `pushText` write it. Empty `id` is a text reply (`name` is the text).
pub fn parse_botcamp(line: &str) -> Option<CampMsg> {
    let raw = line.lines().find(|l| l.trim_start().starts_with("BOTCAMP "))?;
    let json = raw.trim_start().strip_prefix("BOTCAMP ")?.trim();
    let obj = parse_object(json)?;
    let op = obj.string("op")?;
    let id = obj.string("id")?;
    let name = obj.string("name").unwrap_or_default();
    if id.is_empty() {
        return Some(CampMsg::Text { op, text: name });
    }
    Some(CampMsg::Spot(Spot {
        op,
        id,
        zone: obj.number("zone")? as u16,
        x: obj.number("x")?,
        y: obj.number("y")?,
        z: obj.number("z")?,
        r: obj.number("r")?,
        lo: obj.number("lo")? as i32,
        hi: obj.number("hi")? as i32,
        name,
        kind: obj.string("kind")?,
        on: obj.bool("on")?,
        dist: {
            // jsonOf writes dist as `-1` or one decimal. A 150-byte cut can end on a digit of
            // `100.0`, and that prefix must not become a distance.
            let (dist, dotted) = obj.number_dotted("dist")?;
            if !obj.closed && dist >= 0.0 && !dotted {
                return None;
            }
            dist
        },
        // `bots` is the last field. A 150-byte chat line often ends inside it.
        bots: obj.number("bots").map(|n| n as i32).unwrap_or(0),
    }))
}

/// Fold one reply line into the list. A near/list spot replaces the list on a fresh refresh, then
/// further spots of that same op append. A text note sets the status line.
pub fn apply_camp(view: &mut CampView, line: &str) -> bool {
    let Some(msg) = parse_botcamp(line) else { return false };
    match msg {
        CampMsg::Text { op, text } => {
            view.status = text.clone();
            if text.starts_with("No camp spot") {
                view.spots.clear();
                view.fresh = false;
                view.list_op = Some(op);
            }
            true
        }
        CampMsg::Spot(spot) => {
            let listing = spot.op == "near" || spot.op == "list";
            if spot.op == "remove" {
                view.spots.retain(|s| s.id != spot.id);
                return true;
            }
            if listing && (view.fresh || view.list_op.as_deref() != Some(spot.op.as_str())) {
                view.spots.clear();
                view.list_op = Some(spot.op.clone());
                view.fresh = false;
            }
            if let Some(i) = view.spots.iter().position(|s| s.id == spot.id) {
                view.spots[i] = spot;
            } else {
                view.spots.push(spot);
            }
            true
        }
    }
}

/// Inside the radius, outside it, or another zone (a negative distance).
pub fn place(spot: &Spot) -> &'static str {
    if spot.dist < 0.0 {
        "other zone"
    } else if spot.dist <= spot.r {
        "inside"
    } else {
        "outside"
    }
}

/// Screen circle for one spot. Same transform as a map dot: span across the map width, player at
/// the centre minus pan, x to the right, world z up the screen.
pub fn map_circle(
    spot_x: f32,
    spot_z: f32,
    radius: f32,
    player_x: f32,
    player_z: f32,
    px_per_yalm: f32,
    area: [f32; 4],
    span: f32,
    pan: [f32; 2],
) -> [f32; 3] {
    let z = area[2] / span.max(1.0);
    let s = px_per_yalm;
    let (cx, cy) = (area[0] + area[2] / 2.0, area[1] + area[3] / 2.0);
    let (px, py) = (player_x * s, -player_z * s);
    let at_x = cx + (spot_x * s - px) * z - pan[0];
    let at_y = cy + (-spot_z * s - py) * z - pan[1];
    [at_x, at_y, (radius.max(0.0) * s * z).max(0.0)]
}

/// Circles for the spots in `zone`. Off spots are included (drawn grey). Other zones are not.
pub fn map_circles(
    spots: &[Spot],
    zone: u16,
    player: [f32; 2],
    px_per_yalm: f32,
    area: [f32; 4],
    span: f32,
    pan: [f32; 2],
) -> Vec<([f32; 3], bool)> {
    spots
        .iter()
        .filter(|s| s.zone == zone)
        .map(|s| (map_circle(s.x, s.z, s.r, player[0], player[1], px_per_yalm, area, span, pan), s.on))
        .collect()
}

/// Level band the mark steppers open on: the character's level, two below and two above, clamped 1–99.
pub fn band_for(level: u8) -> (i32, i32) {
    let lv = i32::from(level.max(1)).min(99);
    ((lv - 2).max(1), (lv + 2).min(99))
}

pub fn step_band(lo: i32, hi: i32, high: bool, dir: i32) -> (i32, i32) {
    let (mut lo, mut hi) = (lo.clamp(1, 99), hi.clamp(1, 99));
    if lo > hi {
        std::mem::swap(&mut lo, &mut hi);
    }
    if high {
        hi = (hi + dir).clamp(lo, 99);
    } else {
        lo = (lo + dir).clamp(1, hi);
    }
    (lo, hi)
}

pub fn step_speed(speed: i32, dir: i32) -> i32 {
    (speed + dir * 10).clamp(-1, 255)
}

pub fn step_weather(weather: i32, dir: i32) -> i32 {
    (weather + dir).clamp(0, 19)
}

pub fn stepped_radius(current: f32, dir: i32) -> i32 {
    let base = current.round() as i32;
    (base + dir * 5).clamp(RADIUS_MIN, RADIUS_MAX)
}

fn clean_camp_name(text: &str) -> String {
    text.split_whitespace().filter(|w| *w != "--json").collect::<Vec<_>>().join(" ")
}

pub fn cmd_add(lo: i32, hi: i32, name: &str) -> String {
    let (lo, hi) = step_band(lo, hi, false, 0);
    let name = clean_camp_name(name);
    if name.is_empty() {
        format!("!botcamp add {lo} {hi} --json")
    } else {
        format!("!botcamp add {lo} {hi} {name} --json")
    }
}

pub fn cmd_toggle(spot: &Spot) -> String {
    let verb = if spot.on { "off" } else { "on" };
    format!("!botcamp {verb} {} --json", spot.id)
}

pub fn cmd_radius(spot: &Spot, dir: i32) -> Option<String> {
    let next = stepped_radius(spot.r, dir);
    if next == spot.r.round() as i32 {
        return None;
    }
    Some(format!("!botcamp radius {} {next} --json", spot.id))
}

pub fn cmd_remove(id: &str) -> String {
    format!("!botcamp remove {id} --json")
}

pub fn player_word(text: &str) -> Option<String> {
    let word = text.split_whitespace().next()?.trim();
    if word.is_empty() || word.starts_with('!') || word.contains("--") {
        return None;
    }
    Some(word.to_string())
}

pub fn parse_id(text: &str) -> Option<u32> {
    let t = text.trim();
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse().ok().filter(|&n| n > 0)
}

pub fn id_ask(ask: Ask) -> bool {
    matches!(ask, Ask::GotoId | Ask::Spawn | Ask::Zone)
}

/// The chat line to run. A leading `/say` keeps the current channel (tell, party, linkshell)
/// from swallowing a `!` command. The say text is still `!…`, which the server treats as GM.
pub fn say_line(line: &str) -> String {
    let line = line.trim();
    if line.starts_with('/') { line.to_string() } else { format!("/say {line}") }
}

/// One chat packet per second. The first line goes now; the refresh, if any, waits.
pub fn paced(lines: &[String]) -> (Option<String>, Option<String>) {
    let mut it = lines.iter();
    (it.next().map(|s| say_line(s)), it.next().map(|s| say_line(s)))
}

pub fn ask_label(ask: Ask) -> &'static str {
    match ask {
        Ask::CampName => "Camp name: ",
        Ask::Goto => "Goto: ",
        Ask::Bring => "Bring: ",
        Ask::GotoId => "Mob or NPC id: ",
        Ask::Spawn => "Spawn id: ",
        Ask::Zone => "Zone id: ",
    }
}

/// What one GM button does. `name` and `number` are the keyboard result already stored on a confirm.
#[derive(Clone, Debug, PartialEq)]
pub struct GmOut {
    pub line: Option<String>,
    pub pending: Option<Pending>,
    pub ask: Option<Ask>,
    pub speed: i32,
    pub weather: i32,
    pub listen: bool,
}

/// 0 pos, 1 time, 2 hide, 3 god mode, 4 goto, 5 bring, 6 goto id, 7 spawn, 8 zone, 9 all maps,
/// 10 speed −, 11 speed +, 12 weather −, 13 weather +, 14 weather.
pub fn press_gm(id: u8, pending: Option<Pending>, speed: i32, weather: i32) -> GmOut {
    let mut out = GmOut { line: None, pending: None, ask: None, speed, weather, listen: false };
    let send = |out: &mut GmOut, line: String| {
        out.line = Some(line);
        out.listen = true;
    };
    match id {
        0 => send(&mut out, "!pos".into()),
        1 => send(&mut out, "!time".into()),
        2 => send(&mut out, "!hide".into()),
        3 => send(&mut out, "!godmode".into()),
        4 => out.ask = Some(Ask::Goto),
        5 => match pending {
            Some(Pending::Bring(n)) if !n.is_empty() => send(&mut out, format!("!bring {n}")),
            _ => out.ask = Some(Ask::Bring),
        },
        6 => out.ask = Some(Ask::GotoId),
        7 => match pending {
            Some(Pending::Spawn(n)) if parse_id(&n).is_some() => send(&mut out, format!("!spawnmob {n}")),
            _ => out.ask = Some(Ask::Spawn),
        },
        8 => match pending {
            Some(Pending::Zone(n)) if parse_id(&n).is_some() => send(&mut out, format!("!zone {n}")),
            _ => out.ask = Some(Ask::Zone),
        },
        9 => match pending {
            Some(Pending::Maps) => send(&mut out, "!addallmaps".into()),
            _ => out.pending = Some(Pending::Maps),
        },
        10 | 11 => {
            let next = step_speed(speed, if id == 10 { -1 } else { 1 });
            out.speed = next;
            if next != speed {
                send(&mut out, format!("!speed {next}"));
            }
        }
        12 | 13 => {
            out.weather = step_weather(weather, if id == 12 { -1 } else { 1 });
        }
        14 => match pending {
            Some(Pending::Weather(n)) if n == weather => send(&mut out, format!("!setweather {weather}")),
            _ => out.pending = Some(Pending::Weather(weather)),
        },
        _ => {}
    }
    out
}

/// Enter on the keyboard prompt.
#[derive(Clone, Debug, PartialEq)]
pub struct AskDone {
    pub line: Option<String>,
    pub pending: Option<Pending>,
    pub camp_name: Option<String>,
    pub listen: bool,
    /// Page to show after: 6 GM, 7 Camps.
    pub tab: u8,
}

pub fn finish_ask(ask: Ask, text: &str) -> AskDone {
    let mut done = AskDone { line: None, pending: None, camp_name: None, listen: false, tab: 6 };
    match ask {
        Ask::CampName => {
            done.camp_name = Some(clean_camp_name(text));
            done.tab = 7;
        }
        Ask::Goto => {
            if let Some(name) = player_word(text) {
                done.line = Some(format!("!goto {name}"));
                done.listen = true;
                done.pending = None;
            }
        }
        Ask::Bring => {
            if let Some(name) = player_word(text) {
                done.pending = Some(Pending::Bring(name));
            }
        }
        Ask::GotoId => {
            if let Some(id) = parse_id(text) {
                done.line = Some(format!("!gotoid {id}"));
                done.listen = true;
            }
        }
        Ask::Spawn => {
            if let Some(id) = parse_id(text) {
                done.pending = Some(Pending::Spawn(id.to_string()));
            }
        }
        Ask::Zone => {
            if let Some(id) = parse_id(text) {
                done.pending = Some(Pending::Zone(id.to_string()));
            }
        }
    }
    done
}

#[derive(Clone, Debug, PartialEq)]
pub struct CampOut {
    pub lines: Vec<String>,
    pub pending: Option<Pending>,
    pub ask: bool,
    pub lo: i32,
    pub hi: i32,
    pub fresh: bool,
}

fn camp_base(lo: i32, hi: i32) -> CampOut {
    CampOut { lines: Vec::new(), pending: None, ask: false, lo, hi, fresh: false }
}

/// Header buttons: 0 refresh, 1 mark, 2 lo −, 3 lo +, 4 hi −, 5 hi +, 6 name.
pub fn press_camp(id: u8, pending: Option<Pending>, lo: i32, hi: i32, name: &str) -> CampOut {
    let _ = pending;
    let mut out = camp_base(lo, hi);
    match id {
        0 => {
            out.lines.push(REFRESH.into());
            out.fresh = true;
        }
        1 => {
            out.lines.push(cmd_add(lo, hi, name));
            out.lines.push(REFRESH.into());
            out.fresh = true;
        }
        2 => out.lo = step_band(lo, hi, false, -1).0,
        3 => {
            let (lo, hi) = step_band(lo, hi, false, 1);
            out.lo = lo;
            out.hi = hi;
        }
        4 => {
            let (lo, hi) = step_band(lo, hi, true, -1);
            out.lo = lo;
            out.hi = hi;
        }
        5 => out.hi = step_band(lo, hi, true, 1).1,
        6 => out.ask = true,
        _ => {}
    }
    // A header tap is not the confirm of a remove.
    if !matches!(id, 2 | 3 | 4 | 5) {
        out.pending = None;
    } else {
        out.pending = pending;
    }
    out
}

/// 0 on/off, 1 radius −, 2 radius +, 3 remove.
pub fn press_spot(action: u8, spot: &Spot, pending: Option<Pending>) -> CampOut {
    let mut out = camp_base(0, 0);
    match action {
        0 => {
            out.lines.push(cmd_toggle(spot));
            out.lines.push(REFRESH.into());
            out.fresh = true;
        }
        1 => {
            if let Some(line) = cmd_radius(spot, -1) {
                out.lines.push(line);
                out.lines.push(REFRESH.into());
                out.fresh = true;
            }
        }
        2 => {
            if let Some(line) = cmd_radius(spot, 1) {
                out.lines.push(line);
                out.lines.push(REFRESH.into());
                out.fresh = true;
            }
        }
        3 => match pending {
            Some(Pending::Remove(id)) if id == spot.id => {
                out.lines.push(cmd_remove(&spot.id));
                out.lines.push(REFRESH.into());
                out.fresh = true;
            }
            _ => out.pending = Some(Pending::Remove(spot.id.clone())),
        },
        _ => out.pending = pending,
    }
    out
}

/// Newest first, six names, no duplicates.
pub fn remember_name(names: &mut Vec<String>, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    names.retain(|n| n != name);
    names.insert(0, name.to_string());
    names.truncate(6);
}

struct Mail {
    camp: Vec<String>,
    gm: Vec<String>,
    gm_until: Option<Instant>,
}

fn mail() -> std::sync::MutexGuard<'static, Mail> {
    static MAIL: Mutex<Mail> = Mutex::new(Mail { camp: Vec::new(), gm: Vec::new(), gm_until: None });
    MAIL.lock().unwrap_or_else(|e| e.into_inner())
}

fn system_kind(kind: u8) -> bool {
    matches!(kind, 6 | 7 | 0x1d)
}

/// The page is waiting for the server's system lines from a GM button.
pub fn arm_gm_listen() {
    mail().gm_until = Some(Instant::now() + Duration::from_secs(4));
}

pub fn stash_hidden(line: &str) {
    let mut box_ = mail();
    box_.camp.push(line.to_string());
    let extra = box_.camp.len().saturating_sub(64);
    if extra > 0 {
        box_.camp.drain(..extra);
    }
}

/// Copy a system line into the GM status while a button's reply window is open. The log still shows it.
pub fn note_gm_reply(kind: u8, line: &str) {
    if !system_kind(kind) {
        return;
    }
    let mut box_ = mail();
    let live = box_.gm_until.is_some_and(|t| Instant::now() < t);
    if !live {
        return;
    }
    let Some(text) = reply_body(line) else { return };
    box_.gm.push(text);
    let extra = box_.gm.len().saturating_sub(8);
    if extra > 0 {
        box_.gm.drain(..extra);
    }
}

fn reply_body(line: &str) -> Option<String> {
    let text = line
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.contains("SystemMessage") && !l.starts_with("BOTCAMP "))
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() { None } else { Some(text) }
}

pub fn take_mail() -> (Vec<String>, Vec<String>) {
    let mut box_ = mail();
    (std::mem::take(&mut box_.camp), std::mem::take(&mut box_.gm))
}

struct Obj {
    keys: Vec<(String, Val)>,
    /// A `}` was seen. A chat line cut at 150 bytes has no closer.
    closed: bool,
}

enum Val {
    Str(String),
    /// The number, and whether its text had a decimal point.
    Num(f32, bool),
    Bool(bool),
}

impl Obj {
    fn string(&self, key: &str) -> Option<String> {
        self.keys.iter().rev().find(|(k, _)| k == key).and_then(|(_, v)| match v {
            Val::Str(s) => Some(s.clone()),
            _ => None,
        })
    }

    fn number(&self, key: &str) -> Option<f32> {
        self.number_dotted(key).map(|(n, _)| n)
    }

    fn number_dotted(&self, key: &str) -> Option<(f32, bool)> {
        self.keys.iter().rev().find(|(k, _)| k == key).and_then(|(_, v)| match v {
            Val::Num(n, dotted) if n.is_finite() => Some((*n, *dotted)),
            _ => None,
        })
    }

    fn bool(&self, key: &str) -> Option<bool> {
        self.keys.iter().rev().find(|(k, _)| k == key).and_then(|(_, v)| match v {
            Val::Bool(b) => Some(*b),
            _ => None,
        })
    }
}

fn parse_object(text: &str) -> Option<Obj> {
    let mut p = Parser { s: text.as_bytes(), i: 0 };
    p.skip();
    if p.peek() != Some(b'{') {
        return None;
    }
    p.i += 1;
    let mut keys = Vec::new();
    let mut closed = false;
    loop {
        p.skip();
        if p.peek() == Some(b'}') {
            p.i += 1;
            closed = true;
            break;
        }
        // The chat packet stops at 150 bytes, often in the middle of the last field.
        if p.peek().is_none() {
            break;
        }
        if !keys.is_empty() {
            if p.peek() != Some(b',') {
                break;
            }
            p.i += 1;
            p.skip();
            if p.peek().is_none() {
                break;
            }
        }
        let Some(key) = p.string() else { break };
        p.skip();
        if p.peek() != Some(b':') {
            break;
        }
        p.i += 1;
        p.skip();
        let Some(val) = p.value() else { break };
        keys.push((key, val));
    }
    p.skip();
    if closed && p.i != p.s.len() {
        return None;
    }
    if keys.is_empty() { None } else { Some(Obj { keys, closed }) }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn skip(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    fn value(&mut self) -> Option<Val> {
        match self.peek()? {
            b'"' => Some(Val::Str(self.string()?)),
            b't' => self.lit(b"true").then_some(Val::Bool(true)),
            b'f' => self.lit(b"false").then_some(Val::Bool(false)),
            b'-' | b'0'..=b'9' => {
                let (n, dotted) = self.number()?;
                Some(Val::Num(n, dotted))
            }
            _ => None,
        }
    }

    fn lit(&mut self, word: &[u8]) -> bool {
        if self.s[self.i..].starts_with(word) {
            self.i += word.len();
            true
        } else {
            false
        }
    }

    fn number(&mut self) -> Option<(f32, bool)> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        let digits = self.i;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.i += 1;
        }
        if self.i == digits {
            return None;
        }
        let mut dotted = false;
        if self.peek() == Some(b'.') {
            self.i += 1;
            let frac = self.i;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.i += 1;
            }
            if self.i == frac {
                return None;
            }
            dotted = true;
        }
        let text = std::str::from_utf8(&self.s[start..self.i]).ok()?;
        Some((text.parse().ok()?, dotted))
    }

    fn string(&mut self) -> Option<String> {
        if self.peek() != Some(b'"') {
            return None;
        }
        self.i += 1;
        let mut out = String::new();
        while let Some(c) = self.peek() {
            self.i += 1;
            match c {
                b'"' => return Some(out),
                b'\\' => {
                    let e = self.peek()?;
                    self.i += 1;
                    match e {
                        b'"' | b'\\' | b'/' => out.push(e as char),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex = self.s.get(self.i..self.i + 4)?;
                            self.i += 4;
                            let text = std::str::from_utf8(hex).ok()?;
                            let code = u32::from_str_radix(text, 16).ok()?;
                            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        }
                        _ => return None,
                    }
                }
                c if c < 0x20 => return None,
                c if c < 0x80 => out.push(c as char),
                _ => {
                    self.i -= 1;
                    let rest = std::str::from_utf8(&self.s[self.i..]).ok()?;
                    let ch = rest.chars().next()?;
                    self.i += ch.len_utf8();
                    out.push(ch);
                }
            }
        }
        None
    }
}

/// One focusable control. `sub` is the spot action (on/off, radius, remove); otherwise 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Btn {
    pub id: u8,
    pub sub: u8,
    pub rect: [f32; 4],
}

fn shown(view: [f32; 4], cy: f32, h: f32, scroll: f32) -> bool {
    let y = view[1] + cy - scroll;
    y >= view[1] - 0.4 && y + h <= view[1] + view[3] + 0.4
}

fn content_view(body: [f32; 4], gap: f32, status_h: f32) -> [f32; 4] {
    let view_h = (body[3] - status_h - gap).max(1.0);
    [body[0], body[1], body[2], view_h]
}

/// The GM status box. Tall enough for two reply lines, and never the whole page.
pub fn gm_status_h(body_h: f32, target: f32) -> f32 {
    (target * 2.4).min(body_h * 0.4).max(target.min(body_h))
}

fn flow_ids(view: [f32; 4], mut cy: f32, scroll: f32, t: f32, gap: f32, ids: &[u8]) -> (f32, Vec<Btn>) {
    let bw = (t * 2.6).min(view[2]).max(t.min(view[2]));
    let mut x = view[0];
    let mut out = Vec::new();
    for id in ids {
        if x > view[0] + 0.4 && x + bw > view[0] + view[2] + 0.4 {
            x = view[0];
            cy += t + gap;
        }
        if shown(view, cy, t, scroll) {
            out.push(Btn { id: *id, sub: 0, rect: [x, view[1] + cy - scroll, bw, t] });
        }
        x += bw + gap;
    }
    (cy + t + gap, out)
}

/// GM buttons that are on screen. Recent names, then the command grid, then the two steppers.
pub fn gm_buttons(body: [f32; 4], target: f32, gap: f32, scroll: f32, names: usize) -> (Vec<Btn>, Vec<Btn>) {
    let view = content_view(body, gap, gm_status_h(body[3], target));
    let t = target;
    let mut cy = t;
    let mut picks = Vec::new();
    let n = names.min(6);
    if n > 0 {
        let bw = ((view[2] - gap * (n.saturating_sub(1) as f32)) / n as f32).max(1.0);
        if shown(view, cy, t, scroll) {
            for i in 0..n {
                let r = [view[0] + i as f32 * (bw + gap), view[1] + cy - scroll, bw.min(view[2]), t];
                picks.push(Btn { id: i as u8, sub: 0, rect: r });
            }
        }
        cy += t + gap;
    }
    let ids = [0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 14];
    let (cy, mut buttons) = flow_ids(view, cy, scroll, t, gap, &ids);
    let (cy, speed) = step_buttons(view, cy, scroll, t, gap, 10, 11);
    buttons.extend(speed);
    let (_, weather) = step_buttons(view, cy, scroll, t, gap, 12, 13);
    buttons.extend(weather);
    (picks, buttons)
}

fn step_buttons(view: [f32; 4], cy: f32, scroll: f32, t: f32, gap: f32, down: u8, up: u8) -> (f32, Vec<Btn>) {
    let bw = t.min(view[2]);
    let mut out = Vec::new();
    if shown(view, cy, t, scroll) {
        let y = view[1] + cy - scroll;
        out.push(Btn { id: down, sub: 0, rect: [view[0], y, bw, t] });
        let x = (view[0] + view[2] - bw).max(view[0]);
        out.push(Btn { id: up, sub: 0, rect: [x, y, bw, t] });
    }
    (cy + t + gap, out)
}

/// Camp header buttons, then each spot's On/Off, radius and Remove.
pub fn camp_buttons(body: [f32; 4], target: f32, gap: f32, scroll: f32, spots: usize) -> (Vec<Btn>, Vec<Btn>) {
    let status_h = target.min(body[3]);
    let view = content_view(body, gap, status_h);
    let t = target;
    let cy = t;
    let (mut cy, header) = flow_ids(view, cy, scroll, t, gap, &[0, 1, 2, 3, 4, 5, 6]);
    let wide = view[2] >= t * 4.0 + gap * 3.0;
    let mut actions = Vec::new();
    for i in 0..spots.min(255) {
        cy += t;
        let i = i as u8;
        if wide {
            let bw = ((view[2] - gap * 3.0) / 4.0).max(1.0);
            if shown(view, cy, t, scroll) {
                let y = view[1] + cy - scroll;
                for (n, action) in [0u8, 1, 2, 3].into_iter().enumerate() {
                    let r = [view[0] + n as f32 * (bw + gap), y, bw, t];
                    actions.push(Btn { id: i, sub: action, rect: r });
                }
            }
            cy += t + gap;
        } else {
            let bw = ((view[2] - gap) / 2.0).max(1.0);
            for pair in [[0u8, 1], [2, 3]] {
                if shown(view, cy, t, scroll) {
                    let y = view[1] + cy - scroll;
                    for (n, action) in pair.into_iter().enumerate() {
                        let r = [view[0] + n as f32 * (bw + gap), y, bw, t];
                        actions.push(Btn { id: i, sub: action, rect: r });
                    }
                }
                cy += t + gap;
            }
        }
    }
    (header, actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `jsonOf` writes a spot (`near`, inside the radius).
    const SPOT: &str = concat!(
        r#"BOTCAMP {"op":"near","id":"gm-3","zone":101,"x":-120.5,"y":4.0,"z":88.2,"r":40.0,"#,
        r#""lo":20,"hi":24,"name":"creek","kind":"gm","on":true,"dist":12.4,"bots":2}"#
    );
    /// As `jsonOf` writes a built spot from `list`, another zone (`dist` is -1, not -1.0).
    const BUILT: &str = concat!(
        r#"BOTCAMP {"op":"list","id":"1842","zone":102,"x":10.0,"y":0.0,"z":-5.5,"r":25.0,"#,
        r#""lo":40,"hi":45,"name":"La Theine Plateau spot 1","kind":"built","on":false,"dist":-1,"bots":0}"#
    );
    /// As `pushText` writes a note: empty id, `on` false, `dist` -1, the text in `name`.
    const NOTE: &str = concat!(
        r#"BOTCAMP {"op":"near","id":"","zone":0,"x":0.0,"y":0.0,"z":0.0,"r":0.0,"lo":0,"hi":0,"#,
        r#""name":"CAMP_SPOTS is off. Bots are using the built spots only.","kind":"gm","on":false,"dist":-1,"bots":0}"#
    );

    #[test]
    fn real_lines_parse_spots_and_text() {
        let CampMsg::Spot(s) = parse_botcamp(SPOT).unwrap() else { panic!("spot") };
        assert_eq!(s.op, "near");
        assert_eq!(s.id, "gm-3");
        assert_eq!(s.zone, 101);
        assert!((s.x - -120.5).abs() < 0.01);
        assert!((s.z - 88.2).abs() < 0.01);
        assert!((s.r - 40.0).abs() < 0.01);
        assert_eq!((s.lo, s.hi, s.bots), (20, 24, 2));
        assert!(s.on);
        assert_eq!(place(&s), "inside");

        let CampMsg::Spot(b) = parse_botcamp(BUILT).unwrap() else { panic!("built") };
        assert_eq!(b.kind, "built");
        assert!(!b.on);
        assert_eq!(place(&b), "other zone");

        let CampMsg::Text { op, text } = parse_botcamp(NOTE).unwrap() else { panic!("text") };
        assert_eq!(op, "near");
        assert_eq!(text, "CAMP_SPOTS is off. Bots are using the built spots only.");
    }

    #[test]
    fn escaped_name_and_malformed_lines() {
        let line = r#"BOTCAMP {"op":"add","id":"gm-1","zone":1,"x":0.0,"y":0.0,"z":0.0,"r":40.0,"lo":1,"hi":3,"name":"say \"hi\"","kind":"gm","on":true,"dist":0.0,"bots":0}"#;
        let CampMsg::Spot(s) = parse_botcamp(line).unwrap() else { panic!("spot") };
        assert_eq!(s.name, "say \"hi\"");

        let unicode = r#"BOTCAMP {"op":"add","id":"","zone":0,"x":0.0,"y":0.0,"z":0.0,"r":0.0,"lo":0,"hi":0,"name":"a\u0042c","kind":"gm","on":false,"dist":-1,"bots":0}"#;
        let CampMsg::Text { text, .. } = parse_botcamp(unicode).unwrap() else { panic!("text") };
        assert_eq!(text, "aBc");

        assert!(parse_botcamp("BOTCAMP {not json").is_none());
        assert!(parse_botcamp(r#"BOTCAMP {"op":"near"}"#).is_none());
        assert!(parse_botcamp("BOTCAMP").is_none());
        assert!(parse_botcamp("hello").is_none());
        assert!(parse_botcamp("BOTCAMP {\"op\":\"near\",\"id\":\"gm-1\"} trailing").is_none());
    }

    #[test]
    fn a_list_maps_to_circles_in_this_zone() {
        let mut view = CampView::new();
        assert!(apply_camp(&mut view, BUILT));
        assert!(apply_camp(&mut view, SPOT));
        // A later near replaces the list. The built spot was a different op, so it was cleared.
        assert_eq!(view.spots.len(), 1);
        assert_eq!(view.spots[0].id, "gm-3");

        let mut listed = CampView::new();
        listed.fresh = true;
        assert!(apply_camp(&mut listed, BUILT));
        let second = BUILT.replace("\"id\":\"1842\"", "\"id\":\"1843\"");
        assert!(apply_camp(&mut listed, &second));
        assert_eq!(listed.spots.len(), 2, "the same list op appends");

        let circles = map_circles(&listed.spots, 102, [100.0, 200.0], 2.0, [10.0, 20.0, 256.0, 256.0], 256.0, [0.0, 0.0]);
        assert_eq!(circles.len(), 2);
        assert!(!circles[0].1, "off is still drawn");
        // player (100, 200), spot x 10 z -5.5, s = 2, span 256, area origin (10, 20)
        // z = 1, centre (138, 148), px = 200, py = -400
        // at_x = 138 + (20 - 200) = -42, at_y = 148 + (11 - -400) = 559, rad = 50
        let [x, y, rad] = circles[0].0;
        assert!((x - -42.0).abs() < 0.01, "{x}");
        assert!((y - 559.0).abs() < 0.01, "{y}");
        assert!((rad - 50.0).abs() < 0.01, "{rad}");

        let here = map_circles(&listed.spots, 101, [0.0, 0.0], 1.0, [0.0, 0.0, 100.0, 100.0], 100.0, [4.0, -3.0]);
        assert!(here.is_empty(), "another zone is not drawn");

        let [x, y, rad] = map_circle(110.0, 200.0, 10.0, 100.0, 200.0, 2.0, [10.0, 20.0, 256.0, 256.0], 256.0, [4.0, -3.0]);
        // unpanned at (158, 148), pan subtracts (4, -3)
        assert!((x - 154.0).abs() < 0.01 && (y - 151.0).abs() < 0.01 && (rad - 20.0).abs() < 0.01, "{x} {y} {rad}");
    }

    #[test]
    fn a_note_sets_the_status_and_an_empty_zone_clears_the_list() {
        let mut view = CampView::new();
        apply_camp(&mut view, SPOT);
        apply_camp(&mut view, NOTE);
        assert_eq!(view.spots.len(), 1, "a note does not drop the spot");
        assert!(view.status.contains("CAMP_SPOTS is off"));

        let empty = NOTE.replace(
            "CAMP_SPOTS is off. Bots are using the built spots only.",
            "No camp spot in this zone.",
        );
        apply_camp(&mut view, &empty);
        assert!(view.spots.is_empty());
        assert_eq!(view.status, "No camp spot in this zone.");

        let mut gone = CampView::new();
        apply_camp(&mut gone, SPOT);
        let removed = SPOT.replace("\"op\":\"near\"", "\"op\":\"remove\"");
        apply_camp(&mut gone, &removed);
        assert!(gone.spots.is_empty(), "a remove reply drops the spot");
    }

    #[test]
    fn botcamp_lines_stay_out_of_the_log() {
        let lines = [
            SPOT,
            "Alice : hi",
            "----== SystemMessage ==----\nBOTCAMP {\"op\":\"near\"}",
            "You are now GM hidden from other players.",
            "BOTCAMP",
        ];
        assert_eq!(
            visible_log(lines),
            vec![
                "Alice : hi",
                "----== SystemMessage ==----\nBOTCAMP {\"op\":\"near\"}",
                "You are now GM hidden from other players.",
                "BOTCAMP",
            ]
        );
        assert!(hide_from_log(SPOT));
        assert!(!hide_from_log("Alice : !botcamp near --json"));
        // The chat packet keeps 150 bytes. `bots` is cut off; the rest of the spot is kept.
        let cut = wire(SPOT);
        assert!(cut.len() <= 150);
        let CampMsg::Spot(s) = parse_botcamp(&cut).unwrap() else { panic!("wire spot") };
        assert_eq!(s.id, "gm-3");
        assert_eq!(s.bots, 0);
        assert!(hide_from_log(&cut));
        // A long built name loses `on`. That line stays in the log instead of vanishing.
        let cut_built = wire(BUILT);
        assert!(parse_botcamp(&cut_built).is_none());
        assert!(!hide_from_log(&cut_built));
        let CampMsg::Text { text, .. } = parse_botcamp(&wire(NOTE)).unwrap() else { panic!("wire note") };
        assert!(text.starts_with("CAMP_SPOTS is off"));
        // "No camp spot…" is 162 bytes. The name is whole; `dist` is cut. It still clears the list.
        let empty = NOTE.replace(
            "CAMP_SPOTS is off. Bots are using the built spots only.",
            "No camp spot in this zone.",
        );
        let cut_empty = wire(&empty);
        let mut view = CampView::new();
        apply_camp(&mut view, SPOT);
        assert!(apply_camp(&mut view, &cut_empty));
        assert!(view.spots.is_empty());
        assert!(hide_from_log(&cut_empty));
        // A cut through `100.0` must not become dist 10 or 1 and then leave the log.
        let chopped = concat!(
            r#"BOTCAMP {"op":"near","id":"gm-1","zone":1,"x":0.0,"y":0.0,"z":0.0,"r":40.0,"#,
            r#""lo":1,"hi":3,"name":"a","kind":"gm","on":true,"dist":10"#
        );
        assert!(parse_botcamp(chopped).is_none());
        assert!(!hide_from_log(chopped));
        assert!(parse_botcamp(&chopped.replace("\"dist\":10", "\"dist\":10.0")).is_some());
        assert!(parse_botcamp(&chopped.replace("\"dist\":10", "\"dist\":-1")).is_some());
    }

    #[test]
    fn every_button_builds_the_chat_line() {
        assert_eq!(press_camp(0, None, 18, 22, "").lines, vec![REFRESH]);
        assert_eq!(press_camp(1, None, 18, 22, "creek").lines, vec![
            "!botcamp add 18 22 creek --json".to_string(),
            REFRESH.to_string(),
        ]);
        assert_eq!(press_camp(1, None, 18, 22, "").lines[0], "!botcamp add 18 22 --json");
        assert_eq!(press_camp(1, None, 18, 22, "creek --json camp").lines[0], "!botcamp add 18 22 creek camp --json");

        let on = sample_spot(true, 40.0);
        let toggle = press_spot(0, &on, None);
        assert_eq!(toggle.lines, vec!["!botcamp off gm-3 --json".to_string(), REFRESH.to_string()]);
        let off = sample_spot(false, 40.0);
        assert_eq!(press_spot(0, &off, None).lines[0], "!botcamp on gm-3 --json");
        assert_eq!(press_spot(2, &on, None).lines[0], "!botcamp radius gm-3 45 --json");
        assert_eq!(press_spot(1, &on, None).lines[0], "!botcamp radius gm-3 35 --json");
        assert!(press_spot(1, &sample_spot(true, 15.0), None).lines.is_empty(), "15 yalms is the floor");
        assert_eq!(press_spot(2, &sample_spot(true, 118.0), None).lines[0], "!botcamp radius gm-3 120 --json");

        let armed = press_spot(3, &on, None);
        assert!(armed.lines.is_empty());
        assert_eq!(armed.pending, Some(Pending::Remove("gm-3".into())));
        let gone = press_spot(3, &on, armed.pending);
        assert_eq!(gone.lines[0], "!botcamp remove gm-3 --json");
        assert!(gone.fresh);

        assert_eq!(press_gm(0, None, 50, 0).line.as_deref(), Some("!pos"));
        assert_eq!(press_gm(1, None, 50, 0).line.as_deref(), Some("!time"));
        assert_eq!(press_gm(2, None, 50, 0).line.as_deref(), Some("!hide"));
        assert_eq!(press_gm(3, None, 50, 0).line.as_deref(), Some("!godmode"));
        assert_eq!(press_gm(4, None, 50, 0).ask, Some(Ask::Goto));
        assert_eq!(press_gm(6, None, 50, 0).ask, Some(Ask::GotoId));
        assert_eq!(finish_ask(Ask::Goto, "Alice").line.as_deref(), Some("!goto Alice"));
        assert_eq!(finish_ask(Ask::GotoId, "12345").line.as_deref(), Some("!gotoid 12345"));
        assert!(finish_ask(Ask::Goto, "").line.is_none());
        assert!(finish_ask(Ask::GotoId, "0").line.is_none());

        let speed = press_gm(11, None, 50, 0);
        assert_eq!(speed.speed, 60);
        assert_eq!(speed.line.as_deref(), Some("!speed 60"));
        assert!(press_gm(10, None, -1, 0).line.is_none());
        let weather = press_gm(13, None, 50, 19);
        assert_eq!(weather.weather, 19);
        assert!(weather.line.is_none(), "stepping the id does not change the zone");

        let (now, later) = paced(&press_camp(1, None, 18, 22, "creek").lines);
        assert_eq!(now.as_deref(), Some("/say !botcamp add 18 22 creek --json"));
        assert_eq!(later.as_deref(), Some("/say !botcamp list --json"));
        assert_eq!(paced(&[ "!pos".into() ]).0.as_deref(), Some("/say !pos"));
        assert!(paced(&[ "!pos".into() ]).1.is_none());
    }

    #[test]
    fn destructive_buttons_wait_for_a_second_tap() {
        let bring = press_gm(5, None, 50, 0);
        assert!(bring.line.is_none());
        assert_eq!(bring.ask, Some(Ask::Bring));
        let armed = finish_ask(Ask::Bring, "Alice");
        assert!(armed.line.is_none());
        assert_eq!(armed.pending, Some(Pending::Bring("Alice".into())));
        let sent = press_gm(5, armed.pending.clone(), 50, 0);
        assert_eq!(sent.line.as_deref(), Some("!bring Alice"));
        assert!(sent.pending.is_none());
        assert!(sent.listen);

        let other = press_gm(0, armed.pending, 50, 0);
        assert_eq!(other.line.as_deref(), Some("!pos"));
        assert!(other.pending.is_none(), "a different button drops the confirm");

        let spawn = finish_ask(Ask::Spawn, "99");
        assert_eq!(spawn.pending, Some(Pending::Spawn("99".into())));
        assert_eq!(press_gm(7, spawn.pending, 50, 0).line.as_deref(), Some("!spawnmob 99"));

        let zone = finish_ask(Ask::Zone, "230");
        assert_eq!(press_gm(8, zone.pending, 50, 0).line.as_deref(), Some("!zone 230"));

        let maps = press_gm(9, None, 50, 0);
        assert!(maps.line.is_none());
        assert_eq!(maps.pending, Some(Pending::Maps));
        assert_eq!(press_gm(9, Some(Pending::Maps), 50, 0).line.as_deref(), Some("!addallmaps"));

        let weather = press_gm(14, None, 50, 2);
        assert_eq!(weather.pending, Some(Pending::Weather(2)));
        assert!(weather.line.is_none());
        assert_eq!(press_gm(14, weather.pending, 50, 2).line.as_deref(), Some("!setweather 2"));
        assert!(press_gm(14, Some(Pending::Weather(1)), 50, 2).line.is_none(), "the id changed");

        let spot = sample_spot(true, 40.0);
        let once = press_spot(3, &spot, None);
        assert!(once.lines.is_empty());
        let twice = press_spot(3, &spot, once.pending.clone());
        assert_eq!(twice.lines[0], "!botcamp remove gm-3 --json");
        let elsewhere = press_camp(0, once.pending, 1, 3, "");
        assert!(elsewhere.pending.is_none());
        assert_eq!(elsewhere.lines, vec![REFRESH]);
    }

    #[test]
    fn the_level_band_defaults_around_the_character() {
        assert_eq!(band_for(50), (48, 52));
        assert_eq!(band_for(1), (1, 3));
        assert_eq!(band_for(99), (97, 99));
        assert_eq!(band_for(0), (1, 3));
        assert_eq!(step_band(1, 3, false, -1), (1, 3));
        assert_eq!(step_band(48, 52, false, 1), (49, 52));
        assert_eq!(step_band(48, 52, true, 1), (48, 53));
        assert_eq!(step_band(48, 48, true, -1), (48, 48));
    }

    #[test]
    fn recent_names_keep_the_last_six() {
        let mut names = Vec::new();
        for n in ["A", "B", "C", "D", "E", "F", "G"] {
            remember_name(&mut names, n);
        }
        assert_eq!(names, vec!["G", "F", "E", "D", "C", "B"]);
        remember_name(&mut names, "C");
        assert_eq!(names[0], "C");
        assert_eq!(names.len(), 6);
    }

    /// What `GP_SERV_COMMAND_CHAT_STD` keeps of a line (`Mes` is 150 bytes).
    fn wire(line: &str) -> String {
        let bytes = line.as_bytes();
        String::from_utf8_lossy(&bytes[..bytes.len().min(150)]).into_owned()
    }

    fn sample_spot(on: bool, r: f32) -> Spot {
        Spot {
            op: "near".into(),
            id: "gm-3".into(),
            zone: 101,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            r,
            lo: 20,
            hi: 24,
            name: "creek".into(),
            kind: "gm".into(),
            on,
            dist: 12.0,
            bots: 1,
        }
    }
}
