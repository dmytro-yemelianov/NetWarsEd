//! Modern HUD: reticle, status bar, notices, and help overlay.
//!
//! Entirely in `modern/` — does not touch the classic reference renderer.

use crate::properties::{LOGICAL_HEIGHT, LOGICAL_WIDTH};
use netwars_client::draw::{Color, Point2D, RenderBuffer};

/// Render a crosshair reticle at the center of the logical viewport.
/// If `locked` is true, highlights the reticle and renders a target-lock diamond.
pub fn render_reticle(buffer: &mut RenderBuffer, locked: bool) {
    let cx = LOGICAL_WIDTH / 2.0;
    let cy = LOGICAL_HEIGHT / 2.0;
    let size = 10.0;
    let color = if locked { Color::GREEN } else { Color::CYAN };
    buffer.add_line(
        Point2D::new(cx - size, cy),
        Point2D::new(cx - 2.0, cy),
        color,
        1.0,
    );
    buffer.add_line(
        Point2D::new(cx + 2.0, cy),
        Point2D::new(cx + size, cy),
        color,
        1.0,
    );
    buffer.add_line(
        Point2D::new(cx, cy - size),
        Point2D::new(cx, cy - 2.0),
        color,
        1.0,
    );
    buffer.add_line(
        Point2D::new(cx, cy + 2.0),
        Point2D::new(cx, cy + size),
        color,
        1.0,
    );
    buffer.add_circle(Point2D::new(cx, cy), 1.5, color, true);

    if locked {
        let d = 16.0;
        let diamond_color = Color::YELLOW;
        buffer.add_line(
            Point2D::new(cx, cy - d),
            Point2D::new(cx + d, cy),
            diamond_color,
            1.0,
        );
        buffer.add_line(
            Point2D::new(cx + d, cy),
            Point2D::new(cx, cy + d),
            diamond_color,
            1.0,
        );
        buffer.add_line(
            Point2D::new(cx, cy + d),
            Point2D::new(cx - d, cy),
            diamond_color,
            1.0,
        );
        buffer.add_line(
            Point2D::new(cx - d, cy),
            Point2D::new(cx, cy - d),
            diamond_color,
            1.0,
        );
    }
}

/// Render a status bar along the bottom of the viewport.
pub fn render_status_bar(
    buffer: &mut RenderBuffer,
    shields: i16,
    missile_ammo: i16,
    score: i32,
    stage: i16,
) {
    let y = LOGICAL_HEIGHT - 18.0;
    let x = 10.0;

    // Shield bar: background + fill.
    let shield_pct = (shields as f32).clamp(0.0, 100.0);
    let bar_w = 100.0;
    let bar_h = 6.0;
    add_rect(buffer, x, y, bar_w, bar_h, Color::DIM_GRAY);
    add_rect(
        buffer,
        x,
        y,
        bar_w * (shield_pct / 100.0),
        bar_h,
        Color::GREEN,
    );
    buffer.add_text(
        format!("SHIELDS {shield_pct:.0}%"),
        Point2D::new(x, y - 9.0),
        8.0,
        Color::WHITE,
    );

    // Missile ammo.
    buffer.add_text(
        format!("MISSILES: {missile_ammo}"),
        Point2D::new(x + 130.0, y - 9.0),
        8.0,
        Color::YELLOW,
    );

    // Score.
    buffer.add_text(
        format!("SCORE: {score}"),
        Point2D::new(x + 230.0, y - 9.0),
        8.0,
        Color::CYAN,
    );

    // Stage.
    buffer.add_text(
        format!("STAGE: {stage}"),
        Point2D::new(x + 320.0, y - 9.0),
        8.0,
        Color::WHITE,
    );
}

/// Render a centered notice message (e.g. "MISSILE LAUNCHED").
pub fn render_notice(buffer: &mut RenderBuffer, notice: Option<&str>) {
    if let Some(text) = notice {
        let cx = LOGICAL_WIDTH / 2.0;
        let cy = LOGICAL_HEIGHT / 3.0;
        let text_w = text.len() as f32 * 6.0;
        buffer.add_text(text, Point2D::new(cx - text_w / 2.0, cy), 12.0, Color::RED);
    }
}

/// Render a centered status banner across the upper HUD area.
pub fn render_banner(buffer: &mut RenderBuffer, text: &str) {
    let cx = LOGICAL_WIDTH / 2.0;
    let cy = 20.0;
    let text_w = text.len() as f32 * 6.0;
    buffer.add_text(text, Point2D::new(cx - text_w / 2.0, cy), 8.0, Color::CYAN);
}

/// Render the help line at the bottom left.
pub fn render_help(buffer: &mut RenderBuffer) {
    let text = "ARROWS/AD or F3: STEER   W/S: THRUST   SPACE/LMB: FIRE   ENTER/RMB: MISSILE   [/]: VOL   M: MUTE   F11: FULLSCREEN   ESC: PAUSE   F1: HELP   Q: QUIT";
    buffer.add_text(
        text,
        Point2D::new(10.0, LOGICAL_HEIGHT - 8.0),
        8.0,
        Color::DIM_GRAY,
    );
}

/// Draw a filled rectangle as a polygon.
fn add_rect(buffer: &mut RenderBuffer, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let a = Point2D::new(x, y);
    let b = Point2D::new(x + w, y);
    let c = Point2D::new(x + w, y + h);
    let d = Point2D::new(x, y + h);
    buffer.add_polygon(vec![a, b, c, d], color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reticle_renders_crosshair_and_dot() {
        let mut buffer = RenderBuffer::new();
        render_reticle(&mut buffer, false);
        let lines = buffer
            .commands
            .iter()
            .filter(|c| matches!(c, netwars_client::draw::DrawCommand::Line { .. }))
            .count();
        let circles = buffer
            .commands
            .iter()
            .filter(|c| {
                matches!(
                    c,
                    netwars_client::draw::DrawCommand::Circle { filled: true, .. }
                )
            })
            .count();
        assert_eq!(lines, 4);
        assert_eq!(circles, 1);
    }

    #[test]
    fn reticle_renders_lock_diamond_when_locked() {
        let mut buffer = RenderBuffer::new();
        render_reticle(&mut buffer, true);
        let lines = buffer
            .commands
            .iter()
            .filter(|c| matches!(c, netwars_client::draw::DrawCommand::Line { .. }))
            .count();
        assert_eq!(lines, 8);
    }

    #[test]
    fn status_bar_renders_all_fields() {
        let mut buffer = RenderBuffer::new();
        render_status_bar(&mut buffer, 75, 4, 12345, 3);
        assert!(!buffer.commands.is_empty());
        // Shield bar rect + 4 text commands.
        let polys = buffer
            .commands
            .iter()
            .filter(|c| matches!(c, netwars_client::draw::DrawCommand::Polygon { .. }))
            .count();
        assert_eq!(polys, 2);
    }

    #[test]
    fn notice_is_hidden_when_none() {
        let mut buffer = RenderBuffer::new();
        render_notice(&mut buffer, None);
        assert!(buffer.commands.is_empty());
    }

    #[test]
    fn notice_renders_when_some() {
        let mut buffer = RenderBuffer::new();
        render_notice(&mut buffer, Some("MISSILE LAUNCHED"));
        assert!(!buffer.commands.is_empty());
    }

    #[test]
    fn banner_renders_centered_text() {
        let mut buffer = RenderBuffer::new();
        render_banner(&mut buffer, "VOLUME: 80%");
        assert!(!buffer.commands.is_empty());
    }
}
