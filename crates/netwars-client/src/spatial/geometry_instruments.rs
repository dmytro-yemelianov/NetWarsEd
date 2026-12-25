//! Redrawn mission instruments for the smooth display, in the original EGA colors.
//! They show the same values as the DOS instruments; the DOS lines stay in
//! `geometry_hud`.
use super::*;

const DIM: u8 = 4;
const TITLE: u8 = 12;
const VALUE: u8 = 10;
const WARNING: u8 = 14;
const LABEL_SIZE: f32 = 7.0;
const SPEED_RANGE: (f32, f32) = (-112.0, 144.0);
/// Both gauges: top and bottom of the scale.
const SCALE: (f32, f32) = (234.0, 334.0);

fn faded(color: u8, alpha: f32) -> Color {
    let color = ega_color(color);
    Color::rgba(color.r, color.g, color.b, alpha)
}

/// Keeps the instruments readable over a bright object.
const BACKING: Color = Color {
    r: 0.05,
    g: 0.0,
    b: 0.0,
    a: 0.7,
};

/// Draws in 640x350 logical pixels.
struct Pen<'a> {
    vp: &'a Viewport,
    buffer: &'a mut RenderBuffer,
}

impl Pen<'_> {
    fn at(&self, (x, y): (f32, f32)) -> Point2D {
        Point2D::new(x * self.vp.width / 640.0, y * self.vp.height / 350.0)
    }

    fn line(&mut self, a: (f32, f32), b: (f32, f32), color: Color) {
        let (a, b) = (self.at(a), self.at(b));
        self.buffer.add_line(a, b, color, self.vp.height / 350.0);
    }

    fn shape(&mut self, points: &[(f32, f32)], color: Color) {
        let points = points.iter().map(|&point| self.at(point)).collect();
        self.buffer.add_polygon(points, color);
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        self.shape(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], color);
    }

    /// Centered on `x`, standing on `y`.
    fn label(&mut self, text: &str, x: f32, y: f32, color: Color) {
        let size = LABEL_SIZE * self.vp.height / 350.0;
        let mut point = self.at((x, y));
        point.x -= text.len() as f32 * size / 2.0;
        self.buffer.add_text(text, point, size, color);
    }

    /// A vertical scale of blocks; `color` gives the color of the lit ones.
    fn gauge(&mut self, title: &str, x: f32, value: &str, color: impl Fn(f32) -> Option<u8>) {
        const BLOCKS: usize = 16;
        const HALF: f32 = 9.0;
        let (top, bottom) = SCALE;
        let step = (bottom - top) / BLOCKS as f32;
        self.rect(x - HALF - 4.0, top, HALF * 2.0 + 8.0, bottom - top, BACKING);
        for block in 0..BLOCKS {
            let y = bottom - (block + 1) as f32 * step;
            let share = (block as f32 + 0.5) / BLOCKS as f32;
            let fill = color(share).map_or(faded(DIM, 0.22), |color| faded(color, 0.9));
            self.rect(x - HALF, y + 1.0, HALF * 2.0, step - 2.0, fill);
        }
        for side in [-1.0, 1.0] {
            let edge = x + side * (HALF + 4.0);
            self.line((edge, top), (edge, bottom), ega_color(DIM));
            for y in [top, bottom] {
                self.line((edge, y), (edge - side * 5.0, y), ega_color(DIM));
            }
        }
        self.label(title, x, top - 5.0, ega_color(TITLE));
        self.label(value, x, bottom + 11.0, ega_color(VALUE));
    }
}

pub(super) fn draw_modern_instruments(
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    state: MissionInstrumentState,
) {
    let mut pen = Pen { vp, buffer };
    let speed = state.throttle as f32;
    let (low, high) = SPEED_RANGE;
    let zero = -low / (high - low);
    let reached = (speed - low) / (high - low);
    let value = match state.throttle {
        0 => "0".to_owned(),
        throttle => format!("{throttle:+}"),
    };
    pen.gauge("SPEED", 32.0, &value, |share| {
        if speed > 0.0 && share > zero && share < reached {
            Some(VALUE)
        } else if speed < 0.0 && share < zero && share > reached {
            Some(WARNING)
        } else {
            None
        }
    });
    let y = SCALE.1 - zero * (SCALE.1 - SCALE.0);
    pen.line((17.0, y), (47.0, y), ega_color(TITLE));

    let shields = f32::from(state.shields) / f32::from(INITIAL_SHIELDS);
    let color = if shields > 0.5 {
        VALUE
    } else if shields > 0.25 {
        WARNING
    } else {
        TITLE
    };
    pen.gauge("SHIELD", 82.0, &state.shields.to_string(), |share| {
        // The last bit of shield still lights the lowest block.
        (share < shields.max(0.04)).then_some(color)
    });
    if !state.wireframe {
        draw_velocity(&mut pen, state.velocity);
    }
    // The charge bars of collected thrust and fire power keep their original lines.
    for [x1, y1, x2, y2, color] in
        mission_instrument_lines_mode(0, 0, Axis3::default(), state.gun, state.boost, true)
    {
        if x1 >= 160 {
            draw_hud_line(x1, y1, x2, y2, ega_color(color as u8), vp, buffer, true);
        }
    }
}

/// Where the ship drifts: a level plane seen from behind, with the ship in the middle.
fn draw_velocity(pen: &mut Pen, velocity: Axis3) {
    const CENTER: (f32, f32) = (88.0, 78.0);
    const REACH: (f32, f32) = (62.0, 46.0);
    let at = |x: f32, z: f32, y: f32| (CENTER.0 + x + z, CENTER.1 + y - z / 2.0);
    let (side, depth) = (34.0, 32.0);
    let corners = [
        at(-side, -depth, 0.0),
        at(side, -depth, 0.0),
        at(side, depth, 0.0),
        at(-side, depth, 0.0),
    ];
    pen.shape(&corners, BACKING);
    pen.shape(&corners, faded(DIM, 0.16));
    for index in 0..4 {
        pen.line(corners[index], corners[(index + 1) % 4], ega_color(DIM));
    }
    for share in [-0.5, 0.0, 0.5] {
        let color = faded(DIM, if share == 0.0 { 1.0 } else { 0.55 });
        pen.line(
            at(share * side, -depth, 0.0),
            at(share * side, depth, 0.0),
            color,
        );
        pen.line(
            at(-side, share * depth, 0.0),
            at(side, share * depth, 0.0),
            color,
        );
    }
    pen.line(at(0.0, 0.0, -44.0), at(0.0, 0.0, 44.0), ega_color(DIM));
    for y in [-44.0, -22.0, 22.0, 44.0] {
        let (x, y) = at(0.0, 0.0, y);
        pen.line((x - 3.0, y), (x + 3.0, y), ega_color(DIM));
    }
    // The ship points along the plane, away from the viewer.
    let nose = [at(0.0, 9.0, 0.0), at(5.0, -5.0, 0.0), at(-5.0, -5.0, 0.0)];
    pen.shape(&nose, ega_color(TITLE));

    let [x, y, z] = [velocity.x, velocity.y, velocity.z].map(f32::from);
    let speed = (x * x + y * y + z * z).sqrt();
    let tip = at(x / 4.0, z / 4.0, y / 4.0);
    let (dx, dy) = (tip.0 - CENTER.0, tip.1 - CENTER.1);
    let scale = (REACH.0 / dx.abs().max(1.0))
        .min(REACH.1 / dy.abs().max(1.0))
        .min(1.0);
    let [x, y, z] = [x, y, z].map(|v| v / 4.0 * scale);
    let (tip, floor) = (at(x, z, y), at(x, z, 0.0));
    let (dx, dy) = (tip.0 - CENTER.0, tip.1 - CENTER.1);
    let length = dx.hypot(dy);
    if length > 2.0 {
        // The shadow on the plane tells rising from flying forward.
        pen.line(CENTER, floor, faded(VALUE, 0.35));
        pen.line(floor, tip, faded(VALUE, 0.35));
        pen.line(CENTER, tip, ega_color(VALUE));
        let (ux, uy) = (dx / length, dy / length);
        let back = (tip.0 - ux * 7.0, tip.1 - uy * 7.0);
        let head = [
            tip,
            (back.0 - uy * 3.5, back.1 + ux * 3.5),
            (back.0 + uy * 3.5, back.1 - ux * 3.5),
        ];
        pen.shape(&head, ega_color(VALUE));
    }
    pen.label("VELOCITY", CENTER.0, 28.0, ega_color(TITLE));
    pen.label(&format!("{speed:.0}"), CENTER.0, 134.0, ega_color(VALUE));
}

const MAP_CENTER: (f32, f32) = (552.0, 285.0);

/// The plane of the radar map with the ship, its heading and its field of view.
pub(super) fn draw_modern_map(vp: &Viewport, buffer: &mut RenderBuffer) {
    let mut pen = Pen { vp, buffer };
    // The original grid: 80 wide at the near edge, 50 at the far one.
    let at = |x: f32, y: f32| (MAP_CENTER.0 + x, MAP_CENTER.1 + y);
    let half = |y: f32| 50.0 + (y + 28.0) * 0.5;
    let corners = [
        at(-50.0, -28.0),
        at(50.0, -28.0),
        at(80.0, 32.0),
        at(-80.0, 32.0),
    ];
    pen.shape(&corners, BACKING);
    pen.shape(&corners, faded(DIM, 0.16));
    let view = [at(0.0, 0.0), at(-31.0, -28.0), at(31.0, -28.0)];
    pen.shape(&view, faded(TITLE, 0.16));
    for y in [-15.0, 0.0, 16.0] {
        pen.line(at(-half(y), y), at(half(y), y), faded(DIM, 0.6));
    }
    for share in [-0.5, 0.0, 0.5] {
        pen.line(
            at(80.0 * share, 32.0),
            at(50.0 * share, -28.0),
            faded(DIM, 0.6),
        );
    }
    for index in 0..4 {
        pen.line(corners[index], corners[(index + 1) % 4], ega_color(DIM));
    }
    let ship = [at(0.0, -5.0), at(5.0, 3.0), at(-5.0, 3.0)];
    pen.shape(&ship, ega_color(TITLE));
    pen.label("MAP", MAP_CENTER.0, 252.0, ega_color(TITLE));
}

/// An object on the map: its place on the plane, and a stem up or down to its height.
pub(super) fn draw_map_contact(
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    x: i16,
    base: i16,
    y: i16,
    color: u8,
) {
    let mut pen = Pen { vp, buffer };
    let x = 320.0 + f32::from(x);
    let (base, y) = (175.0 + f32::from(base), 175.0 + f32::from(y));
    let mut diamond = |y: f32, w: f32, h: f32, color: Color| {
        pen.shape(&[(x, y - h), (x + w, y), (x, y + h), (x - w, y)], color);
    };
    diamond(base, 4.0, 1.5, faded(color, 0.45));
    diamond(y, 3.6, 2.7, ega_color(color));
    pen.line((x, base), (x, y), faded(color, 0.75));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::DrawCommand;

    fn instruments(throttle: i32, shields: i16, velocity: Axis3) -> RenderBuffer {
        let mut buffer = RenderBuffer::new();
        let state = MissionInstrumentState {
            throttle,
            shields,
            velocity,
            gun: 0,
            boost: 0,
            wireframe: false,
            smooth: true,
        };
        draw_modern_instruments(&Viewport::new(640.0, 350.0), &mut buffer, state);
        buffer
    }

    /// Lit gauge blocks of one color in a range of columns.
    fn blocks(buffer: &RenderBuffer, columns: std::ops::Range<f32>, color: u8) -> usize {
        let lit = |command: &&DrawCommand| {
            matches!(command, DrawCommand::Polygon { points, color: c }
                if points.len() == 4 && columns.contains(&points[0].x) && *c == faded(color, 0.9))
        };
        buffer.commands.iter().filter(lit).count()
    }

    #[test]
    fn gauges_follow_the_speed_and_the_shields() {
        let still = Axis3::default();
        for (throttle, forward, reverse) in [(0, 0, 0), (144, 9, 0), (-112, 0, 7), (72, 4, 0)] {
            let buffer = instruments(throttle, INITIAL_SHIELDS, still);
            let speed = 20.0..30.0;
            assert_eq!(blocks(&buffer, speed.clone(), VALUE), forward, "{throttle}");
            assert_eq!(blocks(&buffer, speed, WARNING), reverse, "{throttle}");
            assert_eq!(blocks(&buffer, 70.0..80.0, VALUE), 16);
        }
        let shield = |shields, color| blocks(&instruments(0, shields, still), 70.0..80.0, color);
        assert_eq!(shield(INITIAL_SHIELDS / 2, WARNING), 8);
        assert_eq!(shield(1, TITLE), 1);
        assert_eq!(shield(0, TITLE), 1);
    }

    #[test]
    fn the_velocity_arrow_stays_in_its_instrument() {
        for value in [0, 40, -300, 32_000, -32_000] {
            for velocity in [
                Axis3 {
                    x: value,
                    y: 0,
                    z: 0,
                },
                Axis3 {
                    x: 0,
                    y: value,
                    z: 0,
                },
                Axis3 {
                    x: 0,
                    y: 0,
                    z: value,
                },
                Axis3 {
                    x: value,
                    y: value,
                    z: value,
                },
            ] {
                for command in instruments(0, 32, velocity).commands {
                    let points = match command {
                        DrawCommand::Line(line) => vec![line.start, line.end],
                        DrawCommand::Polygon { points, .. } => points,
                        _ => continue,
                    };
                    for p in points {
                        assert!((0.0..165.0).contains(&p.x), "{velocity:?} {p:?}");
                        assert!((20.0..350.0).contains(&p.y), "{velocity:?} {p:?}");
                    }
                }
            }
        }
    }
}
