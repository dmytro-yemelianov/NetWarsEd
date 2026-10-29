//! Mission instruments, reticle, and mouse-indicator geometry.
use super::*;

/// Recovered color-mode 250f line calls after the central reticle. The inputs
/// are the displayed controller values, not the post-correction velocity.
#[doc(hidden)]
pub fn mission_instrument_lines(
    throttle: i32,
    shields: i16,
    velocity: Axis3,
    gun: i16,
    boost: i16,
) -> Vec<[i16; 5]> {
    mission_instrument_lines_mode(throttle, shields, velocity, gun, boost, false)
}

pub(super) fn mission_instrument_lines_mode(
    throttle: i32,
    shields: i16,
    velocity: Axis3,
    gun: i16,
    boost: i16,
    wireframe: bool,
) -> Vec<[i16; 5]> {
    let mut lines = Vec::new();
    let mut line = |x1, y1, x2, y2, color| lines.push([x1, y1, x2, y2, color]);
    let (vx, vy) = (-288i16, 118i16);
    let throttle = (throttle as i16) >> 1;
    line(vx - 16, vy - 72, vx - 16, vy + 56, 4);
    line(vx - 16, vy, vx + 16, vy, 4);
    if throttle != 0 {
        let start = if throttle > 0 { vy - 1 } else { vy + 1 };
        let end = vy.wrapping_sub(throttle);
        line(vx + 8, start, vx + 8, end, 10);
        line(vx - 8, start, vx - 8, end, 10);
        line(vx - 8, start, vx + 8, start, 10);
        line(vx - 8, end, vx + 8, end, 10);
    }
    let (sx, sy) = (-240i16, 46i16);
    let health = shields.wrapping_mul(4);
    line(sx - 16, sy, sx - 16, sy + 128, 4);
    line(sx - 16, sy + 128, sx + 16, sy + 128, 4);
    if health > 0 {
        let start = sy + 127;
        let end = (sy + 128).wrapping_sub(health);
        line(sx + 8, start, sx + 8, end, 10);
        line(sx - 8, start, sx - 8, end, 10);
        line(sx - 8, start, sx + 8, start, 10);
        line(sx - 8, end, sx + 8, end, 10);
    }
    if !wireframe {
        let (x, y) = (-232i16, -100i16);
        line(x - 72, y, x + 72, y, 4);
        line(x, y - 64, x, y + 64, 4);
        line(x - 64, y + 32, x + 64, y - 32, 4);
        line(x, y, x + (velocity.x >> 2), y, 10);
        line(x, y, x, y + (velocity.y >> 2), 10);
        let forward = velocity.z >> 3;
        line(x, y, x + forward * 2, y - forward, 10);
    }
    if gun > 0 {
        let mut y = -118i16;
        for threshold in [64, 128, 192] {
            if gun > threshold {
                line(160, y, 288, y, 10);
                y += 1;
            }
        }
        let part = gun & 63;
        line(160, y, 160 + if part == 0 { 128 } else { part * 2 }, y, 10);
    }
    if boost > 0 {
        let mut y = -102i16;
        for threshold in [1024, 2048, 3072] {
            if boost > threshold {
                line(160, y, 288, y, 10);
                y += 1;
            }
        }
        let part = boost & 1023;
        line(160, y, 160 + if part == 0 { 128 } else { part >> 3 }, y, 10);
    }
    lines
}

/// Original V and S instrument glyphs, before line rasterization.
#[doc(hidden)]
pub fn mission_instrument_glyph_lines(models: &ClassicModels) -> Vec<[i16; 5]> {
    [(-314, b'V'), (-266, b'S')]
        .into_iter()
        .flat_map(|(x, character)| classic_vector_glyph_lines(models, x, 46, 4, 1, character))
        .collect()
}

pub(super) struct MissionInstrumentState {
    pub(super) throttle: i32,
    pub(super) shields: i16,
    pub(super) velocity: Axis3,
    pub(super) gun: i16,
    pub(super) boost: i16,
    pub(super) wireframe: bool,
    pub(super) smooth: bool,
}

pub(super) fn draw_mission_instruments(
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    models: Option<&ClassicModels>,
    state: MissionInstrumentState,
) {
    let MissionInstrumentState {
        throttle,
        shields,
        velocity,
        gun,
        boost,
        wireframe,
        smooth,
    } = state;
    let screen = |x: i16, y: i16| {
        Point2D::new(
            vp.width * (0.5 + f32::from(x) / 640.0),
            vp.height * (0.5 + f32::from(y) / 350.0),
        )
    };
    for [x1, y1, x2, y2, color] in
        mission_instrument_lines_mode(throttle, shields, velocity, gun, boost, wireframe)
    {
        draw_hud_line(x1, y1, x2, y2, ega_color(color as u8), vp, buffer, smooth);
    }
    if let Some(models) = models {
        for [x1, y1, x2, y2, color] in mission_instrument_glyph_lines(models) {
            draw_hud_line(x1, y1, x2, y2, ega_color(color as u8), vp, buffer, smooth);
        }
    } else {
        for (text, x, y) in [("V", -314, 46), ("S", -266, 46)] {
            buffer.add_text(
                text.to_owned(),
                screen(x, y),
                12.0 * vp.height / 350.0,
                ega_color(4),
            );
        }
    }
}

#[doc(hidden)]
pub fn mission_reticle_lines(locked: bool) -> Vec<[i16; 5]> {
    const NORMAL: [(i16, i16, i16, i16); 4] = [
        (0, -40, 0, -12),
        (0, 40, 0, 12),
        (48, 0, 16, 0),
        (-48, 0, -16, 0),
    ];
    const LOCKED: [(i16, i16, i16, i16); 12] = [
        (-40, -15, -20, -30),
        (-40, -15, -10, -7),
        (-20, -30, -10, -7),
        (40, -15, 20, -30),
        (40, -15, 10, -7),
        (20, -30, 10, -7),
        (-40, 15, -20, 30),
        (-40, 15, -10, 7),
        (-20, 30, -10, 7),
        (40, 15, 20, 30),
        (40, 15, 10, 7),
        (20, 30, 10, 7),
    ];
    let segments = if locked { &LOCKED[..] } else { &NORMAL[..] };
    let color = if locked { 10 } else { 12 };
    segments
        .iter()
        .map(|&(x1, y1, x2, y2)| [x1, y1, x2, y2, color])
        .collect()
}

#[cfg(test)]
pub(super) fn draw_mission_reticle(vp: &Viewport, buffer: &mut RenderBuffer, locked: bool) {
    draw_mission_reticle_mode(vp, buffer, locked, false);
}

pub(super) fn draw_mission_reticle_mode(
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    locked: bool,
    smooth: bool,
) {
    for [x1, y1, x2, y2, color] in mission_reticle_lines(locked) {
        draw_hud_line(x1, y1, x2, y2, ega_color(color as u8), vp, buffer, smooth);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_hud_line(
    x1: i16,
    y1: i16,
    x2: i16,
    y2: i16,
    color: Color,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    smooth: bool,
) {
    if smooth {
        let point = |x: i16, y: i16| {
            Point2D::new(
                (320.0 + f32::from(x)) * vp.width / 640.0,
                (175.0 + f32::from(y)) * vp.height / 350.0,
            )
        };
        buffer.add_line(point(x1, y1), point(x2, y2), color, vp.height / 350.0);
    } else {
        draw_direct_classic_line(x1, y1, x2, y2, color, vp, buffer);
    }
}

pub(super) fn draw_mission_mouse_indicator(
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    x: i16,
    y: i16,
) {
    let x = x - 320;
    let y = y - 175;
    for [x1, y1, x2, y2] in [
        [x - 32, y - 8, x - 24, y - 16],
        [x + 40, y - 8, x + 32, y - 16],
        [x + 40, y + 16, x + 32, y + 24],
        [x - 32, y + 16, x - 24, y + 24],
    ] {
        draw_direct_classic_line(x1, y1, x2, y2, ega_color(12), vp, buffer);
    }
}
