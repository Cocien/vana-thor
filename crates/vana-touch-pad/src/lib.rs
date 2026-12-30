//! Finger lifetimes and analog state for Vana's Android virtual controller.

use std::collections::BTreeMap;
mod overlay;
mod player_marker;
pub use overlay::{
    FieldTouch, Marker, MiniFrame, MiniSettings, Overlay, Phase, Request, Settings, ToolRequest, tools_panel,
};
pub use player_marker::player_marker;

/// Button indices in Vana's XInput layout.
pub const BUTTONS: [&str; 16] =
    ["b", "x", "y", "a", "right", "left", "up", "down", "lb", "lt", "l3", "rb", "rt", "r3", "start", "back"];

#[derive(Clone, Copy, Default)]
pub enum Control {
    #[default]
    Neutral,
    Button {
        index: u8,
        hold: bool,
    },
    Stick {
        right: bool,
        x: f32,
        y: f32,
    },
}

impl Control {
    pub fn button(name: &str, hold: bool) -> Self {
        BUTTONS.iter().position(|&s| s == name).map_or(Self::Neutral, |i| Self::Button { index: i as u8, hold })
    }
}

/// Touch contributions for one poll. Stick vectors are up-positive, before the player's dead zone.
#[derive(Default)]
pub struct Sample {
    pub buttons: u16,
    pub sticks: [[f32; 2]; 2],
    holds: u16,
}

impl Sample {
    pub fn hold(&self, index: u8) -> bool {
        index < 16 && self.holds & (1 << index) != 0
    }

    fn add(&mut self, c: Control) {
        match c {
            Control::Button { index, hold } if index < 16 => {
                self.buttons |= 1 << index;
                if hold {
                    self.holds |= 1 << index;
                }
            }
            Control::Stick { right, x, y } if x.is_finite() && y.is_finite() => {
                let r = x.hypot(y).max(1.0);
                let stick = &mut self.sticks[right as usize];
                if x.hypot(y) > stick[0].hypot(stick[1]) {
                    *stick = [x / r, y / r];
                }
            }
            _ => {}
        }
    }

    /// Keep each physical stick together. A touch on one never zeroes the other.
    pub fn mix(&self, buttons: &mut Vec<u8>, axes: &mut [f32; 6]) {
        for index in 0..16 {
            if self.buttons & (1 << index) != 0 && !buttons.contains(&index) {
                buttons.push(index);
            }
        }
        buttons.sort_unstable();
        for (physical, [x, y]) in axes[..4].chunks_exact_mut(2).zip(self.sticks) {
            if x.hypot(y) > physical[0].hypot(physical[1]) {
                physical.copy_from_slice(&[x, y]);
            }
        }
        for (axis, button) in [(4, 9), (5, 12)] {
            if self.buttons & (1 << button) != 0 {
                axes[axis] = 1.0;
            }
        }
    }
}

/// A move can only update its own claimed contact.
#[derive(Default)]
struct Fingers {
    down: BTreeMap<u64, (Control, bool)>,
    taps: Vec<Control>,
}

impl Fingers {
    pub fn start(&mut self, id: u64, control: Control) {
        self.down.insert(id, (control, false));
    }

    pub fn update(&mut self, id: u64, control: Control) {
        if let Some((value, _)) = self.down.get_mut(&id) {
            *value = control;
        }
    }

    pub fn end(&mut self, id: u64, cancelled: bool) {
        if let Some((c @ Control::Button { .. }, false)) = self.down.remove(&id)
            && !cancelled
        {
            self.taps.push(c);
        }
    }

    pub fn poll(&mut self, sample: &mut Sample) {
        for (control, seen) in self.down.values_mut() {
            sample.add(*control);
            *seen = true;
        }
        for tap in self.taps.drain(..) {
            sample.add(tap);
        }
    }
}

/// Tracks the palette opened by a held finger. Keyboard and physical pad presses stay with Vana.
#[derive(Default)]
pub struct Palettes {
    held: u8,
}

impl Palettes {
    /// The client's action gate and pad filters have already accepted these edges.
    /// Return true to suppress the physical trigger's automatic reopen on a long touch.
    pub fn step(&mut self, sample: &Sample, active: &mut u8, pad: &mut bool, pressed: u8, held: [bool; 2]) -> bool {
        let buttons = [9, 12];
        let touched = buttons.map(|b| sample.buttons & (1 << b) != 0);
        if self.held != 0 && !touched[self.held as usize - 1] {
            if *pad && *active == self.held {
                (*active, *pad) = (0, false);
            }
            self.held = 0;
        }
        if pressed != 0 {
            self.held = 0;
            let i = pressed as usize - 1;
            if i >= 2 || !touched[i] {
                return false;
            }
            let hold = sample.hold(buttons[i]);
            if hold {
                self.held = pressed;
            }
            (*active, *pad) = if !hold && *active == pressed { (0, false) } else { (pressed, true) };
            return true;
        }
        (held[0] && touched[0]) || (held[1] && touched[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lobby_pad_handles_direction_and_confirm_and_releases_on_focus_loss() {
        let mut pad = Overlay::new(Settings::default());
        pad.viewport([800, 400], false);
        assert!(!pad.touch(1, Phase::Down, [400., 200.]));
        assert!(pad.touch(2, Phase::Down, [90., 250.]));
        assert!(pad.touch(3, Phase::Down, [710., 250.]));
        assert_eq!(pad.poll().buttons, (1 << 7) | (1 << 3));
        pad.release();
        assert_eq!(pad.poll().buttons, 0);
    }

    #[test]
    fn macro_trigger_release_only_closes_a_held_touch_palette() {
        let mut p = Palettes::default();
        let mut f = Fingers::default();
        let (mut active, mut pad) = (0, false);
        let mut step = |b: Option<(&str, bool)>, pressed: u8| {
            let mut sample = Sample::default();
            if let Some((name, hold)) = b {
                f.start(1, Control::button(name, hold));
            } else {
                f.end(1, false);
            }
            f.poll(&mut sample);
            let handled = p.step(
                &sample,
                &mut active,
                &mut pad,
                pressed,
                [sample.buttons & (1 << 9) != 0, sample.buttons & (1 << 12) != 0],
            );
            (handled, active)
        };
        assert_eq!(step(Some(("lt", false)), 1), (true, 1));
        assert_eq!(step(None, 0), (false, 1));
        assert_eq!(step(Some(("lt", false)), 1), (true, 0));
        assert_eq!(step(Some(("lt", false)), 0), (true, 0));
        assert_eq!(step(Some(("rt", true)), 2), (true, 2));
        assert_eq!(step(None, 0), (false, 0));
        assert_eq!(step(None, 1), (false, 0)); // Physical pad handled by Vana.
    }

    #[test]
    fn quick_taps_survive_one_frame_but_cancelled_touches_do_not() {
        let mut f = Fingers::default();
        f.start(8, Control::button("lt", true));
        f.start(9, Control::button("a", false));
        f.end(8, false);
        f.end(9, true);
        let mut pad = Sample::default();
        f.poll(&mut pad);
        assert_eq!(pad.buttons, 1 << 9);
        assert!(pad.hold(9));
        let mut next = Sample::default();
        f.poll(&mut next);
        assert_eq!(next.buttons, 0);
    }
}
