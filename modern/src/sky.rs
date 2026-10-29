//! Procedural sky backdrop: a gradient sky and a deterministic distant starfield.
//!
//! This lives entirely in `modern/` and does not touch the classic reference
//! renderer. It appends draw commands to the `RenderBuffer` behind the scene,
//! so the classic stars still render on top.

use crate::properties::{LOGICAL_HEIGHT, LOGICAL_WIDTH};
use netwars_client::draw::{Color, Point2D, RenderBuffer, Viewport};

/// Horizontal bands in the sky gradient.
const SKY_BANDS: usize = 8;
/// Distant stars in the starfield.
const STAR_COUNT: usize = 160;

/// Zenith color, fading toward the horizon.
const SKY_TOP: Color = Color::rgba(0.02, 0.02, 0.08, 1.0);
/// Horizon color, nearly black.
const SKY_BOTTOM: Color = Color::rgba(0.0, 0.0, 0.0, 1.0);

/// Simple deterministic LCG PRNG so the starfield is identical every run.
struct Rng {
    state: u32,
}

impl Rng {
    fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    fn next(&mut self) -> u32 {
        // Numerical Recipes LCG.
        self.state = self.state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.state
    }

    /// Returns a float in [0, 1).
    fn next_f32(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
}

/// Linearly interpolate between two colors by `t` in [0, 1].
fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

/// Render the procedural sky into the render buffer.
/// `ticks` drives the starfield drift so the sky feels like it is moving.
pub fn render(_viewport: &Viewport, buffer: &mut RenderBuffer, ticks: u64) {
    let width = LOGICAL_WIDTH;
    let height = LOGICAL_HEIGHT;
    let band_height = height / SKY_BANDS as f32;

    // Gradient sky: nearly black at the horizon, slightly lighter toward zenith.
    for i in 0..SKY_BANDS {
        let t = i as f32 / (SKY_BANDS - 1) as f32;
        let color = lerp_color(SKY_BOTTOM, SKY_TOP, t);
        let y = i as f32 * band_height;
        let points = vec![
            Point2D::new(0.0, y),
            Point2D::new(width, y),
            Point2D::new(width, y + band_height),
            Point2D::new(0.0, y + band_height),
        ];
        buffer.add_polygon(points, color);
    }

    // Deterministic distant starfield that drifts over time, concentrated in
    // the upper half. The drift is proportional to ticks so the sky moves.
    let drift_x = (ticks as f32 * 0.35) % width - width * 0.5;
    let mut rng = Rng::new(0xC0FFEE);
    for _ in 0..STAR_COUNT {
        let mut x = rng.next_f32() * width;
        let y = rng.next_f32() * height * 0.75;
        x = (x + drift_x).rem_euclid(width);
        let brightness = 0.35 + rng.next_f32() * 0.65;
        let color = Color::rgba(brightness, brightness, brightness, 1.0);
        let size = if rng.next_f32() < 0.1 { 1.5 } else { 1.0 };
        buffer.add_circle(Point2D::new(x, y), size, color, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use netwars_client::draw::DrawCommand;

    fn collect(buffer: &RenderBuffer) -> Vec<DrawCommand> {
        buffer.commands.clone()
    }

    #[test]
    fn sky_renders_gradient_bands_and_stars() {
        let viewport = Viewport::new(LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let mut buffer = RenderBuffer::new();
        render(&viewport, &mut buffer, 0);
        let commands = collect(&buffer);

        let bands = commands.iter().filter(|c| matches!(c, DrawCommand::Polygon { .. })).count();
        assert_eq!(bands, SKY_BANDS);

        let stars = commands
            .iter()
            .filter(|c| matches!(c, DrawCommand::Circle { filled: true, .. }))
            .count();
        assert_eq!(stars, STAR_COUNT);

        // All commands must be inside the logical viewport.
        for command in &commands {
            match command {
                DrawCommand::Polygon { points, .. } => {
                    for p in points {
                        assert!(p.x >= 0.0 && p.x <= LOGICAL_WIDTH, "point out of bounds: {p:?}");
                        assert!(p.y >= 0.0 && p.y <= LOGICAL_HEIGHT, "point out of bounds: {p:?}");
                    }
                }
                DrawCommand::Circle { center, radius, .. } => {
                    assert!(center.x >= 0.0 && center.x <= LOGICAL_WIDTH);
                    assert!(center.y >= 0.0 && center.y <= LOGICAL_HEIGHT);
                    assert!(*radius > 0.0);
                }
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn sky_is_deterministic() {
        let viewport = Viewport::new(LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let mut a = RenderBuffer::new();
        let mut b = RenderBuffer::new();
        render(&viewport, &mut a, 0);
        render(&viewport, &mut b, 0);
        assert_eq!(collect(&a), collect(&b));
    }

    #[test]
    fn sky_stars_drift_over_ticks() {
        let viewport = Viewport::new(LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let mut a = RenderBuffer::new();
        let mut b = RenderBuffer::new();
        render(&viewport, &mut a, 0);
        render(&viewport, &mut b, 100);
        let sa = collect(&a);
        let sb = collect(&b);
        // Same band and star counts, but star positions should shift.
        assert_eq!(sa.len(), sb.len());
        assert_ne!(sa, sb, "starfield should drift as ticks advance");
    }
}
