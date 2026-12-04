//! Calm Flashes (ours, an accessibility option; config `calm_flashes`, Off by default = retail): the effects'
//! full-screen flash (update op 0x60, FUN_10014f70: thunder's lightning, some spells and abilities) is capped at
//! CAP and eased, rising over RISE_SECS and falling over FALL_SECS once it has been lower for HOLD_SECS, so it can
//! neither strobe nor whiten the screen.
//! Event flashes (op 0x72) are scripted fades and stay as they are.
//!
//! `tests::no_flashes` drives it with strobing and random flashes and counts WCAG 2.3.1 flashes over dark, middling
//! and bright scenes.

/// The most the flash adds to its brightest channel (0..1, gamma, as the flash quad adds it); the others keep their
/// share of it, so a coloured flash stays its colour.
pub const CAP: f32 = 0.2;
/// Seconds to rise from none to CAP, and to fall from CAP to none.
pub const RISE_SECS: f32 = 0.4;
pub const FALL_SECS: f32 = 1.2;
/// Seconds the flash's last peak is held before it may fall (a strobe is one long flash).
pub const HOLD_SECS: f32 = 0.6;

/// The flash as shown, per channel (B, G, R as the effects give them).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CalmFlash {
    level: [f32; 3],
    /// Each channel's peak being held and how long since it was reached.
    held: [f32; 3],
    age: [f32; 3],
}

impl CalmFlash {
    /// The flash to show this frame for the effects' `add` (bytes), `dt` seconds after the last; `on` the setting.
    /// The flash is scaled as a whole so its brightest channel is at most CAP (it keeps its colour); each channel
    /// holds its peak and eases toward it, the dimmer ones at their share of the rate, so a colour comes in and goes
    /// as one and a change of colour eases too. Off, the flash is retail's; the levels follow it, capped, so turning
    /// the setting on mid-flash starts no brighter than CAP.
    pub fn step(&mut self, add: [u8; 3], dt: f32, on: bool) -> [u8; 3] {
        let dt = dt.clamp(0.0, 0.5);
        let top = f32::from(add.iter().copied().max().unwrap_or(0)) / 255.0;
        let scale = if top > CAP { CAP / top } else { 1.0 };
        let want = add.map(|a| f32::from(a) / 255.0 * scale);
        if !on {
            (self.level, self.held, self.age) = (want, want, [0.0; 3]);
            return add;
        }
        for k in 0..3 {
            self.age[k] += dt;
            if want[k] >= self.held[k] || self.age[k] > HOLD_SECS {
                (self.held[k], self.age[k]) = (want[k], 0.0);
            }
        }
        // A channel's share of the rate: rising, by its peak against the brightest peak; falling, by its level against
        // the brightest level, so the channels arrive and fade out together.
        let peak = self.held.iter().copied().fold(0.0f32, f32::max).max(1e-3);
        let top_level = self.level.iter().copied().fold(0.0f32, f32::max).max(1e-3);
        for k in 0..3 {
            let (l, t) = (&mut self.level[k], self.held[k]);
            *l = if t > *l {
                (*l + dt * (t / peak).clamp(0.05, 1.0) * CAP / RISE_SECS).min(t)
            } else {
                (*l - dt * (*l / top_level).clamp(0.05, 1.0) * CAP / FALL_SECS).max(t)
            };
        }
        self.level.map(|l| (l * 255.0).round() as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::scenefx::test_util::{changes, luminance};

    /// Off, the flash is retail's; on, it never goes over CAP, eases, and keeps its colour; turned on mid-flash it
    /// starts no brighter than CAP.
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
        let cap = (CAP * 255.0).round() as u8;
        assert_eq!(c2.step([255; 3], 1.0 / 60.0, true), [cap; 3]);
        // A red flash (B, G, R) stays red, dimmed.
        let mut red = CalmFlash::default();
        for _ in 0..120 {
            red.step([20, 60, 255], 1.0 / 60.0, true);
        }
        let r = red.step([20, 60, 255], 1.0 / 60.0, true);
        assert_eq!(r[2], cap);
        assert!(r[0] < r[1] && r[1] < r[2] / 3, "{r:?}");
        // It fades out in its colour.
        let mut fade = red;
        for f in 0..((HOLD_SECS + FALL_SECS) * 60.0) as usize {
            let c = fade.step([0; 3], 1.0 / 60.0, true);
            if c[2] > 20 {
                assert!(c[1] > 0 && c[1] < c[2] / 3, "frame {f}: {c:?}");
            }
        }
        // A faint red flash over a held white glow does not turn it red; blue and red frames alternating do not strobe.
        let mut w = CalmFlash::default();
        for _ in 0..60 {
            w.step([255; 3], 1.0 / 60.0, true);
        }
        let tinted = w.step([0, 0, 8], 1.0 / 60.0, true);
        assert_eq!(tinted, [cap; 3]);
        let mut alt = CalmFlash::default();
        let seen: Vec<[u8; 3]> =
            (0..180).map(|f| alt.step(if f % 2 == 0 { [255, 0, 0] } else { [0, 0, 255] }, 1.0 / 60.0, true)).collect();
        for p in seen[60..].windows(2) {
            assert!(p[0].iter().zip(p[1]).all(|(a, b)| a.abs_diff(b) <= 2), "{p:?}");
        }
        // Turned on mid-flash: never over the cap, and gone within the hold and the fall.
        let on = c.step([255, 128, 0], 1.0 / 60.0, true);
        assert!(on[0] <= cap, "{on:?}");
        let mut last = on;
        for _ in 0..((HOLD_SECS + FALL_SECS) * 60.0) as usize + 2 {
            last = c.step([0; 3], 1.0 / 60.0, true);
        }
        assert_eq!(last, [0; 3]);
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
                // Any second, not only whole ones.
                let most = (0..frames.saturating_sub(fps)).map(|f| changes(&lum[f..=f + fps])).max().unwrap_or(0);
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
