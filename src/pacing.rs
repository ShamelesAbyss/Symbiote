//! Independent wall-clock deadlines for simulation steps and terminal frames.

use std::time::{Duration, Instant};

const FRAME_INTERVAL: Duration = Duration::from_millis(34);
const IDLE_WAIT: Duration = Duration::from_millis(250);

pub(crate) struct Pacer {
    last_step: Instant,
    last_frame: Option<Instant>,
    dirty: bool,
}

impl Pacer {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            last_step: now,
            last_frame: None,
            dirty: true,
        }
    }

    pub(crate) fn invalidate(&mut self) {
        self.dirty = true;
    }

    pub(crate) fn frame_due(&self, now: Instant) -> bool {
        self.dirty && self.frame_wait(now).is_zero()
    }

    pub(crate) fn rendered(&mut self, now: Instant) {
        self.last_frame = Some(now);
        self.dirty = false;
    }

    pub(crate) fn step_due(&self, now: Instant, paused: bool, interval: Duration) -> bool {
        !paused && self.step_wait(now, interval).is_zero()
    }

    pub(crate) fn stepped(&mut self, now: Instant) {
        // Anchor to completion: slow frames or steps never create a backlog.
        self.reset_step_clock(now);
        self.invalidate();
    }

    pub(crate) fn reset_step_clock(&mut self, now: Instant) {
        self.last_step = now;
    }

    pub(crate) fn poll_wait(&self, now: Instant, paused: bool, interval: Duration) -> Duration {
        let mut wait = IDLE_WAIT;
        if !paused {
            wait = wait.min(self.step_wait(now, interval));
        }
        if self.dirty {
            wait = wait.min(self.frame_wait(now));
        }
        wait
    }

    fn step_wait(&self, now: Instant, interval: Duration) -> Duration {
        interval.saturating_sub(now.saturating_duration_since(self.last_step))
    }

    fn frame_wait(&self, now: Instant) -> Duration {
        self.last_frame.map_or(Duration::ZERO, |previous| {
            FRAME_INTERVAL.saturating_sub(now.saturating_duration_since(previous))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paused_clean_view_waits_without_drawing_or_stepping() {
        let start = Instant::now();
        let speed = Duration::from_millis(4);
        let mut pace = Pacer::new(start);
        assert!(pace.frame_due(start));
        pace.rendered(start);
        let later = start + Duration::from_secs(1);
        assert!(!pace.frame_due(later));
        assert!(!pace.step_due(later, true, speed));
        assert_eq!(pace.poll_wait(later, true, speed), IDLE_WAIT);
        pace.invalidate();
        assert!(pace.frame_due(later));
    }

    #[test]
    fn fast_simulation_does_not_force_fast_redraws() {
        let start = Instant::now();
        let speed = Duration::from_millis(4);
        let mut pace = Pacer::new(start);
        pace.rendered(start);
        assert_eq!(pace.poll_wait(start, false, speed), speed);
        assert!(pace.step_due(start + speed, false, speed));
        pace.stepped(start + speed);
        assert!(!pace.frame_due(start + speed));
        assert!(pace.frame_due(start + FRAME_INTERVAL));
    }

    #[test]
    fn slow_iterations_and_pause_transitions_never_queue_catch_up_steps() {
        let start = Instant::now();
        let speed = Duration::from_millis(120);
        let mut pace = Pacer::new(start);
        let delayed = start + Duration::from_secs(5);
        assert!(pace.step_due(delayed, false, speed));
        pace.stepped(delayed);
        assert!(!pace.step_due(delayed, false, speed));
        let resumed = delayed + Duration::from_secs(10);
        pace.reset_step_clock(resumed);
        assert!(!pace.step_due(resumed, false, speed));
        assert!(pace.step_due(resumed + speed, false, speed));
    }

    #[test]
    fn invalidation_during_pause_uses_frame_deadline() {
        let start = Instant::now();
        let mut pace = Pacer::new(start);
        pace.rendered(start);
        pace.invalidate();
        let age = Duration::from_millis(10);
        assert_eq!(
            pace.poll_wait(start + age, true, Duration::from_millis(4)),
            FRAME_INTERVAL - age
        );
    }
}
