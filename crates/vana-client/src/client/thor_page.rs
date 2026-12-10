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
    /// A typed zone id while Spawn or Goto id is choosing its zone. Sets that list's zone. It does not send `!zone`.
    ZoneForMob,
    /// Every zone by name. `Model::zone_for_mob` means the tap chooses the monster list's zone.
    Zones,
    /// Monsters in `Model::mob_zone`. `spawn` sends `!spawnmob`, otherwise `!gotoid`.
    Mobs {
        spawn: bool,
    },
    /// Players and party members in the zone. `bring` arms Bring; otherwise the tap sends `!goto`.
    Names {
        bring: bool,
    },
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

/// One camp spot from a `BC` object. `id` empty is a text reply, not a spot. `y` is not on the wire.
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
#[cfg(feature = "dev-tools")]
pub const REFRESH: &str = "!botcamp list --json";

/// The Camps tab's label: `!botcamp` is not standard LandSandBoat; it needs the lsb-bots server module.
#[cfg(feature = "dev-tools")]
pub const CAMPS_NEEDS: &str = "Needs a server with the lsb-bots module (!botcamp)";

fn line_is_refresh(line: &str) -> bool {
    #[cfg(feature = "dev-tools")]
    {
        line.contains(REFRESH)
    }
    #[cfg(not(feature = "dev-tools"))]
    {
        let _ = line;
        false
    }
}

const RADIUS_MIN: i32 = 15;
const RADIUS_MAX: i32 = 120;

/// One log line that is a camp wire line. The brace is required: `BC` plus ordinary text stays.
/// A packet cut at 150 bytes still starts with `BC {`.
pub fn hide_from_log(line: &str) -> bool {
    line.trim_start().starts_with("BC {")
}

/// s2c 0x017 kinds whose text is a system line (the SystemMessage banner, and the text-only kind).
pub fn system_channel(kind: u8) -> bool {
    matches!(kind, 6 | 7 | 0x1d)
}

/// Lines that stay, and `BC {` lines to stash. Only the system channel hides them, and only that
/// line: a header or any other line in the same message stays in the log.
pub fn split_log(kind: u8, message: &str) -> (String, Vec<String>) {
    if !system_channel(kind) {
        return (message.to_string(), Vec::new());
    }
    let mut keep = Vec::new();
    let mut hidden = Vec::new();
    for line in message.split('\n') {
        if hide_from_log(line) {
            hidden.push(line.to_string());
        } else {
            keep.push(line);
        }
    }
    if hidden.is_empty() {
        return (message.to_string(), hidden);
    }
    // Kinds 6 and 7 come with a SystemMessage header. A header with nothing under it is not a line.
    if keep.iter().all(|l| l.trim().is_empty() || is_system_header(l)) {
        return (String::new(), hidden);
    }
    (keep.join("\n"), hidden)
}

/// The banner `chat_line` puts above a kind 6 / 7 message.
fn is_system_header(line: &str) -> bool {
    line.trim() == "----== SystemMessage ==----"
}

/// What the log still shows. A system `BC {` line is gone; the rest of its message is not.
#[cfg(test)]
pub fn visible_log(kind: u8, lines: impl IntoIterator<Item = impl AsRef<str>>) -> Vec<String> {
    lines
        .into_iter()
        .filter_map(|message| {
            let (keep, _) = split_log(kind, message.as_ref());
            if keep.is_empty() { None } else { Some(keep) }
        })
        .collect()
}

/// `BC {json}` as `jsonOf` / `pushText` write it. Short keys, no `y`, name last.
/// Empty `i` is a text reply (`n` is the text, `k` is `gm`, `d` is -1).
/// A chat line cut at 150 bytes is kept when `n` was reached: a cut name is shown with `…`.
/// A number that ends at the cut is not a value.
pub fn parse_botcamp(line: &str) -> Option<CampMsg> {
    let raw = line.lines().find(|l| l.trim_start().starts_with("BC "))?;
    let json = raw.trim_start().strip_prefix("BC ")?.trim();
    let obj = parse_object(json)?;
    let op = obj.string("o")?;
    let id = obj.string("i")?;
    let (name, cut) = obj.name()?;
    let name = if cut { format!("{name}…") } else { name };
    if id.is_empty() {
        return Some(CampMsg::Text { op, text: name });
    }
    // Every number before `n` is whole when `n` parsed. One that stops mid-digit is absent here,
    // so it cannot become a distance or a bot count.
    Some(CampMsg::Spot(Spot {
        op,
        id,
        zone: obj.number("zn")? as u16,
        x: obj.number("x")?,
        y: 0.0,
        z: obj.number("z")?,
        r: obj.number("r")?,
        lo: obj.number("lo")? as i32,
        hi: obj.number("hi")? as i32,
        name,
        kind: obj.string("k")?,
        on: obj.bool("on")?,
        dist: obj.number("d")?,
        bots: obj.number("b")? as i32,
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
    // Below 0 is Bind: the player cannot move. 0 is "no override", labelled on the button.
    (speed + dir * 10).clamp(0, 255)
}

/// The speed stepper's value. 0 has not sent an override.
pub fn speed_label(speed: i32) -> String {
    if speed == 0 { "override".to_string() } else { speed.to_string() }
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

#[cfg(feature = "dev-tools")]
pub fn cmd_add(lo: i32, hi: i32, name: &str) -> String {
    let (lo, hi) = step_band(lo, hi, false, 0);
    let name = clean_camp_name(name);
    if name.is_empty() {
        format!("!botcamp add {lo} {hi} --json")
    } else {
        format!("!botcamp add {lo} {hi} {name} --json")
    }
}

#[cfg(feature = "dev-tools")]
pub fn cmd_toggle(spot: &Spot) -> String {
    let verb = if spot.on { "off" } else { "on" };
    format!("!botcamp {verb} {} --json", spot.id)
}

#[cfg(feature = "dev-tools")]
pub fn cmd_radius(spot: &Spot, dir: i32) -> Option<String> {
    let next = stepped_radius(spot.r, dir);
    if next == spot.r.round() as i32 {
        return None;
    }
    Some(format!("!botcamp radius {} {next} --json", spot.id))
}

#[cfg(feature = "dev-tools")]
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
    matches!(ask, Ask::GotoId | Ask::Spawn | Ask::Zone | Ask::ZoneForMob)
}

/// The searchable list, as opposed to the typed id or name fallback.
pub fn picker_ask(ask: Ask) -> bool {
    matches!(ask, Ask::Zones | Ask::Mobs { .. } | Ask::Names { .. })
}

/// The small typed field under a picker. `zone_for_mob` is the monster list's zone sub-picker:
/// the typed id chooses that zone and stays in the monster flow.
pub fn picker_fallback(ask: Ask, zone_for_mob: bool) -> Option<Ask> {
    match ask {
        Ask::Zones if zone_for_mob => Some(Ask::ZoneForMob),
        Ask::Zones => Some(Ask::Zone),
        Ask::Mobs { spawn: true } => Some(Ask::Spawn),
        Ask::Mobs { spawn: false } => Some(Ask::GotoId),
        Ask::Names { bring: true } => Some(Ask::Bring),
        Ask::Names { bring: false } => Some(Ask::Goto),
        _ => None,
    }
}

pub fn zone_command(id: u16) -> String {
    format!("!zone {id}")
}

pub fn spawn_command(id: u32) -> String {
    format!("!spawnmob {id}")
}

pub fn gotoid_command(id: u32) -> String {
    format!("!gotoid {id}")
}

pub fn goto_command(name: &str) -> String {
    format!("!goto {name}")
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
        Ask::Zone | Ask::ZoneForMob => "Zone id: ",
        Ask::Zones => "Zone: ",
        Ask::Mobs { .. } => "Monster: ",
        Ask::Names { .. } => "Name: ",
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
        4 => out.ask = Some(Ask::Names { bring: false }),
        5 => match pending {
            Some(Pending::Bring(n)) if !n.is_empty() => send(&mut out, format!("!bring {n}")),
            _ => out.ask = Some(Ask::Names { bring: true }),
        },
        6 => out.ask = Some(Ask::Mobs { spawn: false }),
        7 => match pending {
            Some(Pending::Spawn(n)) if parse_id(&n).is_some() => send(&mut out, format!("!spawnmob {n}")),
            _ => out.ask = Some(Ask::Mobs { spawn: true }),
        },
        8 => match pending {
            Some(Pending::Zone(n)) if parse_id(&n).is_some() => send(&mut out, format!("!zone {n}")),
            _ => out.ask = Some(Ask::Zones),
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
    /// Page to show after: `GM_TAB` or `CAMPS_TAB`.
    pub tab: u8,
    /// A typed zone id for the monster list. Not a `!zone`.
    pub mob_zone: Option<u16>,
}

pub fn finish_ask(ask: Ask, text: &str) -> AskDone {
    let mut done = AskDone {
        line: None,
        pending: None,
        camp_name: None,
        listen: false,
        tab: super::thor_logic::GM_TAB,
        mob_zone: None,
    };
    match ask {
        Ask::CampName => {
            done.camp_name = Some(clean_camp_name(text));
            done.tab = super::thor_logic::CAMPS_TAB;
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
        Ask::ZoneForMob => {
            if let Some(id) = parse_id(text).filter(|n| *n <= u16::MAX as u32) {
                done.mob_zone = Some(id as u16);
            }
        }
        Ask::Zones | Ask::Mobs { .. } | Ask::Names { .. } => {}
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
#[cfg(feature = "dev-tools")]
pub fn press_camp(id: u8, pending: Option<Pending>, lo: i32, hi: i32, name: &str) -> CampOut {
    let _ = pending;
    let mut out = camp_base(lo, hi);
    match id {
        0 => {
            out.lines.push(REFRESH.into());
            out.fresh = true;
        }
        1 => {
            // The list is not sent with the add. It goes out after the BC reply, or after 3 s.
            out.lines.push(cmd_add(lo, hi, name));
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
#[cfg(feature = "dev-tools")]
pub fn press_spot(action: u8, spot: &Spot, pending: Option<Pending>) -> CampOut {
    let mut out = camp_base(0, 0);
    match action {
        0 => {
            out.lines.push(cmd_toggle(spot));
            out.fresh = true;
        }
        1 => {
            if let Some(line) = cmd_radius(spot, -1) {
                out.lines.push(line);
                out.fresh = true;
            }
        }
        2 => {
            if let Some(line) = cmd_radius(spot, 1) {
                out.lines.push(line);
                out.fresh = true;
            }
        }
        3 => match pending {
            Some(Pending::Remove(id)) if id == spot.id => {
                out.lines.push(cmd_remove(&spot.id));
                out.fresh = true;
            }
            _ => out.pending = Some(Pending::Remove(spot.id.clone())),
        },
        _ => out.pending = pending,
    }
    out
}

/// A spot button's identity. `slot` indexes a stable id table, not the current row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpotHit {
    pub slot: u8,
    pub gm: bool,
}

/// Built spots (`k` other than `gm`) only toggle. A GM mark also has radius and remove.
pub fn spot_actions(gm: bool) -> &'static [u8] {
    if gm { &[0, 1, 2, 3] } else { &[0] }
}

pub fn spot_command_allowed(kind: &str, action: u8) -> bool {
    action == 0 || kind == "gm"
}

/// The spot a drawn button named, after a reply may have reordered the list.
/// `None` when that id is no longer in the list.
pub fn spot_by_slot<'a>(slots: &[String], spots: &'a [Spot], slot: u8) -> Option<&'a Spot> {
    let id = slots.get(slot as usize)?;
    spots.iter().find(|s| &s.id == id)
}

/// One `/say` waiting on the chat gate. `listen` opens the GM reply window when this line is sent.
/// `tries` is how many times `textcmd` has already refused it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingSay {
    pub line: String,
    pub listen: bool,
    pub tries: u8,
}

/// What `textcmd` did with a queued line, from its own answers (not from the log).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// The chat gate gave the say a slot: the packet is queued.
    Sent,
    /// The chat gate refused it (its second, or no queue slot). Nothing went out; try again.
    Full,
    /// A typed filter dropped it, or textcmd refused it before the gate. Retrying gets the same answer.
    Blocked,
    /// A mod's command, or the line a typed filter rewrote it into, took it. It was acted on: never again.
    Handled,
}

/// `taken`: a mod's command took the line (`lua.takes`). `filtered`: the typed filters' answer
/// (`None` blocked it). `gate`: what the chat gate answered during the call (`None`: never asked).
pub fn said(taken: bool, line: &str, filtered: Option<&str>, gate: Option<bool>) -> Said {
    if taken {
        return Said::Handled;
    }
    let Some(filtered) = filtered else { return Said::Blocked };
    match gate {
        Some(true) => Said::Sent,
        Some(false) => Said::Full,
        // Rewritten into nothing, or still a say that never reached the gate: nothing went out.
        None if filtered.trim().is_empty() || is_say(filtered) => Said::Blocked,
        // Rewritten into something that is not a chat send: that command ran.
        None if filtered.trim() != line.trim() => Said::Handled,
        None => Said::Blocked,
    }
}

/// A `/say` (or `/s`) line: a chat send that goes through the gate.
fn is_say(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case("/say") || w.eq_ignore_ascii_case("/s"))
}

thread_local! {
    /// The chat gate's last answer to `textcmd::chat`. Main thread only, like the call that reads it.
    static CHAT_GATE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// textcmd's hook: records whether the chat gate gave the say a slot, and passes the answer on.
pub fn note_chat_gate(given: bool) -> bool {
    CHAT_GATE.with(|c| c.set(Some(given)));
    given
}

/// The answer since the last take, and forget it.
pub fn take_chat_gate() -> Option<bool> {
    CHAT_GATE.with(std::cell::Cell::take)
}

/// What to do with the line at the head of the queue once `textcmd` has been asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SayStep {
    /// Take it off the queue. A full gate leaves it there until the retries run out.
    pub dequeue: bool,
    /// The say packet went out (`Said::Sent`). Only then does a camp action wait for its reply.
    pub sent: bool,
    /// This was the list refresh, and it went out, so the next spots replace the list.
    pub fresh: bool,
    /// Open the GM reply window. Only after this line was actually sent.
    pub arm: bool,
    /// The same line again, one second from now.
    pub retry: bool,
    /// Show `couldnt_send` and drop the line: blocked, or the retries are used up.
    pub give_up: bool,
}

/// A say the full gate refused is tried again this many times, one second apart, then dropped.
pub const SAY_RETRIES: u8 = 3;

/// A camp action's list refresh waits this long for the BC reply, then goes out anyway.
pub const REFRESH_AFTER: Duration = Duration::from_secs(3);

/// Puts commands ahead of a refresh that is already waiting, and does not queue that refresh twice.
/// `listen` stays on the command, not on the refresh.
pub fn enqueue_says(queued: &mut Vec<PendingSay>, lines: &[String], listen: bool) {
    let mut cmds = Vec::new();
    let mut want_refresh = false;
    for line in lines {
        if line_is_refresh(line) {
            want_refresh = true;
        } else {
            cmds.push(PendingSay { line: say_line(line), listen, tries: 0 });
        }
    }
    if queued.last().is_some_and(|l| line_is_refresh(&l.line)) {
        let at = queued.len() - 1;
        for (i, line) in cmds.into_iter().enumerate() {
            queued.insert(at + i, line);
        }
    } else {
        queued.extend(cmds);
        if want_refresh {
            #[cfg(feature = "dev-tools")]
            queued.push(PendingSay { line: say_line(REFRESH), listen: false, tries: 0 });
        }
    }
}

/// The text after `/say`, which is the command the status line names.
pub fn say_body(line: &str) -> &str {
    let line = line.trim();
    line.strip_prefix("/say ").unwrap_or(line)
}

/// Status line after the retries are used up.
pub fn couldnt_send(line: &str) -> String {
    format!("Couldn't send: {}", say_body(line))
}

/// `tries` full-gate refusals have already happened; the next one past `SAY_RETRIES` drops the line.
/// Blocked drops it at once; handled leaves the queue without a refresh or a GM window.
pub fn on_say(line: &str, listen: bool, tries: u8, said: Said) -> SayStep {
    let done = SayStep { dequeue: true, sent: false, fresh: false, arm: false, retry: false, give_up: false };
    match said {
        Said::Sent => SayStep { sent: true, fresh: line_is_refresh(line), arm: listen, ..done },
        Said::Handled => done,
        Said::Blocked => SayStep { give_up: true, ..done },
        Said::Full if tries >= SAY_RETRIES => SayStep { give_up: true, ..done },
        Said::Full => SayStep { dequeue: false, retry: true, ..done },
    }
}

/// The op of a camp command other than the list itself (`add`, `on`, `off`, `radius`, `remove`).
/// The server tags its replies with that op. Sending one arms a single later refresh.
pub fn camp_action(line: &str) -> Option<String> {
    #[cfg(not(feature = "dev-tools"))]
    {
        let _ = line;
        return None;
    }
    #[cfg(feature = "dev-tools")]
    {
        let body = say_body(line);
        if body == REFRESH {
            return None;
        }
        let op = body.strip_prefix("!botcamp ")?.split_whitespace().next()?.to_ascii_lowercase();
        if op == "list" || op == "near" { None } else { Some(op) }
    }
}

/// When the follow-up list is due if no reply to the action arrives first, and that action's op.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefreshWait {
    pub due: Instant,
    pub op: String,
}

pub fn arm_refresh(now: Instant, op: String) -> RefreshWait {
    RefreshWait { due: now + REFRESH_AFTER, op }
}

/// One list refresh. A BC reply with the action's own op fires it (a list or near reply does not),
/// and so does `due`. A second call does not.
pub fn take_refresh(wait: &mut Option<RefreshWait>, reply_ops: &[String], now: Instant) -> bool {
    let fire = wait.as_ref().is_some_and(|w| reply_ops.iter().any(|op| *op == w.op) || now >= w.due);
    if fire {
        *wait = None;
    }
    fire
}

/// The op of one BC reply line (spots and text notes alike).
pub fn reply_op(line: &str) -> Option<String> {
    match parse_botcamp(line)? {
        CampMsg::Text { op, .. } => Some(op),
        CampMsg::Spot(spot) => Some(spot.op),
    }
}

/// The chat gate is open, no sub-target prompt is eating typed lines, and the player is not typing.
/// An open chat line holds the queue: a say sent then would change the player's chat mode (set_chat_mode,
/// a one-shot prefix) and could take the gate slot just before the player's own Enter.
pub fn pump_open(chat_ready: bool, sub_up: bool, typing: bool) -> bool {
    chat_ready && !sub_up && !typing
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
    system_channel(kind)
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
        .filter(|l| !l.is_empty() && !l.contains("SystemMessage") && !hide_from_log(l))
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
}

enum Val {
    Str(String),
    /// The chat packet ended inside this string.
    StrCut(String),
    /// The number, and whether its text had a decimal point. A cut number is not stored.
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

    /// `n`, and whether the packet cut the string off.
    fn name(&self) -> Option<(String, bool)> {
        self.keys.iter().rev().find(|(k, _)| k == "n").and_then(|(_, v)| match v {
            Val::Str(s) => Some((s.clone(), false)),
            Val::StrCut(s) => Some((s.clone(), true)),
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
        let Some((key, cut)) = p.string() else { break };
        // A key cut off mid-word is not a field.
        if cut {
            break;
        }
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
    if keys.is_empty() { None } else { Some(Obj { keys }) }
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
            b'"' => {
                let (s, cut) = self.string()?;
                Some(if cut { Val::StrCut(s) } else { Val::Str(s) })
            }
            b't' => self.lit(b"true").then_some(Val::Bool(true)),
            b'f' => self.lit(b"false").then_some(Val::Bool(false)),
            b'-' | b'0'..=b'9' => {
                let (n, dotted, cut) = self.number()?;
                // The packet ended on a digit. `12` cut from `120` is not 12.
                if cut {
                    return None;
                }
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

    fn number(&mut self) -> Option<(f32, bool, bool)> {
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
                // A cut on the decimal point, or a trailing dot, is not a number.
                return None;
            }
            dotted = true;
        }
        let text = std::str::from_utf8(&self.s[start..self.i]).ok()?;
        // No delimiter after the digits: the packet stopped inside the number.
        let cut = self.peek().is_none();
        Some((text.parse().ok()?, dotted, cut))
    }

    fn string(&mut self) -> Option<(String, bool)> {
        if self.peek() != Some(b'"') {
            return None;
        }
        self.i += 1;
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                // The name is last. A cut keeps the characters that arrived.
                return Some((out, true));
            };
            self.i += 1;
            match c {
                b'"' => return Some((out, false)),
                b'\\' => {
                    let Some(e) = self.peek() else {
                        return Some((out, true));
                    };
                    self.i += 1;
                    match e {
                        b'"' | b'\\' | b'/' => out.push(e as char),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let Some(hex) = self.s.get(self.i..self.i + 4) else {
                                return Some((out, true));
                            };
                            let Some(text) = std::str::from_utf8(hex).ok() else {
                                return Some((out, true));
                            };
                            let Some(code) = u32::from_str_radix(text, 16).ok() else {
                                return None;
                            };
                            self.i += 4;
                            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        }
                        _ => return None,
                    }
                }
                c if c < 0x20 => return None,
                c if c < 0x80 => out.push(c as char),
                _ => {
                    self.i -= 1;
                    let rest = &self.s[self.i..];
                    match std::str::from_utf8(rest) {
                        Ok(text) => {
                            let ch = text.chars().next()?;
                            self.i += ch.len_utf8();
                            out.push(ch);
                        }
                        Err(e) if e.valid_up_to() > 0 => {
                            let text = std::str::from_utf8(&rest[..e.valid_up_to()]).ok()?;
                            let ch = text.chars().next()?;
                            self.i += ch.len_utf8();
                            out.push(ch);
                        }
                        Err(_) => return Some((out, true)),
                    }
                }
            }
        }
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

/// Camp header buttons, then each spot's actions. `Btn.id` is the spot's stable slot.
/// A built spot (`gm` false) is On/Off only.
/// `note_row`: the lsb-bots note takes its own row under the level band, so the buttons start a row lower.
pub fn camp_buttons(
    body: [f32; 4],
    target: f32,
    gap: f32,
    scroll: f32,
    spots: &[SpotHit],
    note_row: bool,
) -> (Vec<Btn>, Vec<Btn>) {
    let status_h = target.min(body[3]);
    let view = content_view(body, gap, status_h);
    let t = target;
    let cy = if note_row { t * 2.0 } else { t };
    let (mut cy, header) = flow_ids(view, cy, scroll, t, gap, &[0, 1, 2, 3, 4, 5, 6]);
    let wide = view[2] >= t * 4.0 + gap * 3.0;
    let mut actions = Vec::new();
    for hit in spots.iter().take(255) {
        cy += t;
        let acts = spot_actions(hit.gm);
        if wide {
            let bw = ((view[2] - gap * 3.0) / 4.0).max(1.0);
            if shown(view, cy, t, scroll) {
                let y = view[1] + cy - scroll;
                for (n, action) in acts.iter().enumerate() {
                    let r = [view[0] + n as f32 * (bw + gap), y, bw, t];
                    actions.push(Btn { id: hit.slot, sub: *action, rect: r });
                }
            }
            cy += t + gap;
        } else {
            let bw = ((view[2] - gap) / 2.0).max(1.0);
            for pair in acts.chunks(2) {
                if shown(view, cy, t, scroll) {
                    let y = view[1] + cy - scroll;
                    for (n, action) in pair.iter().enumerate() {
                        let r = [view[0] + n as f32 * (bw + gap), y, bw, t];
                        actions.push(Btn { id: hit.slot, sub: *action, rect: r });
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
    use std::time::{Duration, Instant};

    #[cfg(feature = "dev-tools")]
    #[test]
    fn camps_label_names_the_server_module_its_commands_need() {
        assert!(CAMPS_NEEDS.contains("lsb-bots"));
        assert!(CAMPS_NEEDS.contains("!botcamp"));
        // Every command the tab sends is that module's.
        for cmd in [REFRESH.to_string(), cmd_add(10, 15, ""), cmd_remove("gm-3")] {
            assert!(cmd.starts_with("!botcamp "), "{cmd}");
        }
    }

    #[test]
    fn camps_note_on_its_own_row_moves_every_button_down_one_row() {
        let hits = [SpotHit { slot: 0, gm: true }];
        let body = [0.0, 0.0, 400.0, 800.0];
        let (h0, a0) = camp_buttons(body, 36.0, 4.0, 0.0, &hits, false);
        let (h1, a1) = camp_buttons(body, 36.0, 4.0, 0.0, &hits, true);
        assert_eq!((h0.len(), a0.len()), (h1.len(), a1.len()));
        for (a, b) in h0.iter().chain(&a0).zip(h1.iter().chain(&a1)) {
            assert_eq!((a.id, a.sub), (b.id, b.sub));
            assert_eq!(b.rect[1] - a.rect[1], 36.0);
            assert_eq!((a.rect[0], a.rect[2], a.rect[3]), (b.rect[0], b.rect[2], b.rect[3]));
        }
    }

    /// As `jsonOf` writes a spot (`near`, inside the radius). Integers, name last, no y.
    const SPOT: &str = concat!(
        r#"BC {"o":"near","i":"gm-3","zn":101,"x":-120,"z":88,"r":40,"#,
        r#""lo":20,"hi":24,"k":"gm","on":true,"d":12,"b":2,"n":"creek"}"#
    );
    /// As `jsonOf` writes a built spot from `list`, another zone (`d` is -1).
    const BUILT: &str = concat!(
        r#"BC {"o":"list","i":"1842","zn":102,"x":10,"z":-5,"r":25,"#,
        r#""lo":40,"hi":45,"k":"built","on":false,"d":-1,"b":0,"n":"La Theine Plateau spot 1"}"#
    );
    /// As `pushText` writes a note: empty id, `k` gm, `d` -1, the text in `n`.
    const NOTE: &str = concat!(
        r#"BC {"o":"near","i":"","zn":0,"x":0,"z":0,"r":0,"lo":0,"hi":0,"#,
        r#""k":"gm","on":false,"d":-1,"b":0,"n":"CAMP_SPOTS is off. Bots are using the built spots only."}"#
    );

    #[test]
    fn real_lines_parse_spots_and_text() {
        let CampMsg::Spot(s) = parse_botcamp(SPOT).unwrap() else { panic!("spot") };
        assert_eq!(s.op, "near");
        assert_eq!(s.id, "gm-3");
        assert_eq!(s.zone, 101);
        assert!((s.x - -120.0).abs() < 0.01);
        assert!((s.y).abs() < 0.01, "the line has no y");
        assert!((s.z - 88.0).abs() < 0.01);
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
        let line = r#"BC {"o":"add","i":"gm-1","zn":1,"x":0,"z":0,"r":40,"lo":1,"hi":3,"k":"gm","on":true,"d":0,"b":0,"n":"say \"hi\""}"#;
        let CampMsg::Spot(s) = parse_botcamp(line).unwrap() else { panic!("spot") };
        assert_eq!(s.name, "say \"hi\"");

        let unicode = r#"BC {"o":"add","i":"","zn":0,"x":0,"z":0,"r":0,"lo":0,"hi":0,"k":"gm","on":false,"d":-1,"b":0,"n":"a\u0042c"}"#;
        let CampMsg::Text { text, .. } = parse_botcamp(unicode).unwrap() else { panic!("text") };
        assert_eq!(text, "aBc");

        assert!(parse_botcamp("BC {not json").is_none());
        assert!(parse_botcamp(r#"BC {"o":"near"}"#).is_none());
        assert!(parse_botcamp("BC").is_none());
        assert!(parse_botcamp("hello").is_none());
        assert!(parse_botcamp(r#"BC {"o":"near","i":"gm-1"} trailing"#).is_none());
        // The old long keys are not this wire format.
        assert!(parse_botcamp(r#"BOTCAMP {"op":"near","id":"gm-3"}"#).is_none());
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
        let second = BUILT.replace("\"i\":\"1842\"", "\"i\":\"1843\"");
        assert!(apply_camp(&mut listed, &second));
        assert_eq!(listed.spots.len(), 2, "the same list op appends");

        let circles =
            map_circles(&listed.spots, 102, [100.0, 200.0], 2.0, [10.0, 20.0, 256.0, 256.0], 256.0, [0.0, 0.0]);
        assert_eq!(circles.len(), 2);
        assert!(!circles[0].1, "off is still drawn");
        // player (100, 200), spot x 10 z -5, s = 2, span 256, area origin (10, 20)
        // z = 1, centre (138, 148), px = 200, py = -400
        // at_x = 138 + (20 - 200) = -42, at_y = 148 + (10 - -400) = 558, rad = 50
        let [x, y, rad] = circles[0].0;
        assert!((x - -42.0).abs() < 0.01, "{x}");
        assert!((y - 558.0).abs() < 0.01, "{y}");
        assert!((rad - 50.0).abs() < 0.01, "{rad}");

        let here = map_circles(&listed.spots, 101, [0.0, 0.0], 1.0, [0.0, 0.0, 100.0, 100.0], 100.0, [4.0, -3.0]);
        assert!(here.is_empty(), "another zone is not drawn");

        let [x, y, rad] =
            map_circle(110.0, 200.0, 10.0, 100.0, 200.0, 2.0, [10.0, 20.0, 256.0, 256.0], 256.0, [4.0, -3.0]);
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

        let empty =
            NOTE.replace("CAMP_SPOTS is off. Bots are using the built spots only.", "No camp spot in this zone.");
        apply_camp(&mut view, &empty);
        assert!(view.spots.is_empty());
        assert_eq!(view.status, "No camp spot in this zone.");

        let mut gone = CampView::new();
        apply_camp(&mut gone, SPOT);
        let removed = SPOT.replace("\"o\":\"near\"", "\"o\":\"remove\"");
        apply_camp(&mut gone, &removed);
        assert!(gone.spots.is_empty(), "a remove reply drops the spot");
    }

    #[test]
    fn bc_lines_stay_out_of_the_log() {
        let lines = [
            SPOT,
            "Alice : hi",
            "----== SystemMessage ==----\nBC {\"o\":\"near\"\nYou found a camp.",
            "You are now GM hidden from other players.",
            "BC {",
            "BC hello from the server",
        ];
        // Kind 6 is the system channel. Only a `BC {` line is removed; the header and the other line stay.
        assert_eq!(
            visible_log(6, lines),
            vec![
                "Alice : hi".to_string(),
                "----== SystemMessage ==----\nYou found a camp.".to_string(),
                "You are now GM hidden from other players.".to_string(),
                "BC hello from the server".to_string(),
            ]
        );
        let (kept, hidden) = split_log(6, "----== SystemMessage ==----\nBC {\"o\":\"near\"\nYou found a camp.");
        assert_eq!(hidden, vec!["BC {\"o\":\"near\"".to_string()]);
        assert_eq!(kept, "----== SystemMessage ==----\nYou found a camp.");
        // Kinds 6 and 7: a camp reply is the header plus the BC line. Nothing is left to show.
        for kind in [6, 7] {
            let (kept, hidden) = split_log(kind, &format!("----== SystemMessage ==----\n{SPOT}"));
            assert_eq!(kept, "", "no bare SystemMessage header in the log");
            assert_eq!(hidden.len(), 1);
        }
        let (kept, _) = split_log(6, "----== SystemMessage ==----\n  \nBC {\"o\":\"list\"\n");
        assert_eq!(kept, "", "the header and blank lines alone are not a message");
        assert!(visible_log(6, [format!("----== SystemMessage ==----\n{SPOT}")]).is_empty());
        // A header with no BC line is an ordinary system message and stays whole.
        let (kept, _) = split_log(6, "----== SystemMessage ==----");
        assert_eq!(kept, "----== SystemMessage ==----");
        // A say (kind 0) is not the system channel, even when the text is a BC object.
        let said = format!("Hero : {SPOT}");
        let (kept, hidden) = split_log(0, &said);
        assert!(hidden.is_empty());
        assert_eq!(kept, said);
        assert!(hide_from_log(SPOT));
        assert!(!hide_from_log("Alice : !pos"));
        assert!(!hide_from_log("BC hello"), "BC plus ordinary text is not a wire line");
        assert!(hide_from_log("BC {not json"), "a cut that does not parse still stays out of the log");
        // Name is last, so a 150-byte cut keeps bots and shortens the name.
        let long = "c".repeat(80);
        let full = format!(
            concat!(
                r#"BC {{"o":"list","i":"gm-3","zn":101,"x":-120,"z":88,"r":40,"#,
                r#""lo":20,"hi":24,"k":"gm","on":true,"d":12,"b":2,"n":"{}"}}"#,
            ),
            long
        );
        assert!(full.len() > 150, "{}", full.len());
        let cut = wire(&full);
        assert!(cut.len() <= 150);
        let CampMsg::Spot(s) = parse_botcamp(&cut).unwrap() else { panic!("wire spot") };
        assert_eq!(s.bots, 2, "bots is whole because it comes before the name");
        assert!(s.name.ends_with('…'), "{}", s.name);
        assert!(s.name.starts_with('c'));
        assert!(hide_from_log(&cut));
        let CampMsg::Text { text, .. } = parse_botcamp(NOTE).unwrap() else { panic!("note") };
        assert!(text.starts_with("CAMP_SPOTS is off"));
        // A cut name on a "No camp spot…" note still clears the list.
        let empty = NOTE.replace(
            "CAMP_SPOTS is off. Bots are using the built spots only.",
            "No camp spot in this zone, and the rest of this sentence is long enough to be cut",
        );
        let cut_empty = wire(&empty);
        assert!(parse_botcamp(&cut_empty).is_some(), "{cut_empty}");
        let mut view = CampView::new();
        apply_camp(&mut view, SPOT);
        assert!(apply_camp(&mut view, &cut_empty));
        assert!(view.spots.is_empty());
        assert!(view.status.ends_with('…'));
        assert!(hide_from_log(&cut_empty));
    }

    #[test]
    fn a_number_cut_off_mid_digit_is_not_a_value() {
        // `b` ends on a digit. The old parser kept that prefix (`bots` was last and missing became 0,
        // or a cut `bots":1` from 12 became 1). It is not a count.
        let cut_b = concat!(
            r#"BC {"o":"list","i":"gm-3","zn":101,"x":-120,"z":88,"r":40,"#,
            r#""lo":20,"hi":24,"k":"gm","on":true,"d":12,"b":1"#
        );
        assert!(parse_botcamp(cut_b).is_none());
        assert!(hide_from_log(cut_b));
        let cut_d =
            concat!(r#"BC {"o":"near","i":"gm-1","zn":1,"x":0,"z":0,"r":40,"lo":1,"hi":3,"k":"gm","on":true,"d":1"#);
        assert!(parse_botcamp(cut_d).is_none(), "dist 1 cut from 12 or 120 is not a distance");
        assert!(hide_from_log(cut_d));
        // The same digits, finished, then the name: that count is real.
        let whole = r#"BC {"o":"list","i":"gm-3","zn":101,"x":-120,"z":88,"r":40,"lo":20,"hi":24,"k":"gm","on":true,"d":12,"b":12,"n":"creek"}"#;
        let CampMsg::Spot(s) = parse_botcamp(whole).unwrap() else { panic!("spot") };
        assert_eq!(s.bots, 12);
        assert!((s.dist - 12.0).abs() < 0.01);
        // The previous wire, cut inside `bots`, must not come back as bots 1.
        let old = concat!(
            r#"BOTCAMP {"op":"near","id":"gm-1","zone":1,"x":0.0,"y":0.0,"z":0.0,"r":40.0,"#,
            r#""lo":1,"hi":3,"name":"a","kind":"gm","on":true,"dist":12.4,"bots":1"#
        );
        match parse_botcamp(old) {
            Some(CampMsg::Spot(s)) => assert_ne!(s.bots, 1, "a digit cut out of bots is not the count"),
            Some(_) => panic!("text"),
            None => {}
        }
    }

    #[test]
    fn every_button_builds_the_chat_line() {
        #[cfg(feature = "dev-tools")]
        {
            assert_eq!(press_camp(0, None, 18, 22, "").lines, vec![REFRESH]);
            let marked = press_camp(1, None, 18, 22, "creek");
            assert_eq!(marked.lines, vec!["!botcamp add 18 22 creek --json".to_string()]);
            assert!(marked.fresh, "the list follows the BC reply, it is not sent with the add");
            assert_eq!(press_camp(1, None, 18, 22, "").lines[0], "!botcamp add 18 22 --json");
            assert_eq!(
                press_camp(1, None, 18, 22, "creek --json camp").lines[0],
                "!botcamp add 18 22 creek camp --json"
            );

            let on = sample_spot(true, 40.0);
            let toggle = press_spot(0, &on, None);
            assert_eq!(toggle.lines, vec!["!botcamp off gm-3 --json".to_string()]);
            assert!(toggle.fresh);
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
        }

        assert_eq!(press_gm(0, None, 50, 0).line.as_deref(), Some("!pos"));
        assert_eq!(press_gm(1, None, 50, 0).line.as_deref(), Some("!time"));
        assert_eq!(press_gm(2, None, 50, 0).line.as_deref(), Some("!hide"));
        assert_eq!(press_gm(3, None, 50, 0).line.as_deref(), Some("!godmode"));
        assert_eq!(press_gm(4, None, 50, 0).ask, Some(Ask::Names { bring: false }));
        assert_eq!(press_gm(6, None, 50, 0).ask, Some(Ask::Mobs { spawn: false }));
        assert_eq!(picker_fallback(Ask::Mobs { spawn: false }, false), Some(Ask::GotoId));
        assert_eq!(picker_fallback(Ask::Zones, false), Some(Ask::Zone));
        assert_eq!(picker_fallback(Ask::Zones, true), Some(Ask::ZoneForMob));
        assert_eq!(finish_ask(Ask::ZoneForMob, "100").mob_zone, Some(100));
        assert!(finish_ask(Ask::ZoneForMob, "100").line.is_none());
        assert!(finish_ask(Ask::ZoneForMob, "100").pending.is_none());
        assert_eq!(zone_command(230), "!zone 230");
        assert_eq!(gotoid_command(12345), "!gotoid 12345");
        assert_eq!(spawn_command(99), "!spawnmob 99");
        assert_eq!(goto_command("Alice"), "!goto Alice");
        assert_eq!(finish_ask(Ask::Goto, "Alice").line.as_deref(), Some("!goto Alice"));
        assert_eq!(finish_ask(Ask::GotoId, "12345").line.as_deref(), Some("!gotoid 12345"));
        assert!(finish_ask(Ask::Goto, "").line.is_none());
        assert!(finish_ask(Ask::GotoId, "0").line.is_none());

        let speed = press_gm(11, None, 50, 0);
        assert_eq!(speed.speed, 60);
        assert_eq!(speed.line.as_deref(), Some("!speed 60"));
        assert_eq!(step_speed(0, -1), 0, "speed does not go negative");
        assert!(press_gm(10, None, 0, 0).line.is_none(), "0 is already the floor");
        assert_eq!(press_gm(11, None, 0, 0).line.as_deref(), Some("!speed 10"));
        assert_eq!(speed_label(0), "override");
        assert_eq!(speed_label(60), "60");
        let weather = press_gm(13, None, 50, 19);
        assert_eq!(weather.weather, 19);
        assert!(weather.line.is_none(), "stepping the id does not change the zone");

        #[cfg(feature = "dev-tools")]
        {
            let (now, later) = paced(&press_camp(1, None, 18, 22, "creek").lines);
            assert_eq!(now.as_deref(), Some("/say !botcamp add 18 22 creek --json"));
            assert!(later.is_none(), "the list is not the next packet");
        }
        assert_eq!(paced(&["!pos".into()]).0.as_deref(), Some("/say !pos"));
        assert!(paced(&["!pos".into()]).1.is_none());
    }

    #[test]
    fn destructive_buttons_wait_for_a_second_tap() {
        let bring = press_gm(5, None, 50, 0);
        assert!(bring.line.is_none());
        assert_eq!(bring.ask, Some(Ask::Names { bring: true }));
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

        #[cfg(feature = "dev-tools")]
        {
            let spot = sample_spot(true, 40.0);
            let once = press_spot(3, &spot, None);
            assert!(once.lines.is_empty());
            let twice = press_spot(3, &spot, once.pending.clone());
            assert_eq!(twice.lines[0], "!botcamp remove gm-3 --json");
            let elsewhere = press_camp(0, once.pending, 1, 3, "");
            assert!(elsewhere.pending.is_none());
            assert_eq!(elsewhere.lines, vec![REFRESH]);
        }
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
    fn a_spot_hit_follows_its_id_when_the_list_moves() {
        let a = sample_id("gm-1", "gm");
        let b = sample_id("gm-9", "built");
        let slots = vec!["gm-1".to_string(), "gm-9".to_string()];
        let moved = vec![b.clone(), a.clone()];
        let hit = spot_by_slot(&slots, &moved, 0).unwrap();
        assert_eq!(hit.id, "gm-1");
        assert_ne!(moved[0].id, hit.id, "row 0 is a different spot after the reply");
        assert!(spot_by_slot(&slots, &moved[..1], 0).is_none(), "the id left the list");
        assert!(!spot_command_allowed("built", 1));
        assert!(!spot_command_allowed("built", 3));
        assert!(spot_command_allowed("built", 0));
        assert!(spot_command_allowed("gm", 2));
    }

    #[test]
    fn a_built_spot_shows_only_on_off() {
        let hits = [SpotHit { slot: 0, gm: false }, SpotHit { slot: 4, gm: true }];
        let (_, actions) = camp_buttons([0.0, 0.0, 400.0, 800.0], 36.0, 4.0, 0.0, &hits, false);
        let built: Vec<u8> = actions.iter().filter(|b| b.id == 0).map(|b| b.sub).collect();
        let gm: Vec<u8> = actions.iter().filter(|b| b.id == 4).map(|b| b.sub).collect();
        assert_eq!(built, vec![0], "no radius and no remove on a built spot");
        assert_eq!(gm, vec![0, 1, 2, 3]);
    }

    #[test]
    fn a_full_gate_retries_then_drops_and_blocked_or_handled_lines_never_retry() {
        let mut q = Vec::new();
        enqueue_says(&mut q, &["!pos".into()], true);
        assert_eq!(q.len(), 1);
        assert!(q[0].listen);
        assert_eq!(q[0].tries, 0);
        assert!(q[0].line.starts_with("/say !pos"));
        // A full gate leaves the line. The first three still retry; the fourth drops it.
        let held = on_say(&q[0].line, q[0].listen, 0, Said::Full);
        assert!(held.retry && !held.dequeue && !held.sent && !held.fresh && !held.arm && !held.give_up);
        let third = on_say(&q[0].line, q[0].listen, 2, Said::Full);
        assert!(third.retry && !third.give_up, "the third retry is still allowed");
        let dropped = on_say(&q[0].line, q[0].listen, SAY_RETRIES, Said::Full);
        assert!(dropped.dequeue && dropped.give_up && !dropped.retry && !dropped.arm && !dropped.fresh);
        assert_eq!(couldnt_send(&q[0].line), "Couldn't send: !pos");
        let sent = on_say(&q[0].line, q[0].listen, 0, Said::Sent);
        assert!(sent.dequeue && sent.sent && sent.arm && !sent.fresh && !sent.retry && !sent.give_up);
        #[cfg(feature = "dev-tools")]
        {
            let mut listed = Vec::new();
            enqueue_says(&mut listed, &[REFRESH.into()], false);
            let list = on_say(&listed[0].line, listed[0].listen, 0, Said::Sent);
            assert!(list.dequeue && list.fresh && !list.arm);
            let full_list = on_say(&listed[0].line, false, 0, Said::Full);
            assert!(!full_list.fresh && full_list.retry, "a refresh that did not go out does not wipe the spots");
        }
        // A filter that blocks the line: gone at once with 'Couldn't send', no retries.
        let blocked = on_say(&q[0].line, true, 0, Said::Blocked);
        assert!(blocked.dequeue && blocked.give_up && !blocked.retry && !blocked.sent && !blocked.arm);
        // A mod that took the line acted on it: done, no retry, no error, no GM window, no refresh.
        let handled = on_say(&q[0].line, true, 0, Said::Handled);
        assert!(handled.dequeue && !handled.give_up && !handled.retry && !handled.sent && !handled.arm);
        #[cfg(feature = "dev-tools")]
        {
            let handled_list = on_say(&say_line(REFRESH), false, 0, Said::Handled);
            assert!(!handled_list.fresh, "a list a mod took never reached the server");
        }
        assert_eq!(say_body("/say !pos"), "!pos");
        assert!(!pump_open(true, true, false), "a sub-target prompt refuses the say");
        assert!(pump_open(true, false, false));
        assert!(!pump_open(true, false, true), "an open chat line holds the queue");
        assert!(!pump_open(false, false, false));
        // A second command waits in front of a refresh that is still queued.
        #[cfg(feature = "dev-tools")]
        {
            let mut q = vec![PendingSay { line: say_line(REFRESH), listen: false, tries: 0 }];
            enqueue_says(&mut q, &["!hide".into()], true);
            assert_eq!(q.len(), 2);
            assert!(q[0].line.contains("!hide"));
            assert!(q[1].line.contains(REFRESH));
        }
    }

    #[test]
    fn what_textcmd_did_comes_from_its_answers_not_the_log() {
        let line = "/say !pos";
        // The gate gave a slot: sent, whatever the log shows (a filter may hide the echo).
        assert_eq!(said(false, line, Some(line), Some(true)), Said::Sent);
        // The gate stamped its second but had no queue slot. No `>>` line is needed to see it.
        assert_eq!(said(false, line, Some(line), Some(false)), Said::Full);
        // A typed filter dropped the line.
        assert_eq!(said(false, line, None, None), Said::Blocked);
        // A typed filter rewrote it into a command that is not a say (an /echo, a mod command).
        assert_eq!(said(false, line, Some("/echo pos"), None), Said::Handled);
        // A rewrite that is still a say goes by the gate.
        assert_eq!(said(false, line, Some("/say !pos 1"), Some(true)), Said::Sent);
        // A mod's own command took it.
        assert_eq!(said(true, line, None, None), Said::Handled);
        // The unchanged say never reached the gate: textcmd refused it.
        assert_eq!(said(false, line, Some(line), None), Said::Blocked);
        // A rewrite into nothing, or into another say the gate never saw, sent nothing either.
        assert_eq!(said(false, line, Some(""), None), Said::Blocked);
        assert_eq!(said(false, line, Some("   "), None), Said::Blocked);
        assert_eq!(said(false, line, Some("/say !pos 1"), None), Said::Blocked);
        assert_eq!(said(false, line, Some("/s !pos"), None), Said::Blocked);
        assert_eq!(said(false, line, Some("/Say !pos"), None), Said::Blocked);
        // A rewrite into a command whose name only starts like a say is still that command.
        assert_eq!(said(false, line, Some("/shout hi"), None), Said::Handled);
        // The hook passes the gate's answer through and is read once.
        take_chat_gate();
        assert!(!note_chat_gate(false));
        assert_eq!(take_chat_gate(), Some(false));
        assert_eq!(take_chat_gate(), None);
        assert!(note_chat_gate(true));
        assert_eq!(take_chat_gate(), Some(true));
    }

    #[cfg(feature = "dev-tools")]
    #[test]
    fn a_camp_action_refreshes_once_after_its_own_reply_or_three_seconds() {
        let on = sample_spot(true, 40.0);
        let toggle = press_spot(0, &on, None);
        let mut q = Vec::new();
        enqueue_says(&mut q, &toggle.lines, false);
        assert_eq!(q.len(), 1, "the list is not queued with the toggle");
        let op = camp_action(&q[0].line).expect("a toggle is a camp action");
        assert!(op == "on" || op == "off");
        assert_eq!(camp_action("/say !botcamp list --json"), None);
        assert_eq!(camp_action("/say !botcamp near --json"), None);
        assert_eq!(camp_action("/say !botcamp remove gm-3 --json").as_deref(), Some("remove"));
        assert_eq!(camp_action("/say !pos"), None);

        let t0 = Instant::now();
        let at = t0 + Duration::from_secs(2);
        let mut wait = Some(arm_refresh(t0, "remove".into()));
        assert!(!take_refresh(&mut wait, &[], at));
        // A list reply (to an earlier or a manual refresh) is not this action's reply.
        assert!(!take_refresh(&mut wait, &["list".into(), "near".into()], at), "a list reply does not fire it");
        assert!(!take_refresh(&mut wait, &["radius".into()], at), "another action's reply does not fire it");
        assert!(wait.is_some());
        assert!(take_refresh(&mut wait, &["remove".into()], at), "its own reply sends one list");
        assert!(wait.is_none());
        assert!(!take_refresh(&mut wait, &["remove".into()], at), "a second reply does not send another");

        let mut wait = Some(arm_refresh(t0, "on".into()));
        assert!(!take_refresh(&mut wait, &[], t0 + Duration::from_millis(2999)));
        assert!(take_refresh(&mut wait, &[], t0 + REFRESH_AFTER), "three seconds with no reply still refreshes");
        assert!(wait.is_none());

        // The reply's op is read from spots and text notes alike.
        assert_eq!(reply_op(SPOT).as_deref(), Some("near"));
        let removed = SPOT.replace("\"o\":\"near\"", "\"o\":\"remove\"");
        assert_eq!(reply_op(&removed).as_deref(), Some("remove"));
        assert_eq!(reply_op("Alice : hi"), None);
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
        let mut s = sample_id("gm-3", "gm");
        s.on = on;
        s.r = r;
        s
    }

    fn sample_id(id: &str, kind: &str) -> Spot {
        Spot {
            op: "near".into(),
            id: id.into(),
            zone: 101,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            r: 40.0,
            lo: 20,
            hi: 24,
            name: "creek".into(),
            kind: kind.into(),
            on: true,
            dist: 12.0,
            bots: 1,
        }
    }
}
