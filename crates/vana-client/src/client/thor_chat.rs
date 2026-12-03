//! Companion chat log. Reads the client's `ChatLog` (already filtered the way the game view filters
//! battle lines) and lays it out for the bottom screen. No packets, no second copy of the log:
//! `Board` only keeps the wrapped rows of the tab on screen.

use super::combat::{self, ChatLog};
use super::thor_logic::{self, ScreenLayout};

/// Bottom-bar tab. Keyboard stays 4, Wiki 5, GM 6.
pub const TAB: u8 = thor_logic::CHAT_TAB;

pub const N: usize = 10;
pub const ALL: u8 = 0;
pub const SAY: u8 = 1;
pub const SHOUT: u8 = 2;
pub const PARTY: u8 = 3;
pub const LS1: u8 = 4;
pub const LS2: u8 = 5;
pub const TELL: u8 = 6;
pub const EMOTE: u8 = 7;
pub const SYSTEM: u8 = 8;
pub const BATTLE: u8 = 9;

/// Short labels that fit a thumb. Shout includes yell. LS1 / LS2 are linkshell 1 and 2.
pub const LABELS: [&str; N] = [
    "All", "Say", "Shout", "Party", "LS1", "LS2", "Tell", "Emote", "System", "Battle",
];

/// Battle lines stay off All. The companion has no toggle for it in this job.
pub const BATTLE_IN_ALL: bool = false;

/// One wrapped row, in layout units. The retail chat line is about this tall.
pub const LINE: f32 = 16.0;

/// Where a Reply goes on the keyboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Say,
    Shout,
    Yell,
    Party,
    Ls,
    Ls2,
    Tell(String),
}

/// One wrapped row of a log line. `k` is the log's line number.
#[derive(Clone, Debug)]
pub struct Row {
    pub k: usize,
    pub text: String,
    pub colour: [u8; 4],
    pub reply: Option<Reply>,
}

/// How far the viewport sits above the newest row. `back == 0` follows the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Follow {
    pub back: usize,
    pub follow: bool,
    pub fresh: u32,
}

impl Follow {
    pub const fn bottom() -> Self {
        Self { back: 0, follow: true, fresh: 0 }
    }
}

/// Channel tabs, the find box, and the log rectangle inside `area`.
#[derive(Clone, Debug)]
pub struct Chrome {
    pub rail: bool,
    pub tabs: Vec<(u8, [f32; 4])>,
    pub tab_clip: [f32; 4],
    pub tab_max: f32,
    pub find: [f32; 4],
    pub log: [f32; 4],
    pub reply: [f32; 4],
    pub jump: [f32; 4],
}

/// The open tab, unread marks, scroll, and the wrapped rows of that tab.
pub struct Board {
    pub tab: u8,
    seen: [usize; N],
    primed: bool,
    pub follow: Follow,
    pub cursor: Option<usize>,
    pub query: String,
    pub find: bool,
    pub offer: bool,
    pub tab_scroll: f32,
    switched: bool,
    rows: Vec<Row>,
    covered_start: usize,
    covered_end: usize,
    edits: u64,
    width_bits: u32,
    query_key: u64,
    visible: usize,
    drag: f32,
    pub page_ms: u32,
    rail: bool,
    tab_max: f32,
}

impl Board {
    pub const fn new() -> Self {
        Self {
            tab: ALL,
            seen: [0; N],
            primed: false,
            follow: Follow::bottom(),
            cursor: None,
            query: String::new(),
            find: false,
            offer: false,
            tab_scroll: 0.0,
            switched: false,
            rows: Vec::new(),
            covered_start: 0,
            covered_end: 0,
            edits: 0,
            width_bits: 0,
            query_key: 0,
            visible: 1,
            drag: 0.0,
            page_ms: 0,
            rail: false,
            tab_max: 0.0,
        }
    }

    pub fn set_tab(&mut self, tab: u8) {
        let tab = tab.min(N as u8 - 1);
        if tab == self.tab {
            return;
        }
        self.tab = tab;
        self.switched = true;
        self.offer = false;
    }

    pub fn cycle(&mut self, delta: i32) {
        let n = N as i32;
        let t = (self.tab as i32 + delta).rem_euclid(n) as u8;
        self.set_tab(t);
    }

    pub fn set_visible(&mut self, visible: usize) {
        self.visible = visible.max(1);
        self.clamp_cursor();
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn row(&self, i: usize) -> Option<&Row> {
        self.rows.get(i)
    }

    pub fn selected(&self) -> Option<&Row> {
        self.rows.get(self.cursor?)
    }

    /// First wrapped row to draw, and how many fit.
    pub fn window(&self) -> (usize, usize) {
        let total = self.rows.len();
        let vis = self.visible.max(1);
        if total == 0 {
            return (0, 0);
        }
        let first = first_row(&self.follow, total, vis);
        let n = vis.min(total - first);
        (first, n)
    }

    /// Rebuild or extend the wrapped rows from the log. Battle lines already dropped by the game's
    /// filters are not in `chat`.
    pub fn sync(
        &mut self,
        chat: &ChatLog,
        stamps: (u32, bool),
        width: f32,
        visible: usize,
        measure: &mut dyn FnMut(&str) -> f32,
    ) {
        let start = chat.start();
        let len = chat.len();
        let edits = chat.edits();
        let qk = query_key(&self.query);
        let bits = width.to_bits();
        let query_changed = self.primed && self.query_key != qk;
        let rebuild = self.switched
            || query_changed
            || self.covered_start != start
            || self.edits != edits
            || self.width_bits != bits
            || self.query_key != qk
            || len < self.covered_end;
        let prev_rows = self.rows.len();
        if rebuild {
            self.rows.clear();
            self.covered_end = start;
            self.covered_start = start;
            self.edits = edits;
            self.width_bits = bits;
            self.query_key = qk;
        }
        for k in self.covered_end..len {
            self.push_k(chat, k, stamps, width, measure);
        }
        self.covered_end = len;
        let total = self.rows.len();
        self.visible = visible.max(1);
        if self.switched || query_changed {
            self.follow = Follow::bottom();
            self.cursor = total.checked_sub(1);
            self.offer = false;
            self.switched = false;
        } else if !rebuild {
            let added = total.saturating_sub(prev_rows);
            note_append(&mut self.follow, added);
            if self.follow.follow {
                self.cursor = total.checked_sub(1);
            } else {
                self.clamp_cursor();
            }
        } else if self.follow.follow {
            self.follow = Follow::bottom();
            self.cursor = total.checked_sub(1);
        } else {
            let max_back = total.saturating_sub(self.visible);
            self.follow.back = self.follow.back.min(max_back);
            self.clamp_cursor();
        }
        self.mark(len);
    }

    fn push_k(
        &mut self,
        chat: &ChatLog,
        k: usize,
        stamps: (u32, bool),
        width: f32,
        measure: &mut dyn FnMut(&str) -> f32,
    ) {
        let Some(((text, colour), (time, is_chat, _))) = chat.timed(k) else { return };
        let mode = chat.mode(k).unwrap_or(combat::NO_MODE);
        if !shows(self.tab, mode, BATTLE_IN_ALL) {
            return;
        }
        let who = chat.who(k).map(|(n, _)| n);
        let stamp = stamp_prefix(stamps.0, stamps.1, time, is_chat);
        let shown = if stamp.is_empty() { text.clone() } else { format!("{stamp}{text}") };
        if !self.query.is_empty() && !contains_ignore(&shown, &self.query) {
            return;
        }
        let reply = reply_of(mode, who, text);
        for piece in wrap_text(&shown, width, measure) {
            self.rows.push(Row { k, text: piece, colour: *colour, reply: reply.clone() });
        }
    }

    fn mark(&mut self, len: usize) {
        if !self.primed {
            self.seen = [len; N];
            self.primed = true;
        }
        mark_seen(&mut self.seen, self.tab, len);
    }

    /// Unread on each tab since it was last on screen. The open tab is always 0. All counts as
    /// viewing every tab it shows, so a say you just read on All is not waiting on Say. Battle
    /// stays unread until Battle (All does not show it).
    pub fn badges(&self, modes: &[u16], start: usize, len: usize) -> [u32; N] {
        let mut out = [0u32; N];
        if !self.primed {
            return out;
        }
        for t in 0..N {
            if t == self.tab as usize {
                continue;
            }
            let from = self.seen[t].clamp(start, len);
            let Some(slice) = modes.get(from.saturating_sub(start)..) else { continue };
            let n = slice.iter().filter(|&&m| shows(t as u8, m, BATTLE_IN_ALL)).count();
            out[t] = u32::try_from(n).unwrap_or(u32::MAX);
        }
        out
    }

    pub fn label(&self, index: usize, badges: &[u32; N]) -> String {
        let name = LABELS.get(index).copied().unwrap_or("");
        let n = badges.get(index).copied().unwrap_or(0);
        if n == 0 {
            name.to_string()
        } else if n > 99 {
            format!("{name} 99+")
        } else {
            format!("{name} {n}")
        }
    }

    /// One wrapped row toward newer (`delta` > 0) or older. False at the end of the log.
    pub fn step_line(&mut self, delta: i32) -> bool {
        let total = self.rows.len();
        if total == 0 {
            return false;
        }
        let cur = self.cursor.unwrap_or(total - 1) as i32;
        let next = (cur + delta).clamp(0, total as i32 - 1);
        if next == cur {
            return false;
        }
        self.cursor = Some(next as usize);
        self.reveal_row(next as usize);
        // A step off the newest row stops following, even when that row is still on screen.
        if (next as usize) + 1 < total {
            self.follow.follow = false;
        }
        self.offer = false;
        true
    }

    pub fn page(&mut self, dir: i32) {
        let total = self.rows.len();
        if total == 0 {
            return;
        }
        let vis = self.visible.max(1) as i32;
        let cur = self.cursor.unwrap_or(total - 1) as i32;
        let next = (cur + dir * vis).clamp(0, total as i32 - 1) as usize;
        self.cursor = Some(next);
        self.reveal_row(next);
        self.offer = false;
    }

    pub fn jump(&mut self) {
        self.follow = Follow::bottom();
        self.cursor = self.rows.len().checked_sub(1);
        self.offer = false;
    }

    /// Finger drag. Positive `dy` (finger moved down) reveals older rows.
    pub fn drag(&mut self, dy: f32) {
        if !dy.is_finite() {
            return;
        }
        self.drag += dy;
        let steps = (self.drag / LINE) as i32;
        if steps == 0 {
            return;
        }
        self.drag -= steps as f32 * LINE;
        self.scroll_rows(-steps);
        self.offer = false;
    }

    pub fn note_rail(&mut self, rail: bool, tab_max: f32) {
        self.rail = rail;
        self.tab_max = tab_max.max(0.0);
        self.tab_scroll = self.tab_scroll.clamp(0.0, self.tab_max);
    }

    pub fn scroll_tabs(&mut self, delta: f32, max: f32) {
        if !delta.is_finite() {
            return;
        }
        self.tab_scroll = (self.tab_scroll - delta).clamp(0.0, max.max(0.0));
    }

    /// A drag on the channel rail. Vertical when the tabs are a column, horizontal when they are a row.
    pub fn scroll_rail(&mut self, dx: f32, dy: f32) {
        let delta = if self.rail { dy } else { dx };
        self.scroll_tabs(delta, self.tab_max);
    }

    /// Keep the open channel tab inside its clip.
    pub fn reveal_tab(&mut self, chrome: &Chrome) {
        let Some((_, r)) = chrome.tabs.iter().find(|(id, _)| *id == self.tab) else { return };
        let clip = chrome.tab_clip;
        if chrome.rail {
            let y = r[1] - self.tab_scroll;
            if y < clip[1] {
                self.tab_scroll = (r[1] - clip[1]).max(0.0);
            } else if y + r[3] > clip[1] + clip[3] {
                self.tab_scroll = (r[1] + r[3] - (clip[1] + clip[3])).max(0.0);
            }
        } else {
            let x = r[0] - self.tab_scroll;
            if x < clip[0] {
                self.tab_scroll = (r[0] - clip[0]).max(0.0);
            } else if x + r[2] > clip[0] + clip[2] {
                self.tab_scroll = (r[0] + r[2] - (clip[0] + clip[2])).max(0.0);
            }
        }
        self.tab_scroll = self.tab_scroll.clamp(0.0, chrome.tab_max);
    }

    fn scroll_rows(&mut self, delta: i32) {
        scroll_rows(&mut self.follow, delta, self.rows.len(), self.visible);
        self.clamp_cursor();
    }

    fn reveal_row(&mut self, index: usize) {
        let total = self.rows.len();
        let vis = self.visible.max(1);
        let first = first_row(&self.follow, total, vis);
        let last = first + vis - 1;
        if index < first {
            scroll_rows(&mut self.follow, -((first - index) as i32), total, vis);
        } else if index > last {
            scroll_rows(&mut self.follow, (index - last) as i32, total, vis);
        }
    }

    fn clamp_cursor(&mut self) {
        let total = self.rows.len();
        if total == 0 {
            self.cursor = None;
            return;
        }
        let vis = self.visible.max(1);
        let first = first_row(&self.follow, total, vis);
        let last = (first + vis - 1).min(total - 1);
        let c = self.cursor.unwrap_or(last).clamp(first, last);
        self.cursor = Some(c);
    }

    /// Mix of what the chat page draws besides the log text itself.
    pub fn bits(&self) -> u64 {
        let mut h = self.tab as u64;
        h = h.wrapping_mul(0x9E37_79B9).wrapping_add(self.follow.back as u64);
        h ^= (self.follow.follow as u64) << 8;
        h ^= (self.follow.fresh as u64) << 16;
        h ^= self.cursor.unwrap_or(0) as u64 ^ ((self.find as u64) << 40) ^ ((self.offer as u64) << 41);
        h ^= self.tab_scroll.to_bits() as u64;
        h = h.wrapping_mul(0x1000_0000_01b3).wrapping_add(self.query.len() as u64);
        for b in self.query.bytes().take(48) {
            h = h.wrapping_mul(0x1000_0000_01b3).wrapping_add(b as u64);
        }
        h
    }
}

fn query_key(q: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut s = std::collections::hash_map::DefaultHasher::new();
    q.hash(&mut s);
    s.finish()
}

fn mark_seen(seen: &mut [usize; N], tab: u8, len: usize) {
    let t = (tab as usize).min(N - 1);
    seen[t] = len;
    if t == ALL as usize {
        for i in 0..N {
            if i == BATTLE as usize && !BATTLE_IN_ALL {
                continue;
            }
            seen[i] = len;
        }
    }
}

/// A line of this mode belongs on `tab`. All leaves battle lines out.
pub fn shows(tab: u8, mode: u16, battle_in_all: bool) -> bool {
    if tab == BATTLE {
        return combat::is_battle(mode);
    }
    if combat::is_battle(mode) {
        return tab == ALL && battle_in_all;
    }
    if tab == ALL {
        return true;
    }
    if mode >= 0x100 {
        return false;
    }
    let m = mode as u8;
    match tab {
        SAY => matches!(m, 1 | 9),
        SHOUT => matches!(m, 2 | 10 | 3 | 11),
        PARTY => matches!(m, 5 | 13 | 0xd2),
        LS1 => matches!(m, 6 | 14 | 0xcd),
        LS2 => matches!(m, 0xd5 | 0xd6 | 0xd9),
        TELL => matches!(m, 4 | 12),
        EMOTE => matches!(m, 7 | 15 | 0xd0),
        SYSTEM => is_system(m),
        _ => false,
    }
}

/// Command text, the system banner, and the log window's System rows. Not a channel and not battle.
pub fn is_system(mode: u8) -> bool {
    matches!(mode, 8 | 16 | 0x79 | 0x7b | 0xc8 | 127..=140)
}

/// Tell keeps the sender. Party and linkshell set that channel. Yell is its own prefix.
/// Emote answers in say. System and battle are not a reply.
pub fn reply_of(mode: u16, who: Option<&str>, text: &str) -> Option<Reply> {
    if combat::is_battle(mode) || mode >= 0x100 {
        return None;
    }
    let m = mode as u8;
    Some(match m {
        1 | 9 => Reply::Say,
        2 | 10 => Reply::Shout,
        3 | 11 => Reply::Yell,
        5 | 13 | 0xd2 => Reply::Party,
        6 | 14 | 0xcd => Reply::Ls,
        0xd5 | 0xd6 | 0xd9 => Reply::Ls2,
        4 | 12 => Reply::Tell(tell_name(who, text)),
        7 | 15 | 0xd0 => Reply::Say,
        _ => return None,
    })
}

fn tell_name(who: Option<&str>, text: &str) -> String {
    if let Some(n) = who.map(str::trim).filter(|n| !n.is_empty()) {
        return n.to_string();
    }
    let text = text.trim_start_matches("[GM]");
    if let Some(rest) = text.strip_prefix(">>") {
        if let Some((name, _)) = rest.split_once(" : ") {
            return name.trim().to_string();
        }
    }
    if let Some((name, _)) = text.split_once(">>") {
        return name.trim().trim_start_matches("[GM]").to_string();
    }
    String::new()
}

/// Keyboard chip index: Say, Party, LS, LS2, Shout, Tell.
pub fn keyboard_channel(reply: &Reply) -> u8 {
    match reply {
        Reply::Say => 0,
        Reply::Party => 1,
        Reply::Ls => 2,
        Reply::Ls2 => 3,
        Reply::Shout | Reply::Yell => 4,
        Reply::Tell(_) => 5,
    }
}

pub fn keyboard_prefix(reply: &Reply) -> String {
    match reply {
        Reply::Say => "/say ".to_string(),
        Reply::Shout => "/shout ".to_string(),
        Reply::Yell => "/yell ".to_string(),
        Reply::Party => "/party ".to_string(),
        Reply::Ls => "/linkshell ".to_string(),
        Reply::Ls2 => "/linkshell2 ".to_string(),
        Reply::Tell(n) if n.is_empty() => "/tell ".to_string(),
        Reply::Tell(n) => format!("/tell {n} "),
    }
}

/// Timestamp the log already stored, under the same rule as the game view (config 0xb5, and the
/// every-line switch).
pub fn stamp_prefix(mode: u32, all_lines: bool, time: [u8; 3], chat: bool) -> String {
    match (all_lines, chat) {
        (true, _) => super::cfgapply::stamp_text(if mode == 0 { 2 } else { mode }, time),
        (false, true) => super::cfgapply::stamp_text(mode, time),
        _ => String::new(),
    }
}

fn contains_ignore(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    hay.to_lowercase().contains(&needle.to_lowercase())
}

/// Words onto lines of at most `max`. A word wider than the line breaks by character.
pub fn wrap_text(line: &str, max: f32, measure: &mut dyn FnMut(&str) -> f32) -> Vec<String> {
    if line.is_empty() {
        return Vec::new();
    }
    if !max.is_finite() || max < 1.0 {
        return vec![line.to_string()];
    }
    let mut out = Vec::new();
    for (i, part) in line.split('\n').enumerate() {
        if i > 0 && part.is_empty() {
            out.push(String::new());
            continue;
        }
        wrap_part(part, max, measure, &mut out);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn wrap_part(line: &str, max: f32, measure: &mut dyn FnMut(&str) -> f32, out: &mut Vec<String>) {
    let mut cur = String::new();
    for word in line.split_inclusive(' ') {
        if !cur.is_empty() && measure(&(cur.clone() + word.trim_end())) > max {
            out.push(std::mem::take(&mut cur).trim_end().to_string());
        }
        cur.push_str(word);
        while measure(cur.trim_end()) > max && cur.chars().count() > 1 {
            let mut head = String::new();
            for ch in cur.chars() {
                let next = format!("{head}{ch}");
                if measure(&next) > max && !head.is_empty() {
                    break;
                }
                head.push(ch);
                if measure(&head) > max {
                    break;
                }
            }
            if head.is_empty() {
                break;
            }
            let rest = cur[head.len()..].to_string();
            if rest.is_empty() {
                break;
            }
            cur = rest;
            out.push(head);
        }
    }
    if !cur.trim_end().is_empty() || out.is_empty() {
        out.push(cur.trim_end().to_string());
    }
}

pub fn visible_rows(log_h: f32) -> usize {
    (log_h / LINE).floor().max(1.0) as usize
}

fn note_append(s: &mut Follow, added: usize) {
    if added == 0 {
        return;
    }
    if s.follow {
        s.back = 0;
        s.fresh = 0;
    } else {
        s.fresh = s.fresh.saturating_add(u32::try_from(added).unwrap_or(u32::MAX));
    }
}

/// `delta` > 0 moves toward newer rows.
pub fn scroll_rows(s: &mut Follow, delta: i32, total: usize, visible: usize) {
    let vis = visible.max(1);
    let max_back = total.saturating_sub(vis);
    let next = if delta >= 0 {
        s.back.saturating_sub(delta as usize)
    } else {
        s.back.saturating_add((-delta) as usize).min(max_back)
    };
    s.back = next.min(max_back);
    if s.back == 0 {
        s.follow = true;
        s.fresh = 0;
    } else {
        s.follow = false;
    }
}

pub fn first_row(s: &Follow, total: usize, visible: usize) -> usize {
    let vis = visible.max(1).min(total.max(1));
    total.saturating_sub(vis).saturating_sub(s.back)
}

/// Channel tabs on a side rail when the frame allows one, otherwise one scrolling row.
pub fn chat_layout(layout: &ScreenLayout, area: [f32; 4], reply: bool, jump: bool) -> Chrome {
    let t = layout.target.max(1.0);
    let g = layout.gap.max(0.0);
    let rail = layout.rails && area[2] >= t * 6.0 && area[3] >= t * 4.0;
    let (tab_clip, content) = if rail {
        let w = (t * 2.8).min(area[2] * 0.36).max(t);
        ([area[0], area[1], w, area[3]], [area[0] + w + g, area[1], (area[2] - w - g).max(1.0), area[3]])
    } else {
        let h = t.min(area[3]);
        ([area[0], area[1], area[2], h], [area[0], area[1] + h + g, area[2], (area[3] - h - g).max(1.0)])
    };
    let (tabs, tab_max) = place_tabs(rail, tab_clip, t, g);
    let find_h = t.min(content[3]);
    let find = [content[0], content[1], content[2], find_h];
    let mut y = content[1] + find_h + g;
    let bottom = content[1] + content[3];
    let reply_h = if reply { t.min((bottom - y).max(0.0)) } else { 0.0 };
    let jump_h = if jump { t.min((bottom - y - reply_h).max(0.0)) } else { 0.0 };
    let log_h = (bottom - y - reply_h - jump_h).max(1.0);
    let log = [content[0], y, content[2], log_h];
    y += log_h;
    // Full width, same as Reply: a short button on the right is skipped by the d-pad, which
    // steps from the log line onto the wider control below it.
    let jump = if jump_h > 1.0 { [content[0], y, content[2], jump_h] } else { [0.0; 4] };
    y += jump_h;
    let reply_r = if reply_h > 1.0 { [content[0], y, content[2], reply_h] } else { [0.0; 4] };
    Chrome { rail, tabs, tab_clip, tab_max, find, log, reply: reply_r, jump }
}

fn place_tabs(rail: bool, clip: [f32; 4], t: f32, g: f32) -> (Vec<(u8, [f32; 4])>, f32) {
    let mut tabs = Vec::with_capacity(N);
    if rail {
        let mut y = clip[1];
        for i in 0..N {
            tabs.push((i as u8, [clip[0], y, clip[2], t]));
            y += t + g;
        }
        let max = (y - g - (clip[1] + clip[3])).max(0.0);
        return (tabs, max);
    }
    let nat: Vec<f32> = LABELS.iter().map(|s| (8.0 + s.chars().count() as f32 * 8.0).max(t)).collect();
    let gaps = g * (N.saturating_sub(1) as f32);
    let need: f32 = nat.iter().sum::<f32>() + gaps;
    if need <= clip[2] + 0.4 {
        let extra = (clip[2] - need).max(0.0) / N as f32;
        let mut x = clip[0];
        for (i, w) in nat.iter().enumerate() {
            let w = w + extra;
            tabs.push((i as u8, [x, clip[1], w, clip[3].min(t)]));
            x += w + g;
        }
        (tabs, 0.0)
    } else {
        let mut x = clip[0];
        for (i, w) in nat.iter().enumerate() {
            tabs.push((i as u8, [x, clip[1], *w, clip[3].min(t)]));
            x += w + g;
        }
        let max = (x - g - (clip[0] + clip[2])).max(0.0);
        (tabs, max)
    }
}

pub fn visible_tabs(chrome: &Chrome, scroll: f32) -> Vec<(u8, [f32; 4])> {
    let s = scroll.clamp(0.0, chrome.tab_max);
    chrome
        .tabs
        .iter()
        .filter_map(|(id, r)| {
            let rect = if chrome.rail {
                [r[0], r[1] - s, r[2], r[3]]
            } else {
                [r[0] - s, r[1], r[2], r[3]]
            };
            inside(rect, chrome.tab_clip).then_some((*id, rect))
        })
        .collect()
}

fn inside(r: [f32; 4], clip: [f32; 4]) -> bool {
    r[2] > 1.0
        && r[3] > 1.0
        && r[1] >= clip[1] - 0.4
        && r[1] + r[3] <= clip[1] + clip[3] + 0.4
        && r[0] >= clip[0] - 0.4
        && r[0] + r[2] <= clip[0] + clip[2] + 0.4
}

/// The keyboard band under the log while Find is open. Same height the wiki search uses.
pub fn find_keys(body: [f32; 4], target: f32) -> [f32; 4] {
    let h = thor_logic::search_keyboard_h(body[3], target);
    [body[0], body[1] + body[3] - h, body[2], h]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure_chars(s: &str) -> f32 {
        s.chars().count() as f32 * 8.0
    }

    fn sample_modes() -> Vec<(u16, u8)> {
        vec![
            (1, SAY),
            (9, SAY),
            (2, SHOUT),
            (10, SHOUT),
            (3, SHOUT),
            (11, SHOUT),
            (5, PARTY),
            (13, PARTY),
            (0xd2, PARTY),
            (6, LS1),
            (14, LS1),
            (0xd5, LS2),
            (0xd6, LS2),
            (4, TELL),
            (12, TELL),
            (7, EMOTE),
            (15, EMOTE),
            (0x79, SYSTEM),
            (0xc8, SYSTEM),
            (combat::BATTLE | 50, BATTLE),
            (combat::BATTLE_MODE, BATTLE),
        ]
    }

    #[test]
    fn lines_land_on_the_channel_and_battle_stays_off_all() {
        for (mode, tab) in sample_modes() {
            assert!(shows(tab, mode, false), "mode {mode:#x} on {tab}");
            assert!(shows(ALL, mode, false) == (tab != BATTLE), "all {mode:#x}");
            for other in 1..N as u8 {
                if other == tab {
                    continue;
                }
                assert!(!shows(other, mode, false), "mode {mode:#x} leaked onto {other}");
            }
        }
        assert!(shows(ALL, combat::NO_MODE, false));
        assert!(!shows(SYSTEM, combat::NO_MODE, false));
        assert!(shows(ALL, 0xd4, false) && !shows(SAY, 0xd4, false), "unity stays on All");
        assert!(shows(ALL, combat::BATTLE | 80, true));
    }

    #[test]
    fn reply_sets_the_channel_and_the_tell_name() {
        assert_eq!(reply_of(9, Some("A"), "A : hi"), Some(Reply::Say));
        assert_eq!(reply_of(11, None, "A[Zone]: hi"), Some(Reply::Yell));
        assert_eq!(reply_of(5, None, "(A) hi"), Some(Reply::Party));
        assert_eq!(reply_of(6, None, "[1]<A> hi"), Some(Reply::Ls));
        assert_eq!(reply_of(0xd6, None, "[2]<A> hi"), Some(Reply::Ls2));
        assert_eq!(reply_of(7, Some("A"), "A waves."), Some(Reply::Say));
        assert_eq!(reply_of(12, Some("Raven"), "Raven>> hi"), Some(Reply::Tell("Raven".into())));
        assert_eq!(reply_of(4, None, ">>Raven : hi"), Some(Reply::Tell("Raven".into())));
        assert_eq!(reply_of(12, None, "[GM]Raven>> hi"), Some(Reply::Tell("Raven".into())));
        assert!(reply_of(0x79, None, "system").is_none());
        assert!(reply_of(combat::BATTLE | 50, None, "hits").is_none());
        let tell = Reply::Tell("Raven".into());
        assert_eq!(keyboard_channel(&tell), 5);
        assert_eq!(keyboard_prefix(&tell), "/tell Raven ");
        assert_eq!(keyboard_channel(&Reply::Party), 1);
        assert_eq!(keyboard_prefix(&Reply::Ls), "/linkshell ");
        assert_eq!(keyboard_prefix(&Reply::Ls2), "/linkshell2 ");
        assert_eq!(keyboard_prefix(&Reply::Yell), "/yell ");
    }

    #[test]
    fn unread_counts_since_the_tab_was_viewed() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        log.push_mode("A : one".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        log.push_mode("A : two".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        log.push_battle("hits".into(), [0x80; 4], 50);
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        let modes = log.modes().to_vec();
        let (start, len) = (log.start(), log.len());
        let b = board.badges(&modes, start, len);
        assert_eq!(b[ALL as usize], 0, "All is on screen");
        assert_eq!(b[SAY as usize], 0, "All showed the says");
        assert_eq!(b[TELL as usize], 0);
        assert_eq!(b[BATTLE as usize], 1, "battle is not on All");
        board.set_tab(BATTLE);
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        let b = board.badges(log.modes(), log.start(), log.len());
        assert_eq!(b[BATTLE as usize], 0);
        log.push_mode("(A) go".into(), [0x80; 4], false, 13, false, Some(("A".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        let b = board.badges(log.modes(), log.start(), log.len());
        assert_eq!(b[PARTY as usize], 1);
        assert_eq!(b[ALL as usize], 1);
        assert_eq!(b[BATTLE as usize], 0);
        assert_eq!(board.len(), 1, "the battle tab is one battle line");
    }

    #[test]
    fn follow_stays_at_the_bottom_until_scrolled() {
        let mut f = Follow::bottom();
        note_append(&mut f, 4);
        assert!(f.follow && f.fresh == 0 && f.back == 0);
        scroll_rows(&mut f, -3, 20, 5);
        assert!(!f.follow && f.back == 3 && f.fresh == 0);
        note_append(&mut f, 2);
        assert_eq!(f.fresh, 2);
        assert_eq!(f.back, 3, "scrolled view does not chase the new rows");
        assert_eq!(first_row(&f, 22, 5), 22 - 5 - 3);
        scroll_rows(&mut f, 100, 22, 5);
        assert!(f.follow && f.fresh == 0 && f.back == 0);
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..12 {
            log.push_mode(format!("say {i}"), [0x80; 4], false, 9, false, None);
        }
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        assert!(board.follow.follow);
        assert!(board.step_line(-1));
        assert!(!board.follow.follow);
        let fresh_at = board.len();
        log.push_mode("say later".into(), [0x80; 4], false, 9, false, None);
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        assert_eq!(board.follow.fresh, (board.len() - fresh_at) as u32);
        board.jump();
        assert!(board.follow.follow && board.follow.fresh == 0);
        board.page(-1);
        assert!(!board.follow.follow);
        board.page(1);
        assert!(board.follow.follow);
    }

    #[test]
    fn wrap_grows_on_the_narrow_panels() {
        let long = "The quick brown tarutaru jumps over the lazy golem and keeps talking until this line wraps.";
        let sizes = [[1240u32, 1080], [1080, 1240], [1920, 1080], [1080, 1920], [800, 480], [720, 720]];
        let mut narrowest = f32::MAX;
        let mut widest = 0.0f32;
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes {
                let layout = thor_logic::screen_layout(px, density);
                let chrome = chat_layout(&layout, layout.body, false, false);
                let width = (chrome.log[2] - 8.0).max(1.0);
                let mut measure = measure_chars;
                let rows = wrap_text(long, width, &mut measure);
                assert!(rows.len() >= 2, "{px:?} d={density} w={width} {:?}", rows);
                assert_eq!(wrap_text("Hi", width, &mut measure).len(), 1);
                let one = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
                let broken = wrap_text(one, 8.0 * 4.0, &mut measure);
                assert!(broken.len() >= 6, "{broken:?}");
                assert!(broken.iter().all(|r| r.chars().count() <= 4), "{broken:?}");
                narrowest = narrowest.min(width);
                widest = widest.max(width);
                assert!(chrome.find[3] + 0.6 >= layout.target, "find {px:?}");
                for (_, r) in &chrome.tabs {
                    assert!(r[2] + 0.6 >= layout.target && r[3] + 0.6 >= layout.target, "tab {r:?} {px:?}");
                }
                let mut seen = [false; N];
                let mut s = 0.0;
                loop {
                    for (id, _) in visible_tabs(&chrome, s) {
                        seen[id as usize] = true;
                    }
                    if s >= chrome.tab_max {
                        break;
                    }
                    s = (s + layout.target).min(chrome.tab_max);
                }
                assert!(seen.iter().all(|on| *on), "tabs reachable {px:?} d={density} rail {}", chrome.rail);
            }
        }
        let wide = thor_logic::screen_layout([1920, 1080], 2.0);
        let tall = thor_logic::screen_layout([1080, 1920], 2.0);
        assert!(chat_layout(&wide, wide.body, false, false).rail);
        assert!(!chat_layout(&tall, tall.body, false, false).rail);
        assert!(widest > narrowest + 8.0, "wide {widest} narrow {narrowest}");
        let mut measure = measure_chars;
        let wide_rows = wrap_text(long, widest, &mut measure).len();
        let narrow_rows = wrap_text(long, narrowest, &mut measure).len();
        assert!(narrow_rows >= wide_rows, "narrow {narrow_rows} wide {wide_rows}");
    }

    #[test]
    fn drag_and_new_lines_keep_the_place() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..8 {
            log.push_mode(format!("line {i} is long enough to sit on its own row"), [0x80; 4], false, 1, false, None);
        }
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        let at = board.follow.back;
        board.drag(LINE * 2.0 + 1.0);
        assert!(board.follow.back >= at + 2);
        assert!(!board.follow.follow);
        let back = board.follow.back;
        log.push_mode("newer".into(), [0x80; 4], false, 1, false, None);
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        assert_eq!(board.follow.back, back);
        assert!(board.follow.fresh >= 1);
        board.query = "newer".into();
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        assert!(board.follow.follow);
        assert_eq!(board.len(), 1);
    }
}
