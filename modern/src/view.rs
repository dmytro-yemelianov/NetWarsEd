//! Mapping from original logical pixels to their intended display proportions.
//!
//! DOS circle rasterization uses horizontal radii approximately 4/3 of the
//! vertical radius. A logical pixel must therefore be displayed at 3/4 of its
//! height in width for those circles to remain round.
use crate::properties::{DISPLAY_WIDTH, LOGICAL_HEIGHT, LOGICAL_WIDTH};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl ViewRect {
    pub fn fit(width: f32, height: f32) -> Self {
        let width = width.max(1.0);
        let height = height.max(1.0);
        let scale = (width / DISPLAY_WIDTH).min(height / LOGICAL_HEIGHT);
        let view_width = (DISPLAY_WIDTH * scale).min(width);
        let view_height = (LOGICAL_HEIGHT * scale).min(height);
        Self {
            x: (width - view_width) * 0.5,
            y: (height - view_height) * 0.5,
            width: view_width,
            height: view_height,
        }
    }

    pub fn contains(self, point: (f32, f32)) -> bool {
        point.0 >= self.x
            && point.0 < self.x + self.width
            && point.1 >= self.y
            && point.1 < self.y + self.height
    }

    pub fn logical(self, point: (f32, f32)) -> (f32, f32) {
        let (x, y) = self.logical_unclamped(point);
        (x.clamp(0.0, LOGICAL_WIDTH), y.clamp(0.0, LOGICAL_HEIGHT))
    }

    /// Like `logical`, but points in the bars keep their position outside the view.
    pub fn logical_unclamped(self, point: (f32, f32)) -> (f32, f32) {
        (
            (point.0 - self.x) * LOGICAL_WIDTH / self.width,
            (point.1 - self.y) * LOGICAL_HEIGHT / self.height,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centered_letterbox_and_pointer_mapping_for_varied_windows() {
        for (width, height) in [
            (640.0, 350.0),
            (800.0, 600.0),
            (1920.0, 600.0),
            (500.0, 1000.0),
        ] {
            let rect = ViewRect::fit(width, height);
            assert!((rect.width / rect.height - 480.0 / 350.0).abs() < 0.00001);
            assert!((rect.x * 2.0 + rect.width - width).abs() < 0.001);
            assert!((rect.y * 2.0 + rect.height - height).abs() < 0.001);
            let center = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
            assert!(rect.contains(center));
            let logical = rect.logical(center);
            assert!((logical.0 - 320.0).abs() < 0.001);
            assert!((logical.1 - 175.0).abs() < 0.001);
            assert!(!rect.contains((rect.x - 1.0, center.1)));
        }
    }

    #[test]
    fn original_projectile_circles_are_round_on_screen() {
        let spans = netwars_client::spatial::classic_projectile_spans(0, 0, 0, 80, 0);
        let left = spans.iter().map(|row| row.0).min().unwrap();
        let right = spans.iter().map(|row| row.1).max().unwrap();
        let top = spans.iter().map(|row| row.2).min().unwrap();
        let bottom = spans.iter().map(|row| row.2).max().unwrap();
        let rect = ViewRect::fit(1200.0, 800.0);
        let displayed_width = f32::from(right - left + 1) * rect.width / 640.0;
        let displayed_height = f32::from(bottom - top + 1) * rect.height / 350.0;
        assert!((displayed_width / displayed_height - 1.0).abs() < 0.02);
    }
}
