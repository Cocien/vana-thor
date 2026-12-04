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
    /// Scroll the open channel into its clip on the next paint. A rail drag does not set this.
    snap_tab: bool,
    /// Clip the open channel was last painted in. A drag keeps its offset until this changes.
    seen_clip: bool,
    clip_key: u64,
    /// Timestamp mode baked into the wrapped rows. Turning stamps on or off rebuilds them.
    stamp_key: u64,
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
            snap_tab: false,
            seen_clip: false,
            clip_key: 0,
            stamp_key: 0,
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
        self.snap_tab = true;
        self.offer = false;
    }

    pub fn cycle(&mut self, delta: i32) {
        let n = N as i32;
        let t = (self.tab as i32 + delta).rem_euclid(n) as u8;
        self.set_tab(t);
    }

    pub fn set_visible(&mut self, visible: usize) {
        let before = self.rows_below();
        let was_follow = self.follow.follow;
        self.visible = visible.max(1);
        // The page after sync can shrink (the Reply or "N new" row). Keep the picked line,
        // and scroll it into the new window instead of aiming Reply at whatever is left.
        if self.offer && self.cursor.is_some_and(|c| c < self.rows.len()) {
            self.reveal_row(self.cursor.unwrap());
            // `fresh` was the hidden tail. A shorter log hides more of that tail, and a pin
            // that has just left the bottom has to count the rows now sitting under it.
            if !self.follow.follow && (was_follow || self.follow.fresh as usize == before) {
                self.follow.fresh = u32::try_from(self.rows_below()).unwrap_or(u32::MAX);
            }
            return;
        }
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
        // Reply stays on the log line that was picked. A later append or rebuild must not retarget it.
        let keep = if self.offer && !self.switched && !query_changed {
            self.cursor.and_then(|i| {
                let k = self.rows.get(i)?.k;
                let sub = self.rows[..i].iter().rev().take_while(|r| r.k == k).count();
                Some((k, sub))
            })
        } else {
            None
        };
        let sk = stamp_key(stamps);
        let stamps_changed = self.stamp_key != sk;
        let edit_list = if self.edits != edits
            && !self.switched
            && !query_changed
            && !stamps_changed
            && self.covered_start == start
            && self.width_bits == bits
            && self.query_key == qk
            && len >= self.covered_end
        {
            chat.edited_since(self.edits)
        } else {
            None
        };
        let rebuild = self.switched
            || query_changed
            || stamps_changed
            || self.covered_start != start
            || self.width_bits != bits
            || self.query_key != qk
            || len < self.covered_end
            || (self.edits != edits && edit_list.is_none());
        let end_before = self.covered_end;
        if rebuild {
            self.rows.clear();
            self.covered_end = start;
            self.covered_start = start;
            self.edits = edits;
            self.width_bits = bits;
            self.query_key = qk;
            self.stamp_key = sk;
        } else if self.edits != edits
            && let Some(ks) = &edit_list
        {
            self.rewrap_edited(chat, ks, stamps, width, measure);
            self.edits = edits;
        }
        let at_append = self.rows.len();
        for k in self.covered_end..len {
            self.push_k(chat, k, stamps, width, measure);
        }
        self.covered_end = len;
        let total = self.rows.len();
        // A quiet paint and an in-place rewrap already know how many rows were appended.
        // Walking every wrapped row is the rebuild, where old indexes were thrown away.
        let appended = total.saturating_sub(at_append);
        self.visible = visible.max(1);
        let arrived = arrived_count(rebuild, &self.rows, end_before, appended);
        let placed = self.cursor;
        let was_follow = self.follow.follow;
        if self.switched || query_changed {
            self.follow = Follow::bottom();
            self.cursor = total.checked_sub(1);
            self.offer = false;
            self.switched = false;
        } else if !rebuild {
            note_append(&mut self.follow, arrived);
            clamp_follow(&mut self.follow, total, self.visible);
            if self.follow.follow {
                self.cursor = total.checked_sub(1);
            } else {
                self.clamp_cursor();
            }
        } else if self.follow.follow {
            self.follow = Follow::bottom();
            self.cursor = total.checked_sub(1);
        } else {
            note_append(&mut self.follow, arrived);
            clamp_follow(&mut self.follow, total, self.visible);
            self.clamp_cursor();
        }
        if let Some((k, sub)) = keep {
            // The index still names that log line unless the rows were rebuilt.
            let same = !rebuild && placed.is_some_and(|i| self.rows.get(i).is_some_and(|r| r.k == k));
            if same {
                self.cursor = placed;
                if let Some(c) = self.cursor {
                    self.reveal_row(c);
                }
            } else if let Some(first) = self.rows.iter().position(|r| r.k == k) {
                let n = self.rows[first..].iter().take_while(|r| r.k == k).count();
                if n == 0 {
                    self.offer = false;
                } else {
                    self.cursor = Some(first + sub.min(n - 1));
                    if let Some(c) = self.cursor {
                        self.reveal_row(c);
                    }
                }
            } else {
                self.offer = false;
            }
        }
        // Following stays on until the pinned row would leave. Lines that then sit below the
        // window are what "N new" counts, including when the shorter page did it with no new line.
        if was_follow && !self.follow.follow {
            self.follow.fresh = u32::try_from(self.rows_below()).unwrap_or(u32::MAX);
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
        self.rows.extend(self.rows_for(chat, k, stamps, width, measure));
    }

    /// Replace wrapped rows whose log line was edited in place. Lines not on this tab are skipped,
    /// so a condensed battle line does not remeasure the open channel.
    fn rewrap_edited(
        &mut self,
        chat: &ChatLog,
        ks: &[usize],
        stamps: (u32, bool),
        width: f32,
        measure: &mut dyn FnMut(&str) -> f32,
    ) {
        let mut done = Vec::new();
        for &k in ks {
            if k < self.covered_start || k >= self.covered_end || done.contains(&k) {
                continue;
            }
            done.push(k);
            let built = self.rows_for(chat, k, stamps, width, measure);
            if let Some(start) = self.rows.iter().position(|r| r.k == k) {
                let end = start + self.rows[start..].iter().take_while(|r| r.k == k).count();
                self.splice_rows(start, end, built);
            } else if !built.is_empty() {
                let at = self.rows.iter().position(|r| r.k > k).unwrap_or(self.rows.len());
                self.splice_rows(at, at, built);
            }
        }
    }

    fn splice_rows(&mut self, start: usize, end: usize, fresh: Vec<Row>) {
        let old_n = end - start;
        let new_n = fresh.len();
        self.rows.splice(start..end, fresh);
        let Some(c) = self.cursor else { return };
        if c >= end {
            let delta = new_n as i32 - old_n as i32;
            self.cursor = Some(((c as i32) + delta).max(0) as usize);
        } else if c >= start {
            if new_n == 0 {
                self.cursor = if start > 0 { Some(start - 1) } else { None };
            } else {
                self.cursor = Some(start + (c - start).min(new_n - 1));
            }
        }
    }

    fn rows_for(
        &self,
        chat: &ChatLog,
        k: usize,
        stamps: (u32, bool),
        width: f32,
        measure: &mut dyn FnMut(&str) -> f32,
    ) -> Vec<Row> {
        let Some(((text, colour), (time, is_chat, _))) = chat.timed(k) else { return Vec::new() };
        let colour = *colour;
        let mode = chat.mode(k).unwrap_or(combat::NO_MODE);
        if !shows(self.tab, mode, BATTLE_IN_ALL) {
            return Vec::new();
        }
        let who = chat.who(k).map(|(n, _)| n);
        let stamp = stamp_prefix(stamps.0, stamps.1, time, is_chat);
        let shown = if stamp.is_empty() { text.clone() } else { format!("{stamp}{text}") };
        if !self.query.is_empty() && !contains_ignore(&shown, &self.query) {
            return Vec::new();
        }
        let reply = reply_of(mode, who, text);
        wrap_text(&shown, width, measure)
            .into_iter()
            .map(|piece| Row { k, text: piece, colour, reply: reply.clone() })
            .collect()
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

    /// A new press starts from no leftover part-row.
    pub fn reset_drag(&mut self) {
        self.drag = 0.0;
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

    /// A fling of `dy` (finger direction) has nowhere to go: the oldest row is up, or the log follows the bottom.
    pub fn fling_blocked(&self, dy: f32) -> bool {
        let max_back = self.rows.len().saturating_sub(self.visible.max(1));
        if dy > 0.0 { self.follow.back >= max_back } else { self.follow.back == 0 }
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

    /// Keep the open channel tab inside its clip after the tab changes, or after the rail's clip
    /// changes (Find, or a rotation). A drag on the same clip stays where the finger left it.
    pub fn reveal_tab(&mut self, chrome: &Chrome) {
        let key = clip_key(chrome, self.tab);
        let clip_changed = self.seen_clip && self.clip_key != key;
        if !self.snap_tab && !clip_changed {
            self.clip_key = key;
            self.seen_clip = true;
            return;
        }
        let Some((_, r)) = chrome.tabs.iter().find(|(id, _)| *id == self.tab) else { return };
        self.snap_tab = false;
        self.clip_key = key;
        self.seen_clip = true;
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

    fn rows_below(&self) -> usize {
        let total = self.rows.len();
        if total == 0 {
            return 0;
        }
        let (first, n) = self.window();
        total.saturating_sub(first + n)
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

fn stamp_key(stamps: (u32, bool)) -> u64 {
    (stamps.0 as u64) << 1 | u64::from(stamps.1)
}

fn clip_key(chrome: &Chrome, tab: u8) -> u64 {
    let mut h = u64::from(chrome.rail);
    for x in chrome.tab_clip {
        h = h.wrapping_mul(0x9E37_79B9).wrapping_add(x.to_bits() as u64);
    }
    h = h.wrapping_mul(0x9E37_79B9).wrapping_add(chrome.tab_max.to_bits() as u64);
    if let Some((_, r)) = chrome.tabs.iter().find(|(id, _)| *id == tab) {
        for x in *r {
            h = h.wrapping_mul(0x9E37_79B9).wrapping_add(x.to_bits() as u64);
        }
    }
    h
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

/// Rows that arrived on this paint. A rebuild has to look at log line numbers, because every
/// wrapped row was just created. Anything else only appended past the old end.
fn arrived_count(rebuild: bool, rows: &[Row], end_before: usize, appended: usize) -> usize {
    if rebuild {
        rows.iter().filter(|r| r.k >= end_before).count()
    } else {
        appended
    }
}

fn note_append(s: &mut Follow, added: usize) {
    if added == 0 {
        return;
    }
    if s.follow {
        s.back = 0;
        s.fresh = 0;
    } else {
        // `back` counts rows up from the bottom. New rows have to join it, or the window slides.
        s.fresh = s.fresh.saturating_add(u32::try_from(added).unwrap_or(u32::MAX));
        s.back = s.back.saturating_add(added);
    }
}

fn clamp_follow(s: &mut Follow, total: usize, visible: usize) {
    let max_back = total.saturating_sub(visible.max(1));
    // Only the scroll is clamped. Following comes back when the user scrolls to the bottom (scroll_rows) or
    // jumps, never because a short log has nowhere to scroll: a picked line must stay picked.
    if s.back > max_back {
        s.back = max_back;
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

    #[test]
    fn a_short_log_keeps_the_picked_line_when_a_message_arrives() {
        let mut f = Follow { back: 0, follow: false, fresh: 0 };
        // 4 lines on a 6-row page: back gets clamped, but follow must stay off.
        f.back = 1;
        clamp_follow(&mut f, 4, 6);
        assert_eq!(f.back, 0);
        assert!(!f.follow, "a picked line on a short tab is not snapped back to following");
    }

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
        assert_eq!(f.back, 5, "the rows on screen stay put");
        assert_eq!(first_row(&f, 22, 5), 12);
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
        let (first, _) = board.window();
        let top = board.row(first).map(|r| r.text.clone());
        let back = board.follow.back;
        log.push_mode("newer".into(), [0x80; 4], false, 1, false, None);
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        assert_eq!(board.window().0, first, "the dragged place slid onto the new line");
        assert_eq!(board.row(first).map(|r| r.text.clone()), top);
        assert!(board.follow.back > back, "back {}", board.follow.back);
        assert!(board.follow.fresh >= 1);
        board.query = "newer".into();
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        assert!(board.follow.follow);
        assert_eq!(board.len(), 1);
    }

    #[test]
    fn a_drag_of_the_tab_rail_is_kept_until_the_tab_changes() {
        let layout = thor_logic::screen_layout([1080, 1920], 3.0);
        let chrome = chat_layout(&layout, layout.body, false, false);
        assert!(!chrome.rail, "portrait is a row");
        assert!(chrome.tab_max > 1.0, "tabs overflow {}", chrome.tab_max);
        let mut board = Board::new();
        board.note_rail(chrome.rail, chrome.tab_max);
        board.scroll_rail(-100.0, 0.0);
        let kept = board.tab_scroll;
        assert!(kept > 1.0, "scrolled {kept}");
        board.reveal_tab(&chrome);
        assert!(
            (board.tab_scroll - kept).abs() < 0.01,
            "a paint put the rail back at {}",
            board.tab_scroll
        );
        board.scroll_rail(10_000.0, 0.0);
        let at_start: Vec<u8> = visible_tabs(&chrome, board.tab_scroll).into_iter().map(|(id, _)| id).collect();
        assert!(!at_start.contains(&BATTLE), "battle starts off screen {at_start:?}");
        board.set_tab(BATTLE);
        board.reveal_tab(&chrome);
        let shown: Vec<u8> = visible_tabs(&chrome, board.tab_scroll).into_iter().map(|(id, _)| id).collect();
        assert!(shown.contains(&BATTLE), "opening battle scrolls it in {shown:?}");
    }

    #[test]
    fn an_edit_rewraps_only_the_changed_line() {
        let mut board = Board::new();
        board.set_tab(SAY);
        let mut log = ChatLog::default();
        log.set_fold(true);
        for i in 0..24 {
            log.push_mode(format!("say {i}"), [0x80; 4], false, 9, false, None);
        }
        log.push_battle("The goblin hits you.".into(), [0x80; 4], 50);
        let sync_calls = |board: &mut Board, log: &ChatLog| {
            let calls = std::cell::Cell::new(0u32);
            let mut measure = |s: &str| {
                calls.set(calls.get() + 1);
                s.chars().count() as f32 * 8.0
            };
            board.sync(log, (0, false), 400.0, 6, &mut measure);
            calls.get()
        };
        let full = sync_calls(&mut board, &log);
        assert!(full > 24, "baseline {full}");
        assert_eq!(board.len(), 24, "battle stays off Say");
        log.push_battle("The goblin hits you.".into(), [0x80; 4], 50);
        let folded = sync_calls(&mut board, &log);
        assert_eq!(folded, 0, "a folded battle line remeasured the say tab");
        log.set_text(0, "edited".into());
        let edited = sync_calls(&mut board, &log);
        assert!(edited > 0 && edited * 3 < full, "edited line measured {edited}, full rebuild was {full}");
        assert_eq!(board.len(), 24);
        assert!(board.row(0).is_some_and(|r| r.text.contains("edited")));
    }

    #[test]
    fn fresh_counts_lines_that_arrive_during_a_rebuild() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..10 {
            log.push_mode(format!("say {i}"), [0x80; 4], false, 9, false, None);
        }
        board.sync(&log, (0, false), 200.0, 3, &mut measure);
        board.drag(LINE * 4.0);
        assert!(!board.follow.follow);
        assert_eq!(board.follow.fresh, 0);
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        log.set_text(0, "say 0 edited".into());
        board.sync(&log, (0, false), 200.0, 3, &mut measure);
        assert!(board.follow.fresh >= 1, "an edit hid the new tell, fresh {}", board.follow.fresh);
        assert!((0..board.len()).any(|i| board.row(i).is_some_and(|r| r.text.contains("edited"))));
        let fresh = board.follow.fresh;
        log.push_mode("Raven>> again".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        board.sync(&log, (0, false), 280.0, 3, &mut measure);
        assert!(board.follow.fresh > fresh, "a width change hid the new tell, fresh {}", board.follow.fresh);
        assert!(!board.follow.follow);
    }

    #[test]
    fn a_picked_line_stays_the_reply_target() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        log.push_mode("A : one".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        log.push_mode("A : two".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        let tell = (0..board.len())
            .find(|i| matches!(board.row(*i).and_then(|r| r.reply.clone()), Some(Reply::Tell(_))))
            .unwrap();
        board.cursor = Some(tell);
        board.offer = true;
        log.push_mode("(A) go".into(), [0x80; 4], false, 13, false, Some(("A".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(board.selected().and_then(|r| r.reply.clone()), Some(Reply::Tell("Raven".into())));
        assert!(board.offer);
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        assert_eq!(board.selected().and_then(|r| r.reply.clone()), Some(Reply::Tell("Raven".into())));
        assert!(board.offer);
    }

    #[test]
    fn a_pinned_line_stays_put_when_the_window_shrinks() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..5 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        board.cursor = Some(2);
        board.offer = true;
        board.follow.follow = false;
        log.push_mode("B : new".into(), [0x80; 4], false, 9, false, Some(("B".into(), 0)));
        log.push_mode("B : newer".into(), [0x80; 4], false, 9, false, Some(("B".into(), 0)));
        board.sync(&log, (0, false), 400.0, 3, &mut measure);
        board.set_visible(3);
        assert!(board.row(board.cursor.unwrap()).is_some_and(|r| r.text.contains("A : 2")));
        assert!(board.offer);
        let (first, n) = board.window();
        let c = board.cursor.unwrap();
        assert!(c >= first && c < first + n, "pinned row {c} left the window {first}+{n}");
    }

    #[test]
    fn a_stamp_change_rewrites_every_row() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        log.push_mode("one".into(), [0x80; 4], false, 9, false, None);
        log.push_mode("two".into(), [0x80; 4], false, 9, false, None);
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert!(board.row(0).is_some_and(|r| !r.text.starts_with('[')));
        assert!(board.row(1).is_some_and(|r| r.text.contains("two") && !r.text.starts_with('[')));
        board.sync(&log, (1, false), 400.0, 6, &mut measure);
        assert!(board.row(0).is_some_and(|r| r.text.starts_with('[') && r.text.contains("one")));
        assert!(board.row(1).is_some_and(|r| r.text.starts_with('[') && r.text.contains("two")));
        log.set_text(0, "edited".into());
        board.sync(&log, (1, false), 400.0, 6, &mut measure);
        assert!(board.row(0).is_some_and(|r| r.text.contains("edited") && r.text.starts_with('[')));
        assert!(board.row(1).is_some_and(|r| r.text.starts_with('[') && r.text.contains("two")));
    }

    #[test]
    fn a_clip_change_brings_the_open_tab_back() {
        let row = tabs_along(false, 640.0);
        assert!(row.tab_max > 1.0, "row overflows {}", row.tab_max);
        let mut board = Board::new();
        board.note_rail(row.rail, row.tab_max);
        board.reveal_tab(&row);
        board.scroll_rail(-10_000.0, 0.0);
        let kept = board.tab_scroll;
        assert!(kept > 1.0, "scrolled {kept}");
        board.reveal_tab(&row);
        assert!((board.tab_scroll - kept).abs() < 0.01, "same clip snapped back to {}", board.tab_scroll);
        let hidden: Vec<u8> = visible_tabs(&row, board.tab_scroll).into_iter().map(|(id, _)| id).collect();
        assert!(!hidden.contains(&ALL), "a drag should leave All outside {hidden:?}");
        let rail = tabs_along(true, 120.0);
        assert!(rail.tab_max > kept, "rail must still hide All at the old scroll, max {}", rail.tab_max);
        let before: Vec<u8> = visible_tabs(&rail, board.tab_scroll).into_iter().map(|(id, _)| id).collect();
        assert!(!before.contains(&ALL), "old scroll still hides All on the rail {before:?}");
        board.reveal_tab(&rail);
        let shown: Vec<u8> = visible_tabs(&rail, board.tab_scroll).into_iter().map(|(id, _)| id).collect();
        assert!(shown.contains(&ALL), "a rotation left All outside {shown:?}");
        board.note_rail(rail.rail, rail.tab_max);
        board.scroll_rail(0.0, -40.0);
        let dragged = board.tab_scroll;
        assert!(dragged > 1.0, "the rail drag did not move, scroll {dragged}");
        board.reveal_tab(&rail);
        assert!((board.tab_scroll - dragged).abs() < 0.01, "the new clip must keep a later drag");
    }

    #[test]
    fn a_scrolled_log_keeps_its_rows_when_lines_arrive() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..20 {
            log.push_mode(format!("hist {i}"), [0x80; 4], false, 9, false, None);
        }
        board.sync(&log, (0, false), 400.0, 5, &mut measure);
        board.drag(LINE * 6.0);
        assert!(!board.follow.follow);
        let (first, _) = board.window();
        let top = board.row(first).unwrap().text.clone();
        let back = board.follow.back;
        for i in 0..10 {
            log.push_mode(format!("new {i}"), [0x80; 4], false, 9, false, None);
        }
        board.sync(&log, (0, false), 400.0, 5, &mut measure);
        assert_eq!(board.window().0, first, "the reading place slid toward the new rows");
        assert_eq!(board.row(first).unwrap().text, top);
        assert_eq!(board.follow.back, back + 10);
        assert_eq!(board.follow.fresh, 10);
    }

    #[test]
    fn a_pinned_row_counts_only_the_lines_that_fall_below() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..8 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 4, &mut measure);
        assert!(board.follow.follow);
        let (first, _) = board.window();
        assert_eq!(first, 4);
        board.cursor = Some(first);
        board.offer = true;
        for i in 0..3 {
            log.push_mode(format!("B : {i}"), [0x80; 4], false, 9, false, Some(("B".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 4, &mut measure);
        assert!(board.row(board.cursor.unwrap()).is_some_and(|r| r.text.contains("A : 4")));
        assert!(board.offer);
        let (now, n) = board.window();
        let c = board.cursor.unwrap();
        assert!(c >= now && c < now + n, "pinned row {c} left the window {now}+{n}");
        assert_eq!(board.follow.fresh, 3, "three lines fell below the pinned row");
        assert!(!board.follow.follow);
    }

    #[test]
    fn lines_still_in_the_window_are_not_counted_new() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..10 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(board.window().0, 4);
        board.cursor = Some(6);
        board.offer = true;
        for i in 0..3 {
            log.push_mode(format!("B : {i}"), [0x80; 4], false, 9, false, Some(("B".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert!(board.row(board.cursor.unwrap()).is_some_and(|r| r.text.contains("A : 6")));
        let (now, n) = board.window();
        assert!(board.row(now + n - 1).is_some_and(|r| r.text.contains("B : 1")));
        assert_eq!(board.follow.fresh, 1, "two of the three new lines are still on screen");
    }

    #[test]
    fn a_shorter_page_counts_lines_the_pin_pushes_below() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..12 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 8, &mut measure);
        assert!(board.follow.follow);
        let top = board.window().0;
        board.cursor = Some(top);
        board.offer = true;
        board.set_visible(5);
        assert!(!board.follow.follow, "the shorter page left the pin on the tail");
        assert!(board.row(board.cursor.unwrap()).is_some_and(|r| r.text.contains(&format!("A : {top}"))));
        let (now, n) = board.window();
        let c = board.cursor.unwrap();
        assert!(c >= now && c < now + n, "pin {c} left {now}+{n}");
        let below = board.len() - (now + n);
        assert!(below > 0);
        assert_eq!(board.follow.fresh, below as u32, "fresh {}", board.follow.fresh);

        let mut board = Board::new();
        let mut log = ChatLog::default();
        for i in 0..10 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        board.cursor = Some(board.window().0);
        board.offer = true;
        for i in 0..4 {
            log.push_mode(format!("B : {i}"), [0x80; 4], false, 9, false, Some(("B".into(), 0)));
        }
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(board.follow.fresh, 4, "fresh {}", board.follow.fresh);
        board.set_visible(4);
        let (now, n) = board.window();
        assert_eq!(board.follow.fresh, (board.len() - (now + n)) as u32, "the jump row hid more lines");
        assert!(board.cursor.is_some_and(|c| c >= now && c < now + n));
    }

    #[test]
    fn a_repaint_counts_only_rows_added_past_the_old_end() {
        let rows: Vec<Row> = (0..40)
            .map(|k| Row { k, text: format!("{k}"), colour: [0; 4], reply: None })
            .collect();
        // The old count kept every wrapped row with k >= end_before. On a no-rebuild paint
        // that is the whole log when end_before is still 0, not the one row just appended.
        let end_before = 0;
        assert_eq!(rows.iter().filter(|r| r.k >= end_before).count(), rows.len());
        assert_eq!(arrived_count(false, &rows, end_before, 1), 1);
        assert_eq!(arrived_count(true, &rows, 38, 40), 2);
    }

    #[test]
    fn an_old_line_growing_a_wrap_is_not_a_new_row() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..12 {
            log.push_mode(format!("say {i}"), [0x80; 4], false, 9, false, None);
        }
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        board.drag(LINE * 4.0);
        assert!(!board.follow.follow);
        assert_eq!(board.follow.fresh, 0);
        let before = board.len();
        let top = board.row(board.window().0).unwrap().text.clone();
        log.set_text(0, "say 0 now wraps onto a second row because the panel is narrow".into());
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        assert!(board.len() > before, "the edit did not wrap, len {}", board.len());
        assert_eq!(board.follow.fresh, 0, "a rewrap of an old line counted as new");
        assert_eq!(board.row(board.window().0).unwrap().text, top);
        let mid = board.window().0;
        log.push_mode("say later".into(), [0x80; 4], false, 9, false, None);
        board.sync(&log, (0, false), 80.0, 4, &mut measure);
        assert_eq!(board.follow.fresh, 1, "fresh {}", board.follow.fresh);
        assert_eq!(board.window().0, mid);
        assert_eq!(board.row(mid).unwrap().text, top);
    }

    #[test]
    fn a_quiet_sync_keeps_a_pinned_reply_without_counting_the_log() {
        let mut board = Board::new();
        let mut log = ChatLog::default();
        let mut measure = measure_chars;
        for i in 0..30 {
            log.push_mode(format!("A : {i}"), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        }
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        let tell = board.len() - 1;
        board.cursor = Some(tell);
        board.offer = true;
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert!(board.follow.follow);
        assert_eq!(board.follow.fresh, 0);
        assert_eq!(board.cursor, Some(tell));
        assert_eq!(board.selected().and_then(|r| r.reply.clone()), Some(Reply::Tell("Raven".into())));
        log.push_mode("(A) go".into(), [0x80; 4], false, 13, false, Some(("A".into(), 0)));
        board.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(board.follow.fresh, 0, "the new line is still on screen");
        assert_eq!(board.selected().and_then(|r| r.reply.clone()), Some(Reply::Tell("Raven".into())));
    }

    fn tabs_along(rail: bool, span: f32) -> Chrome {
        let g = 8.0;
        let mut at = 0.0;
        let mut tabs = Vec::new();
        for i in 0..N {
            let rect = if rail { [0.0, at, 80.0, 36.0] } else { [at, 0.0, 72.0, 36.0] };
            tabs.push((i as u8, rect));
            at += if rail { 36.0 + g } else { 72.0 + g };
        }
        let tab_clip = if rail { [0.0, 0.0, 80.0, span] } else { [0.0, 0.0, span, 36.0] };
        let tab_max = (at - g - span).max(0.0);
        Chrome { rail, tabs, tab_clip, tab_max, find: [0.0; 4], log: [0.0; 4], reply: [0.0; 4], jump: [0.0; 4] }
    }
}
