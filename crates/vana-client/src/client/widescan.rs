//! Wide Scan results and tracking: the session store at +0x2d694 (FUN_100f9360 .. FUN_100f94d0), zeroed with the
//! session on every map server connect, so a zone change loses both.

use std::collections::BTreeMap;

/// s2c 0x0F4 TRACKING_LIST: one result (record +0..+0x18).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub index: u16,
    pub level: u8,
    /// 0 a PC (blue), 1 an NPC (green), 2 a monster (red).
    pub kind: u8,
    /// Offset from the player's world x / z at the scan.
    pub dx: i16,
    pub dz: i16,
    pub name: String,
}

/// The tracking block (+0x3ae98): state, position, ActIndex, level.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Track {
    pub state: u32,
    pub pos: [f32; 3],
    pub index: u16,
    pub level: u8,
}

#[derive(Debug, Default)]
pub struct Scan {
    pub entries: BTreeMap<u16, Entry>,
    /// Changes with `entries` (never repeats, so the lists built from them can key on it); 0 while empty.
    pub generation: u64,
    /// The last s2c 0x0F6 state (+0x3aeac): 1 list start, 2 list end.
    pub list_state: u32,
    pub track: Track,
    /// The help bar's busy strip (bit 0x80) while a scan is pending.
    pub busy: bool,
    /// Bit 4: c2s 0x0D2 sent, cleared by any s2c 0x0A0 or the map closing.
    pub party_busy: bool,
    /// The sub-key of the map that last sent c2s 0x0D2 (+0x1c798, never cleared): s2c 0x0A0 is ignored until then,
    /// and tested and placed by it whatever map is open.
    pub party_key: Option<u8>,
    /// Where we stood (world x, z) when the list was asked for: the results' offsets are from there.
    pub origin: (f32, f32),
    /// When c2s 0x0F5 went, until the server confirms (it answers nothing when it refuses: out of range).
    pub asked: Option<std::time::Instant>,
    /// Ours (the companion's age-out): when `entries` last changed, set with `generation`.
    pub changed: Option<std::time::Instant>,
    /// Ours (the companion's map): the listed monsters' server ids seen in the entity list since this scan began
    /// (live, dead or hidden). Their scan spots are not drawn again until a new scan; cleared by `start`.
    pub seen: std::collections::HashSet<u32>,
    /// Ours: the companion's auto scan asked for this list (no window, no busy strip); its end does not reach the
    /// map's scanlist. Cleared by `start`, so any other scan is not silent.
    pub silent: bool,
    /// Ours: a silent scan asked for a new list but nothing came back yet, so the last list (entries, `seen`, its
    /// origin, generation and arrival) stays shown; holds the new list's origin until its first entry or list state.
    pub held: Option<(f32, f32)>,
}

fn next_generation() -> u64 {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Scan {
    /// FUN_100f9360: the packet to send. While the server's last list is still open, c2s 0x0F6 (tracking end);
    /// otherwise the store is cleared (results, tracking, list state) and c2s 0x0F4 asks for a new list.
    pub fn start(&mut self) -> u16 {
        // Any start not marked silent afterwards is the player's: their list end must reach the map.
        self.silent = false;
        if self.list_state == 1 {
            self.stop();
            return 0x0F6;
        }
        (self.entries, self.track, self.list_state) = (BTreeMap::new(), Track::default(), 0);
        self.seen.clear();
        (self.silent, self.held) = (false, None);
        self.generation = next_generation();
        self.changed = Some(std::time::Instant::now());
        0x0F4
    }

    /// `start` from where we stand: the origin moves only when a new list is asked for (c2s 0x0F4); 0x0F6 keeps the
    /// last list, placed from where it was asked (ours: the companion's scan dots read it).
    pub fn start_at(&mut self, origin: (f32, f32)) -> u16 {
        let id = self.start();
        if id == 0x0F4 {
            self.origin = origin;
        }
        id
    }

    /// Ours (the companion's auto scan): as `start` with c2s 0x0F4, but the last list stays until the server's
    /// first answer to this one (an entry or a list state), so a scan it never answers (Mog House) loses nothing.
    /// `origin` is where we stand now, taken when the answer comes. 0x0F6 (a list still open) is `start` unchanged.
    pub fn start_held(&mut self, origin: (f32, f32)) -> u16 {
        let old = (std::mem::take(&mut self.entries), std::mem::take(&mut self.seen), self.generation, self.changed);
        let id = self.start();
        if id == 0x0F4 {
            (self.entries, self.seen, self.generation, self.changed) = old;
            self.held = Some(origin);
        }
        id
    }

    /// The first answer to a held scan: the last list goes now, and the new one is placed from its own origin.
    fn drop_held(&mut self) {
        if let Some(origin) = self.held.take() {
            self.entries.clear();
            self.seen.clear();
            self.origin = origin;
            self.generation = next_generation();
            self.changed = Some(std::time::Instant::now());
        }
    }

    /// FUN_100f93c0 (c2s 0x0F5): the block zeroed with the index set.
    pub fn track(&mut self, index: u16) {
        log::debug!("tracking: asked for {index:#x}");
        self.track = Track { index, ..Default::default() };
        self.asked = Some(std::time::Instant::now());
    }

    /// FUN_100f9430 (c2s 0x0F6): the index cleared.
    pub fn stop(&mut self) {
        self.track.index = 0;
    }

    /// FUN_100f94d0: tracking once the server confirmed (state 1 with a level).
    pub fn tracking(&self) -> Option<&Track> {
        (self.track.index != 0 && self.track.level != 0 && self.track.state == 1).then_some(&self.track)
    }

    /// LAB_100f9510: indexes 0x900 and up are dropped.
    pub fn on_entry(&mut self, e: Entry) {
        self.drop_held();
        if e.index < 0x900 {
            self.entries.insert(e.index, e);
            self.generation = next_generation();
            self.changed = Some(std::time::Instant::now());
        }
    }

    /// LAB_100f9560: state 1 for the tracked index updates it; any other state for it, or index 0, clears the block.
    pub fn on_pos(&mut self, index: u16, level: u8, pos: [f32; 3], state: u32) {
        log::debug!("tracking: {index:#x} level {level} state {state} at {pos:?} (ours {:#x})", self.track.index);
        if index != 0 && index == self.track.index && state == 1 {
            (self.track.level, self.track.state, self.track.pos) = (level, state, pos);
            self.asked = None;
        } else if index == 0 || index == self.track.index {
            self.track = Track { state, ..Default::default() };
        }
    }

    /// LAB_100f95e0: true at list end (state 2).
    pub fn on_state(&mut self, s: u32) -> bool {
        self.drop_held();
        self.list_state = s;
        s == 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracking_states() {
        let mut s = Scan::default();
        assert_eq!(s.start(), 0x0F4);
        s.on_state(1);
        // A list still open: the next start ends tracking instead.
        assert_eq!(s.start(), 0x0F6);
        s.on_state(2);
        s.track(0x45);
        assert!(s.tracking().is_none() && s.asked.is_some());
        s.on_pos(0x45, 1, [1.0, 2.0, 3.0], 1);
        assert_eq!(s.tracking().map(|t| t.pos), Some([1.0, 2.0, 3.0]));
        assert!(s.asked.is_none());
        s.on_pos(0x46, 1, [9.0; 3], 1);
        assert!(s.tracking().is_some());
        s.on_pos(0x45, 1, [0.0; 3], 2);
        assert!(s.tracking().is_none());
    }
}
