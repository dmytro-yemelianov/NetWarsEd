//! Modern HUD: reticle, status bar, notices, weapon systems, and modal help overlay.
//!
//! Entirely in `modern/` — does not touch the classic reference renderer.

use crate::properties::{LOGICAL_HEIGHT, LOGICAL_WIDTH};
use netwars_client::draw::{Color, Point2D, RenderBuffer};

/// Render a crosshair reticle at the center of the logical viewport.
/// If `locked` is true, highlights the reticle, renders a target-lock diamond,
/// and draws an explicit guidance prompt for secondary missiles.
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

        // Prominent HUD lock notice directly under the crosshair.
        let prompt = "LOCK ACQUIRED: PRESS RMB / ENTER FOR MISSILE";
        let prompt_w = prompt.len() as f32 * 5.5;
        buffer.add_text(
            prompt,
            Point2D::new(cx - prompt_w / 2.0, cy + 24.0),
            7.0,
            Color::YELLOW,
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
    let bar_w = 90.0;
    let bar_h = 6.0;
    add_rect(buffer, x, y, bar_w, bar_h, Color::DIM_GRAY);
    add_rect(
        buffer,
        x,
        y,
        bar_w * (shield_pct / 100.0),
        bar_h,
        if shield_pct > 25.0 {
            Color::GREEN
        } else {
            Color::RED
        },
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
        Point2D::new(x + 115.0, y - 9.0),
        8.0,
        if missile_ammo > 0 {
            Color::YELLOW
        } else {
            Color::RED
        },
    );

    // Score.
    buffer.add_text(
        format!("SCORE: {score}"),
        Point2D::new(x + 215.0, y - 9.0),
        8.0,
        Color::CYAN,
    );

    // Stage.
    buffer.add_text(
        format!("STAGE: {stage}"),
        Point2D::new(x + 305.0, y - 9.0),
        8.0,
        Color::WHITE,
    );
}

/// Render dedicated weapons and secondary systems status in the lower-right HUD.
pub fn render_weapons_hud(
    buffer: &mut RenderBuffer,
    missile_ammo: i16,
    target_locked: bool,
    salvo_active: bool,
    is_practice: bool,
) {
    let x = 390.0;
    let y = LOGICAL_HEIGHT - 28.0;

    // Background tactical frame
    let h = if is_practice { 25.0 } else { 18.0 };
    add_rect(
        buffer,
        x - 5.0,
        y - 8.0,
        245.0,
        h,
        Color::rgba(0.02, 0.05, 0.1, 0.7),
    );
    add_frame(
        buffer,
        x - 5.0,
        y - 8.0,
        245.0,
        h,
        Color::rgba(0.15, 0.45, 0.65, 0.6),
    );

    // Primary weapon
    buffer.add_text(
        "PRI: LASER [SPACE/LMB]",
        Point2D::new(x, y - 2.0),
        7.0,
        Color::CYAN,
    );

    // Secondary weapon with lock status
    let missile_status = if missile_ammo <= 0 {
        "SEC: MISSILE 0 [EMPTY]"
    } else if target_locked {
        "SEC: MISSILE [LOCKED/RMB]"
    } else {
        "SEC: MISSILE [NO LOCK]"
    };
    let missile_color = if missile_ammo <= 0 {
        Color::RED
    } else if target_locked {
        Color::YELLOW
    } else {
        Color::WHITE
    };
    buffer.add_text(
        missile_status,
        Point2D::new(x + 120.0, y - 2.0),
        7.0,
        missile_color,
    );

    // Practice mode special salvo indicator
    if is_practice {
        let (salvo_text, salvo_color) = if salvo_active {
            ("SPL: 3-WAY SALVO [ARMED: ALT/,]", Color::GREEN)
        } else {
            ("SPL: 3-WAY SALVO [READY: ALT/,]", Color::DIM_GRAY)
        };
        buffer.add_text(salvo_text, Point2D::new(x, y + 8.0), 7.0, salvo_color);
    }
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

/// Render the tactical manual modal dialog overlay.
/// Replaces the cramped single-line help with an authentic retro-styled tactical HUD overlay.
pub fn render_help_modal(buffer: &mut RenderBuffer) {
    let x = 60.0;
    let y = 35.0;
    let w = 520.0;
    let h = 275.0;

    // Translucent dark tactical background
    add_rect(buffer, x, y, w, h, Color::rgba(0.02, 0.05, 0.10, 0.94));

    // High-tech sci-fi double border
    add_frame(buffer, x, y, w, h, Color::CYAN);
    add_frame(
        buffer,
        x + 3.0,
        y + 3.0,
        w - 6.0,
        h - 6.0,
        Color::rgba(0.15, 0.55, 0.75, 0.5),
    );

    // Corner accent brackets
    let bracket = 8.0;
    add_rect(buffer, x, y, bracket, 2.0, Color::WHITE);
    add_rect(buffer, x, y, 2.0, bracket, Color::WHITE);
    add_rect(buffer, x + w - bracket, y, bracket, 2.0, Color::WHITE);
    add_rect(buffer, x + w - 2.0, y, 2.0, bracket, Color::WHITE);
    add_rect(buffer, x, y + h - 2.0, bracket, 2.0, Color::WHITE);
    add_rect(buffer, x, y + h - bracket, 2.0, bracket, Color::WHITE);
    add_rect(
        buffer,
        x + w - bracket,
        y + h - 2.0,
        bracket,
        2.0,
        Color::WHITE,
    );
    add_rect(
        buffer,
        x + w - 2.0,
        y + h - bracket,
        2.0,
        bracket,
        Color::WHITE,
    );

    // Header banner
    add_rect(
        buffer,
        x + 4.0,
        y + 4.0,
        w - 8.0,
        24.0,
        Color::rgba(0.06, 0.18, 0.32, 0.95),
    );
    buffer.add_text(
        "NETWARS // TACTICAL FLIGHT MANUAL",
        Point2D::new(x + 130.0, y + 10.0),
        10.0,
        Color::CYAN,
    );
    buffer.add_text(
        "PRESS F1 OR ESC TO RETURN TO COCKPIT",
        Point2D::new(x + 145.0, y + 22.0),
        7.0,
        Color::YELLOW,
    );

    // Section 1: FLIGHT CONTROLS (Left column)
    let c1_x = x + 16.0;
    let mut row_y = y + 42.0;
    buffer.add_text(
        "-- FLIGHT CONTROLS --",
        Point2D::new(c1_x, row_y),
        8.0,
        Color::CYAN,
    );
    row_y += 14.0;
    for (k, d) in [
        ("W / S", "Forward / Decel Thrust"),
        ("ARROWS / AD", "Pitch & Yaw Steering"),
        ("Q / E", "Roll CCW / Roll CW"),
        ("F3", "Toggle Mouse / Keyboard"),
        ("+ / -", "Radar Zoom In / Out"),
    ] {
        buffer.add_text(
            format!("{k:<12} {d}"),
            Point2D::new(c1_x, row_y),
            7.0,
            Color::WHITE,
        );
        row_y += 11.0;
    }

    // Section 2: WEAPONS & COMBAT (Right column)
    let c2_x = x + 265.0;
    let mut row_y2 = y + 42.0;
    buffer.add_text(
        "-- WEAPONS & COMBAT --",
        Point2D::new(c2_x, row_y2),
        8.0,
        Color::YELLOW,
    );
    row_y2 += 14.0;
    for (k, d) in [
        ("SPACE / LMB", "Pulse Lasers (Primary)"),
        ("ENTER / RMB", "Guided Missile (Secondary)"),
        ("LOCK RETICLE", "Required for Missile Guidance"),
        ("ALT / COMMA", "3-Way Salvo (Practice Range)"),
    ] {
        buffer.add_text(
            format!("{k:<12} {d}"),
            Point2D::new(c2_x, row_y2),
            7.0,
            Color::WHITE,
        );
        row_y2 += 11.0;
    }

    // Divider line
    buffer.add_line(
        Point2D::new(x + 10.0, y + 128.0),
        Point2D::new(x + w - 10.0, y + 128.0),
        Color::rgba(0.2, 0.5, 0.7, 0.4),
        1.0,
    );

    // Section 3: TACTICAL SYSTEMS & SHORTCUTS (Lower area)
    let s3_y = y + 140.0;
    buffer.add_text(
        "-- TACTICAL SYSTEMS & AUDIO --",
        Point2D::new(c1_x, s3_y),
        8.0,
        Color::GREEN,
    );
    let mut sys_y = s3_y + 14.0;
    for (k, d) in [
        ("[  /  ]", "Master Audio Volume - / + (10% steps)"),
        ("M", "Mute / Unmute Sound"),
        ("F4", "Tactical Ship Scanner & Hull Generator Viewer"),
        ("F11", "Toggle Fullscreen Mode"),
        ("ESC / F2", "Pause Tactical Simulation"),
        ("R", "Restart Mission / Training Range"),
        ("CMD/SUPER+Q", "Emergency Abort / Quit"),
    ] {
        buffer.add_text(
            format!("{k:<12} {d}"),
            Point2D::new(c1_x, sys_y),
            7.0,
            Color::WHITE,
        );
        sys_y += 11.0;
    }

    // Footer banner
    add_rect(
        buffer,
        x + 4.0,
        y + h - 18.0,
        w - 8.0,
        14.0,
        Color::rgba(0.04, 0.12, 0.22, 0.9),
    );
    buffer.add_text(
        "STATUS: ALL SYSTEMS NOMINAL // CELESTIAL SKYBOX & COMBAT RADAR ONLINE",
        Point2D::new(x + 24.0, y + h - 14.0),
        7.0,
        Color::CYAN,
    );
}

/// Backward compatible alias for render_help_modal.
pub fn render_help(buffer: &mut RenderBuffer) {
    render_help_modal(buffer);
}

/// Draw an outline rectangle frame.
pub fn add_frame(buffer: &mut RenderBuffer, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let tl = Point2D::new(x, y);
    let tr = Point2D::new(x + w, y);
    let br = Point2D::new(x + w, y + h);
    let bl = Point2D::new(x, y + h);
    buffer.add_line(tl, tr, color, 1.0);
    buffer.add_line(tr, br, color, 1.0);
    buffer.add_line(br, bl, color, 1.0);
    buffer.add_line(bl, tl, color, 1.0);
}

/// Draw a filled rectangle as a polygon.
pub fn add_rect(buffer: &mut RenderBuffer, x: f32, y: f32, w: f32, h: f32, color: Color) {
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
    fn weapons_hud_renders_elements() {
        let mut buffer = RenderBuffer::new();
        render_weapons_hud(&mut buffer, 5, true, true, true);
        assert!(!buffer.commands.is_empty());
    }

    #[test]
    fn help_modal_renders_properly() {
        let mut buffer = RenderBuffer::new();
        render_help_modal(&mut buffer);
        assert!(!buffer.commands.is_empty());
        let lines = buffer
            .commands
            .iter()
            .filter(|c| matches!(c, netwars_client::draw::DrawCommand::Line { .. }))
            .count();
        assert!(lines >= 8);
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
