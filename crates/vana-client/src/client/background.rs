//! Schedule the Android world's network work independently of drawing.

use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct BackgroundSession {
    pub(super) next_poll: Option<Instant>,
    renew_at: Option<Instant>,
}

impl BackgroundSession {
    pub(super) fn poll_due(&mut self, now: Instant, paused: bool, in_world: bool) -> bool {
        if !paused || !in_world {
            self.next_poll = None;
            return false;
        }
        if self.next_poll.is_some_and(|deadline| now < deadline) {
            return false;
        }
        // Half the usual zone send interval. Other events must not postpone this poll.
        self.next_poll = Some(now + Duration::from_millis(200));
        true
    }

    /// Start from the visible world. Renew the service's bounded CPU lock only while the server responds.
    pub(super) fn service_update(&mut self, now: Instant, quiet_ms: Option<u64>) -> Option<bool> {
        if quiet_ms.is_none() {
            self.next_poll = None;
        }
        if !quiet_ms.is_some_and(|ms| ms < 60_000) {
            return self.renew_at.take().map(|_| false);
        }
        if self.renew_at.is_some_and(|deadline| now < deadline) {
            return None;
        }
        self.renew_at = Some(now + Duration::from_secs(20));
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paused_world_drains_without_frames_and_resets_on_return() {
        let mut session = BackgroundSession::default();
        let now = Instant::now();
        assert!(!session.poll_due(now, true, false));
        assert!(!session.poll_due(now, false, true));
        assert!(session.poll_due(now, true, true));
        assert!(!session.poll_due(now + Duration::from_millis(10), true, true));
        let later = now + Duration::from_millis(200);
        assert!(session.poll_due(later, true, true));
        assert!(!session.poll_due(later, false, true));
        assert!(session.poll_due(later, true, true));
        session.service_update(later, None);
        assert!(session.next_poll.is_none());
        assert!(!session.poll_due(later, true, false));
    }

    #[test]
    fn protect_only_live_sessions_and_stop_immediately_on_logout() {
        let mut session = BackgroundSession::default();
        let now = Instant::now();
        assert_eq!(session.service_update(now, None), None);
        assert_eq!(session.service_update(now, Some(0)), Some(true));
        assert_eq!(session.service_update(now, Some(400)), None);
        assert_eq!(session.service_update(now + Duration::from_secs(20), Some(100)), Some(true));
        assert_eq!(session.service_update(now + Duration::from_secs(80), Some(60_000)), Some(false));
        let later = now + Duration::from_secs(81);
        assert_eq!(session.service_update(later, Some(61_000)), None);
        assert_eq!(session.service_update(later, Some(100)), Some(true));
        assert_eq!(session.service_update(later, None), Some(false));
        assert_eq!(session.service_update(later, None), None);
    }
}
