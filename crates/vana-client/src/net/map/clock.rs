//! The game's network clock (the block at DAT_10493fc0 in 30261102_0): seconds and ms that the zone-in sets from the
//! server and the wall clock then advances, slewed toward the time in every 30th datagram's header. A datagram's
//! header carries it (@4 ms, @8 seconds) and c2s 0x015 its ms count (TimeNow @0x18).

use std::time::Instant;

/// FUN_100dbf20 moves the clock toward the server's by at most this many ms per call, and only in a call that comes
/// more than this many ms after the one before it.
const SLEW: i32 = 20;
/// The game's frame (1/30 s): FUN_100dbeb0 advances the clock once in each.
const FRAME_MS: u32 = 33;
/// Timer 6's period (FUN_100fa2d0): the receive gap is measured again this often while no datagram comes.
const GAP_TIMER_MS: u32 = 1000;

#[derive(Clone, Copy)]
pub struct Clock {
    /// What timeGetTime counts from.
    epoch: Instant,
    /// +0x00: timeGetTime at the last advance.
    last: u32,
    /// +0x0c / +0x10: seconds, and ms under 1000.
    secs: u32,
    ms: u32,
    /// +0x14: ms still to add (or take off) to reach the server's clock.
    adjust: i32,
    /// The session's +0x4188 / +0x418c: the clock (as `read`) when the last datagram was handled, and that value as
    /// the last poll saw it.
    rx_last: u32,
    rx_prev: u32,
    /// +0x4190: the clock time between the poll and the receive before the last one (FUN_100fa2d0); half of it is
    /// added to a header's time when the clock is synced.
    gap: u32,
    /// Timer 6 (+0x40 + 6 running, +0x18 + 6 * 4 the ms so far): none while it is not running.
    gap_timer: Option<u32>,
    /// timeGetTime at the last poll and at the last frame advance.
    polled: u32,
    framed: u32,
}

impl Clock {
    /// FUN_10102490, the network setup: the block is cleared (FUN_100dbe50) and the clock set to 0 s 0 ms
    /// (FUN_100dc150(0, 0)), so until the first zone-in it counts the ms since then.
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
            last: 0,
            secs: 0,
            ms: 0,
            adjust: 0,
            rx_last: 0,
            rx_prev: 0,
            gap: 0,
            gap_timer: None,
            polled: 0,
            framed: 0,
        }
    }

    fn tick(&self) -> u32 {
        self.epoch.elapsed().as_millis() as u32
    }

    /// FUN_100dbf20 with timeGetTime = `now`.
    fn advance_to(&mut self, now: u32) {
        // FUN_100dbf00(0xffffffff, last, now)
        let d = if now < self.last { (u32::MAX - self.last).wrapping_add(now) } else { now - self.last } as i32;
        self.last = now;
        if d < 0 {
            return;
        }
        let mut d = d;
        if self.adjust != 0 && d > SLEW {
            let step = if self.adjust < 0 { self.adjust.max(-SLEW).max(-d) } else { self.adjust.min(SLEW).min(d) };
            d += step;
            self.adjust -= step;
        }
        self.ms = self.ms.wrapping_add(d as u32);
        while self.ms > 999 {
            self.secs = self.secs.wrapping_add(1);
            self.ms -= 1000;
        }
    }

    /// FUN_100dc060: ms + seconds * 1000, as it wraps.
    fn read(&self) -> u32 {
        self.secs.wrapping_mul(1000).wrapping_add(self.ms)
    }

    /// FUN_100dc120: the clock advanced, as one ms count (c2s 0x015 TimeNow).
    pub fn time_now(&mut self) -> u32 {
        self.advance_to(self.tick());
        self.read()
    }

    /// FUN_100dc140 then FUN_100dc130, as FUN_100fdd40 fills a header: ms, then seconds, each after an advance.
    pub fn header(&mut self) -> (u32, u32) {
        self.advance_to(self.tick());
        let ms = self.ms;
        self.advance_to(self.tick());
        (ms, self.secs)
    }

    /// FUN_100dc150, at the zone-in (FUN_100fae40: s2c 0x00A u32 @0x38 seconds, @0x34 ms): the clock is the server's,
    /// nothing is left to slew and every timer stops.
    pub fn set(&mut self, secs: u32, ms: u32) {
        self.set_at(secs, ms, self.tick());
    }

    fn set_at(&mut self, secs: u32, ms: u32, now: u32) {
        (self.secs, self.ms, self.adjust, self.last, self.gap_timer) = (secs, ms, 0, now, None);
    }

    /// FUN_100fbe60 -> FUN_100dc1b0, for a datagram whose sequence divides by 30 (FUN_100fa710, 0x100faa00): the ms
    /// between our clock and the header's (@8 seconds, @4 ms), half the receive gap added, is what the next advances
    /// slew away.
    pub fn sync(&mut self, secs: u32, ms: u32) {
        let ms = (self.gap >> 1).wrapping_add(ms);
        self.adjust =
            (secs.wrapping_sub(self.secs) as i32).wrapping_mul(1000).wrapping_add(ms.wrapping_sub(self.ms) as i32);
    }

    /// The ms a sync left to slew (+0x14).
    #[cfg(test)]
    pub fn owed(&self) -> i32 {
        self.adjust
    }

    /// FUN_100fa710's end for a datagram it handled (0x100faa08): the clock advanced, and its time kept (+0x4188).
    pub fn received(&mut self) {
        self.rx_last = self.time_now();
    }

    /// One pass of the network loop, the game's frame: FUN_100dbeb0's advance once a frame's time has gone by, then
    /// FUN_100fa2d0's receive gap once zoned in (session state 3). The gap is the clock time since the receive
    /// before the newest one, taken when a new datagram was handled and, while none comes, each time timer 6 fires.
    pub fn poll(&mut self, zoned: bool) {
        self.poll_at(zoned, self.tick());
    }

    fn poll_at(&mut self, zoned: bool, now: u32) {
        if now.wrapping_sub(self.framed) >= FRAME_MS {
            self.framed = now;
            self.advance_to(now);
        }
        let dt = now.wrapping_sub(self.polled);
        self.polled = now;
        if !zoned {
            return;
        }
        if self.rx_prev != self.rx_last {
            self.gap = self.read().abs_diff(self.rx_prev);
            self.rx_prev = self.rx_last;
        } else if self.gap_timer_due(dt) {
            self.gap = self.read().abs_diff(self.rx_prev);
        }
    }

    /// FUN_100dbfe0(6, 1000): a stopped timer starts and is due at once; a running one adds the frame's ms and is due
    /// (and starts over) at the period.
    fn gap_timer_due(&mut self, dt: u32) -> bool {
        match self.gap_timer {
            Some(t) if t.wrapping_add(dt) < GAP_TIMER_MS => {
                self.gap_timer = Some(t.wrapping_add(dt));
                false
            }
            _ => {
                self.gap_timer = Some(0);
                true
            }
        }
    }
}

impl Default for Clock {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The wall clock moves it, ms carrying into seconds; the ms count wraps as the game's does.
    #[test]
    fn advances_with_the_wall_clock() {
        let mut c = Clock::new();
        c.set_at(1_795_653_514, 92, 5000);
        assert_eq!(c.read(), 357_184_364);
        c.advance_to(7068);
        assert_eq!((c.secs, c.ms), (1_795_653_516, 160));
        // A retail capture's first 0x015 after this zone-in: 80 3b 4a 15.
        assert_eq!(c.read(), 0x154a_3b80);
        // timeGetTime wrapping (FUN_100dbf00 counts one short).
        c.last = u32::MAX - 9;
        c.advance_to(10);
        assert_eq!((c.secs, c.ms), (1_795_653_516, 179));
    }

    /// A sync is slewed away 20 ms at a time, only in advances more than 20 ms apart.
    #[test]
    fn sync_is_slewed() {
        let mut c = Clock::new();
        c.set_at(100, 500, 0);
        c.gap = 400;
        // The header says 100 s 350 ms; half the gap puts the server 50 ms ahead of us.
        c.sync(100, 350);
        assert_eq!(c.adjust, 50);
        c.advance_to(20);
        assert_eq!((c.ms, c.adjust), (520, 50));
        c.advance_to(53);
        assert_eq!((c.ms, c.adjust), (573, 30));
        c.advance_to(86);
        assert_eq!((c.ms, c.adjust), (626, 10));
        c.advance_to(119);
        assert_eq!((c.ms, c.adjust), (669, 0));
        // Behind the header the other way, across a second.
        c.sync(99, 900);
        assert_eq!(c.adjust, -569);
        c.advance_to(152);
        assert_eq!((c.ms, c.adjust), (682, -549));
        // The zone-in drops what is left.
        c.set_at(200, 0, 152);
        assert_eq!((c.secs, c.ms, c.adjust), (200, 0, 0));
    }

    /// The gap: taken at the poll after a new datagram, from the receive before it; with none, when timer 6 fires.
    #[test]
    fn receive_gap() {
        let mut c = Clock::new();
        c.set_at(10, 0, 0);
        c.rx_last = c.read();
        c.poll_at(false, 0);
        assert_eq!(c.gap, 0);
        c.poll_at(true, 33);
        assert_eq!((c.gap, c.rx_prev), (10_033, 10_000));
        // No new datagram: the stopped timer fires on its first test, then once its second is up.
        c.poll_at(true, 66);
        assert_eq!(c.gap, 66);
        c.poll_at(true, 500);
        assert_eq!(c.gap, 66);
        c.poll_at(true, 1070);
        assert_eq!(c.gap, 1070);
        // A datagram at 1400 ms, seen by the poll at 1403.
        c.advance_to(1400);
        c.rx_last = c.read();
        c.poll_at(true, 1403);
        assert_eq!((c.gap, c.rx_prev), (1403, 11_400));
        c.advance_to(1800);
        c.rx_last = c.read();
        c.poll_at(true, 1836);
        assert_eq!(c.gap, 436);
    }
}
