//! Terminal observatory controls, separate from ecological stepping.

use crate::lineage::EntityId;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ObserverPalette {
    #[default]
    Classic,
    Ember,
    Ocean,
    Mono,
}

impl ObserverPalette {
    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Ember => "Ember",
            Self::Ocean => "Ocean",
            Self::Mono => "Mono",
        }
    }
}

pub struct ObserverState {
    x: f32,
    y: f32,
    zoom: f32,
    paused: bool,
    tick_ms: u64,
    braille: bool,
    high_contrast: bool,
    fullscreen: bool,
    minimap: bool,
    inspector: bool,
    palette: ObserverPalette,
    selected: Option<EntityId>,
    tracking: bool,
}

impl ObserverState {
    pub fn new(tick_ms: u64) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
            paused: false,
            tick_ms: tick_ms.clamp(4, 220),
            braille: false,
            high_contrast: false,
            fullscreen: false,
            minimap: false,
            inspector: false,
            palette: ObserverPalette::default(),
            selected: None,
            tracking: false,
        }
    }

    pub fn braille_enabled(&self) -> bool {
        self.braille
    }
    pub fn high_contrast(&self) -> bool {
        self.high_contrast
    }
    pub fn fullscreen_habitat(&self) -> bool {
        self.fullscreen
    }
    pub fn minimap_enabled(&self) -> bool {
        self.minimap
    }
    pub fn inspector_enabled(&self) -> bool {
        self.inspector
    }
    pub fn palette(&self) -> ObserverPalette {
        self.palette
    }
    pub fn selected_entity(&self) -> Option<EntityId> {
        self.selected
    }
    pub fn tracking(&self) -> bool {
        self.tracking
    }

    pub fn toggle_braille(&mut self) {
        self.braille = !self.braille;
    }
    pub fn toggle_high_contrast(&mut self) {
        self.high_contrast = !self.high_contrast;
    }
    pub fn toggle_fullscreen_habitat(&mut self) {
        self.fullscreen = !self.fullscreen;
    }
    pub fn toggle_minimap(&mut self) {
        self.minimap = !self.minimap;
    }
    pub fn toggle_inspector(&mut self) {
        self.inspector = !self.inspector;
    }
    pub fn show_inspector(&mut self) {
        self.inspector = true;
    }

    pub fn cycle_palette(&mut self) {
        self.palette = match self.palette {
            ObserverPalette::Classic => ObserverPalette::Ember,
            ObserverPalette::Ember => ObserverPalette::Ocean,
            ObserverPalette::Ocean => ObserverPalette::Mono,
            ObserverPalette::Mono => ObserverPalette::Classic,
        };
    }

    pub fn select_entity(&mut self, selected: Option<EntityId>) {
        self.selected = selected;
        if selected.is_none() {
            self.tracking = false;
        }
    }

    pub fn toggle_tracking(&mut self) {
        self.tracking = !self.tracking && self.selected.is_some();
        if self.tracking && self.zoom < 1.8 {
            self.zoom = 1.8;
            self.clamp_camera();
        }
    }

    pub fn follow_entity_at(&mut self, x: f32, y: f32) {
        if self.tracking && x.is_finite() && y.is_finite() {
            self.x = x;
            self.y = y;
            self.clamp_camera();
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
        self.tracking = false;
        self.x -= self.camera_pan_step();
        self.clamp_camera();
    }

    pub fn pan_right(&mut self) {
        self.tracking = false;
        self.x += self.camera_pan_step();
        self.clamp_camera();
    }

    pub fn pan_up(&mut self) {
        self.tracking = false;
        self.y -= self.camera_pan_step();
        self.clamp_camera();
    }

    pub fn pan_down(&mut self) {
        self.tracking = false;
        self.y += self.camera_pan_step();
        self.clamp_camera();
    }

    pub fn reset_camera(&mut self) {
        self.tracking = false;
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
