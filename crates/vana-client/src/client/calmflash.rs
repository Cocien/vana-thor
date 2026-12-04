//! Calm Flashes (ours, an accessibility option; config `calm_flashes`, Off by default = retail): the effects'
//! full-screen flash (update op 0x60, FUN_10014f70: thunder's lightning, some spells and abilities) is capped at
//! CAP and eased, rising over RISE_SECS and falling over FALL_SECS once it has been lower for HOLD_SECS, so it can
//! neither strobe nor whiten the screen.
//! Event flashes (op 0x72) are scripted fades and stay as they are.
//!
//! `tests::no_flashes` drives it with strobing and random flashes and counts WCAG 2.3.1 flashes over dark, middling
//! and bright scenes.

/// The most the flash adds to each channel (0..1, gamma, as the flash quad adds it).
pub const CAP: f32 = 0.2;
/// Seconds to rise from none to CAP, and to fall from CAP to none.
pub const RISE_SECS: f32 = 0.4;
pub const FALL_SECS: f32 = 1.2;
/// Seconds the flash's last peak is held before it may fall (a strobe is one long flash).
pub const HOLD_SECS: f32 = 0.6;

/// The flash as shown, per channel (B, G, R as the effects give it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CalmFlash {
    level: [f32; 3],
    /// The peak being held and how long since it was reached.
    held: [f32; 3],
    age: [f32; 3],
}

impl CalmFlash {
    /// The flash to show this frame for the effects' `add` (bytes), `dt` seconds after the last; `on` the setting.
    /// Off, the flash is retail's and the level follows it, so turning the setting on mid-flash starts from it.
    pub fn step(&mut self, add: [u8; 3], dt: f32, on: bool) -> [u8; 3] {
        let dt = dt.clamp(0.0, 0.5);
        for k in 0..3 {
            let want = f32::from(add[k]) / 255.0;
            if !on {
                (self.level[k], self.held[k], self.age[k]) = (want, want, 0.0);
                continue;
            }
            let want = want.min(CAP);
            self.age[k] += dt;
            if want >= self.held[k] || self.age[k] > HOLD_SECS {
                (self.held[k], self.age[k]) = (want, 0.0);
            }
            let (l, t) = (&mut self.level[k], self.held[k]);
            *l = if t > *l { (*l + dt * CAP / RISE_SECS).min(t) } else { (*l - dt * CAP / FALL_SECS).max(t) };
        }
        if on { self.level.map(|l| (l * 255.0).round() as u8) } else { add }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::scenefx::test_util::{changes, luminance};

    /// Off, the flash is retail's; on, it never goes over CAP and eases.
    #[test]
    fn caps_and_eases() {
        let mut c = CalmFlash::default();
        assert_eq!(c.step([255, 128, 0], 1.0 / 60.0, false), [255, 128, 0]);
        let mut c2 = CalmFlash::default();
        let first = c2.step([255; 3], 1.0 / 60.0, true);
        assert!(first[0] > 0 && first[0] < 20, "{first:?}");
        for _ in 0..120 {
            c2.step([255; 3], 1.0 / 60.0, true);
        }
        assert_eq!(c2.step([255; 3], 1.0 / 60.0, true), [(CAP * 255.0).round() as u8; 3]);
        // Turned on mid-flash: from where retail's was, down to the cap over the fall.
        let on = c.step([255, 128, 0], 1.0 / 60.0, true);
        assert!(on[0] > 200 && on[1] <= 128 && on[2] == 0, "{on:?}");
    }

    /// No flashes (photosensitive epilepsy): the effects' flash strobing at 0.5 to 30 Hz (on for half, a quarter or one
    /// frame of each period) and at random, 60 frames a second for 6 seconds, added over dark, middling and bright grey,
    /// counted as WCAG 2.3.1's general flash: at most one a second on average and three in any second. Off (retail)
    /// fails the same count, so the test means something.
    #[test]
    fn no_flashes() {
        let (fps, secs) = (60usize, 6usize);
        let frames = fps * secs;
        let mut seed = 0x9e37_79b9u32;
        let mut rand = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let mut patterns: Vec<Vec<u8>> = Vec::new();
        // Periods of 2 s down to 2 frames (0.5 to 30 Hz).
        for period in [120usize, 60, 30, 20, 15, 12, 10, 8, 6, 4, 3, 2] {
            for on in [period / 2, period / 4, 1] {
                patterns.push((0..frames).map(|f| if f % period < on.max(1) { 255 } else { 0 }).collect());
            }
        }
        for _ in 0..20 {
            patterns.push((0..frames).map(|_| if rand() % 7 == 0 { (rand() & 0xff) as u8 } else { 0 }).collect());
        }
        let count = |p: &[u8], on: bool| {
            let mut c = CalmFlash::default();
            let shown: Vec<f32> =
                p.iter().map(|a| f32::from(c.step([*a; 3], 1.0 / fps as f32, on)[0]) / 255.0).collect();
            let mut worst = (0.0f32, 0u32);
            for grey in [0.15f32, 0.5, 0.85] {
                let lum: Vec<f32> = shown.iter().map(|s| luminance([grey + s; 3])).collect();
                let rate = changes(&lum) as f32 / 2.0 / secs as f32;
                let most =
                    (0..secs).map(|s| changes(&lum[s * fps..((s + 1) * fps + 1).min(frames)])).max().unwrap_or(0);
                worst = (worst.0.max(rate), worst.1.max(most));
            }
            worst
        };
        let mut retail_fails = false;
        for (i, p) in patterns.iter().enumerate() {
            let w = count(p, true);
            assert!(w.0 <= 1.0 && w.1 <= 6, "pattern {i}: {} flashes a second, {} changes in one second", w.0, w.1);
            let r = count(p, false);
            retail_fails |= r.0 > 1.0 || r.1 > 6;
        }
        assert!(retail_fails);
    }
}
