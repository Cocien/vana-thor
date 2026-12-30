//! Touch gestures use actual contact positions, not the mouse position of a previous frame.
//! The drag threshold is sticky: returning to the origin never turns a swipe into a tap.

#[derive(Clone, Copy, Debug)]
pub(super) struct Motion {
    start: (f64, f64),
    last: (f64, f64),
    threshold: f64,
    dragging: bool,
}

impl Motion {
    pub fn new(at: (f64, f64), threshold: f64) -> Self {
        Self { start: at, last: at, threshold, dragging: false }
    }

    /// Signed vertical travel, including the first movement that crosses the threshold.
    pub fn sample(&mut self, at: (f64, f64)) -> f64 {
        let was = self.dragging;
        let (dx, dy) = (at.0 - self.start.0, at.1 - self.start.1);
        self.dragging |= dx.hypot(dy) > self.threshold;
        let from = if was { self.last } else { self.start };
        self.last = at;
        if self.dragging { at.1 - from.1 } else { 0.0 }
    }

    #[cfg(any(target_os = "android", test))]
    pub fn tap(&self) -> bool {
        !self.dragging
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Rows {
    remainder: f64,
}

impl Rows {
    /// Positive finger travel down means scroll toward earlier rows (wheel up).
    pub fn push(&mut self, dy: f64, pitch: f64) -> f32 {
        self.remainder += dy / pitch.max(0.01);
        let whole = self.remainder.trunc();
        self.remainder -= whole;
        whole as f32
    }
}

#[cfg(any(target_os = "android", test))]
#[derive(Clone, Copy, Debug)]
struct Contact {
    id: u64,
    motion: Motion,
}

#[cfg(any(target_os = "android", test))]
#[derive(Default)]
pub(super) struct Pointer {
    contact: Option<Contact>,
    touch: bool,
    tap: bool,
}

#[cfg(any(target_os = "android", test))]
impl Pointer {
    pub fn start(&mut self, id: u64, at: (f64, f64), threshold: f64) -> bool {
        if self.contact.is_some() {
            return false;
        }
        self.contact = Some(Contact { id, motion: Motion::new(at, threshold) });
        self.touch = true;
        self.tap = false;
        true
    }

    pub fn sample(&mut self, id: u64, at: (f64, f64)) -> Option<f64> {
        self.contact.as_mut().filter(|c| c.id == id).map(|c| c.motion.sample(at))
    }

    pub fn finish(&mut self, id: u64, cancelled: bool) -> Option<((f64, f64), bool)> {
        if self.contact.as_ref().is_none_or(|c| c.id != id) {
            return None;
        }
        let c = self.contact.take()?;
        self.tap = !cancelled && c.motion.tap();
        Some((if self.tap { c.motion.start } else { c.motion.last }, self.tap))
    }

    pub fn active(&self) -> bool {
        self.contact.is_some()
    }

    /// Keep a finger stationary for UI purposes until it actually crosses the drag threshold.
    pub fn dragging(&self) -> bool {
        self.contact.is_some_and(|c| !c.motion.tap())
    }

    pub fn current(&self) -> Option<(u64, (f64, f64))> {
        self.contact.map(|c| (c.id, c.motion.last))
    }

    pub fn is_touch(&self) -> bool {
        self.touch
    }

    pub fn tapped(&self) -> bool {
        self.tap
    }

    pub fn mouse(&mut self) {
        if !self.active() {
            self.touch = false;
            self.tap = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_jitter_selects_original_contact() {
        let mut p = Pointer::default();
        assert!(p.start(1, (100.0, 100.0), 6.0));
        assert_eq!(p.sample(1, (101.0, 104.0)), Some(0.0));
        assert!(!p.dragging());
        assert_eq!(p.finish(1, false), Some(((100.0, 100.0), true)));
        assert!(p.tapped());
        p.mouse();
        assert!(!p.is_touch());
    }

    #[test]
    fn swipe_up_is_wheel_down_and_new_contact_has_no_old_delta() {
        let mut p = Pointer::default();
        let mut rows = Rows::default();
        p.start(1, (20.0, 300.0), 6.0);
        assert_eq!(rows.push(p.sample(1, (20.0, 285.0)).unwrap(), 10.0), -1.0);
        assert!(p.dragging());
        assert_eq!(rows.push(p.sample(1, (20.0, 280.0)).unwrap(), 10.0), -1.0);
        assert_eq!(p.finish(1, false), Some(((20.0, 280.0), false)));
        p.start(2, (20.0, 900.0), 6.0);
        assert_eq!(p.sample(2, (20.0, 900.0)), Some(0.0));
        assert_eq!(p.finish(2, false), Some(((20.0, 900.0), true)));
    }

    #[test]
    fn reversal_is_intentional_and_return_to_origin_is_not_click() {
        let mut p = Pointer::default();
        p.start(1, (0.0, 100.0), 6.0);
        let mut rows = Rows::default();
        assert_eq!(rows.push(p.sample(1, (0.0, 60.0)).unwrap(), 20.0), -2.0);
        assert_eq!(rows.push(p.sample(1, (0.0, 100.0)).unwrap(), 20.0), 2.0);
        assert_eq!(p.finish(1, false), Some(((0.0, 100.0), false)));
    }

    #[test]
    fn secondary_contact_and_cancel_cannot_click() {
        let mut p = Pointer::default();
        assert!(p.start(1, (10.0, 20.0), 6.0));
        assert!(!p.start(2, (90.0, 90.0), 6.0));
        assert_eq!(p.sample(2, (10.0, 200.0)), None);
        assert_eq!(p.finish(2, false), None);
        assert_eq!(p.current(), Some((1, (10.0, 20.0))));
        assert_eq!(p.finish(1, true), Some(((10.0, 20.0), false)));
        assert!(!p.active());
        assert!(!p.tapped());
    }
}
