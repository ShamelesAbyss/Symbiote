//! Terminal observatory controls, separate from ecological stepping.

pub struct ObserverState {
    x: f32,
    y: f32,
    zoom: f32,
    paused: bool,
    tick_ms: u64,
}

impl ObserverState {
    pub fn new(tick_ms: u64) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
            paused: false,
            tick_ms: tick_ms.clamp(4, 220),
        }
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }

    pub fn tick_ms(&self) -> u64 {
        self.tick_ms
    }

    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        let half = 1.2 / self.zoom;
        (self.x - half, self.x + half, self.y - half, self.y + half)
    }

    pub fn speed_up(&mut self) {
        self.tick_ms = self.tick_ms.saturating_sub(4).max(4);
    }

    pub fn slow_down(&mut self) {
        self.tick_ms = (self.tick_ms + 4).min(220);
    }

    pub fn zoom_in(&mut self) {
        self.zoom = (self.zoom * 1.16).clamp(1.0, 6.0);
        self.clamp_camera();
    }

    pub fn zoom_out(&mut self) {
        self.zoom = (self.zoom / 1.16).clamp(1.0, 6.0);
        self.clamp_camera();
    }

    pub fn pan_left(&mut self) {
        self.x -= self.camera_pan_step();
        self.clamp_camera();
    }

    pub fn pan_right(&mut self) {
        self.x += self.camera_pan_step();
        self.clamp_camera();
    }

    pub fn pan_up(&mut self) {
        self.y -= self.camera_pan_step();
        self.clamp_camera();
    }

    pub fn pan_down(&mut self) {
        self.y += self.camera_pan_step();
        self.clamp_camera();
    }

    pub fn reset_camera(&mut self) {
        self.x = 0.0;
        self.y = 0.0;
        self.zoom = 1.0;
    }

    fn camera_pan_step(&self) -> f32 {
        (0.12 / self.zoom.max(1.0)).clamp(0.018, 0.12)
    }

    fn clamp_camera(&mut self) {
        self.zoom = self.zoom.clamp(1.0, 6.0);

        let half_view = 1.2 / self.zoom;
        let max_center = (1.2 - half_view).max(0.0);

        self.x = self.x.clamp(-max_center, max_center);
        self.y = self.y.clamp(-max_center, max_center);
    }
}

#[cfg(test)]
mod tests {
    use super::ObserverState;

    #[test]
    fn camera_pan_is_bounded_and_reset_restores_full_habitat() {
        let mut view = ObserverState::new(120);
        assert_eq!(view.bounds(), (-1.2, 1.2, -1.2, 1.2));
        for _ in 0..100 {
            view.zoom_in();
            view.pan_right();
            view.pan_up();
        }
        let (left, right, top, bottom) = view.bounds();
        assert!(left >= -1.200_001 && right <= 1.200_001);
        assert!(top >= -1.200_001 && bottom <= 1.200_001);
        assert!(left > 0.0 && bottom < 0.0);
        view.reset_camera();
        assert_eq!(view.bounds(), (-1.2, 1.2, -1.2, 1.2));
    }

    #[test]
    fn pause_and_cadence_controls_preserve_legacy_limits() {
        let mut view = ObserverState::new(120);
        view.toggle_pause();
        assert!(view.paused());
        view.toggle_pause();
        assert!(!view.paused());
        for _ in 0..100 {
            view.speed_up();
        }
        assert_eq!(view.tick_ms(), 4);
        for _ in 0..100 {
            view.slow_down();
        }
        assert_eq!(view.tick_ms(), 220);
    }
}
