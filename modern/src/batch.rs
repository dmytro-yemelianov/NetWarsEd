//! Batch the classic scene command stream into one reusable GPU vertex array.
use crate::{
    properties::{LOGICAL_HEIGHT, LOGICAL_WIDTH},
    view::ViewRect,
};
use bytemuck::{Pod, Zeroable};
use font8x8::{UnicodeFonts, BASIC_FONTS};
use netwars_client::{
    classic_models::ClassicModels,
    draw::{Color, DrawCommand, Point2D, RenderBuffer, TextStyle},
};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 2],
    pub color: [f32; 4],
}

/// Unit circle sampled at 32 equal angles, counter-clockwise from `(1, 0)`.
///
/// Hard-coded so circle batching needs no run-time `sin`/`cos` at all: the
/// old code issued 64 transcendental calls per circle (32 `cos` + 32 `sin`).
/// Index `i` corresponds to angle `TAU * i / 32`; index `32` wraps to index
/// `0`, matching `TAU * 32 / 32 == TAU`.
#[allow(clippy::excessive_precision, clippy::approx_constant)]
const UNIT_CIRCLE: [Point2D; 32] = [
    Point2D::new(1.0, 0.0),
    Point2D::new(0.98078528, 0.19509032),
    Point2D::new(0.92387953, 0.38268343),
    Point2D::new(0.83146961, 0.55557023),
    Point2D::new(0.70710678, 0.70710678),
    Point2D::new(0.55557023, 0.83146961),
    Point2D::new(0.38268343, 0.92387953),
    Point2D::new(0.19509032, 0.98078528),
    Point2D::new(0.0, 1.0),
    Point2D::new(-0.19509032, 0.98078528),
    Point2D::new(-0.38268343, 0.92387953),
    Point2D::new(-0.55557023, 0.83146961),
    Point2D::new(-0.70710678, 0.70710678),
    Point2D::new(-0.83146961, 0.55557023),
    Point2D::new(-0.92387953, 0.38268343),
    Point2D::new(-0.98078528, 0.19509032),
    Point2D::new(-1.0, 0.0),
    Point2D::new(-0.98078528, -0.19509032),
    Point2D::new(-0.92387953, -0.38268343),
    Point2D::new(-0.83146961, -0.55557023),
    Point2D::new(-0.70710678, -0.70710678),
    Point2D::new(-0.55557023, -0.83146961),
    Point2D::new(-0.38268343, -0.92387953),
    Point2D::new(-0.19509032, -0.98078528),
    Point2D::new(0.0, -1.0),
    Point2D::new(0.19509032, -0.98078528),
    Point2D::new(0.38268343, -0.92387953),
    Point2D::new(0.55557023, -0.83146961),
    Point2D::new(0.70710678, -0.70710678),
    Point2D::new(0.83146961, -0.55557023),
    Point2D::new(0.92387953, -0.38268343),
    Point2D::new(0.98078528, -0.19509032),
];

const CIRCLE_SEGMENTS: usize = 32;

#[derive(Default)]
pub struct Batch {
    pub vertices: Vec<Vertex>,
    /// Vertices that belong to the game view; the rest cover the whole window.
    pub scene: usize,
}

impl Batch {
    pub fn build(&mut self, commands: &RenderBuffer, models: Option<&ClassicModels>) {
        // Cheap upper-bound estimate so the frame-to-frame path rarely
        // reallocates; `clear()` already keeps capacity between frames.
        let mut estimate: usize = 0;
        for command in &commands.commands {
            match command {
                DrawCommand::Line(_) => estimate += 6,
                DrawCommand::Polygon { points, .. } if points.len() >= 3 => {
                    estimate += (points.len() - 2) * 3;
                }
                DrawCommand::Polygon { .. } => {}
                DrawCommand::Circle { filled, .. } => {
                    estimate += if *filled {
                        CIRCLE_SEGMENTS * 3
                    } else {
                        CIRCLE_SEGMENTS * 2
                    };
                }
                DrawCommand::Text { text, .. } => estimate += text.len() * 6,
            }
        }
        self.vertices.clear();
        self.vertices.reserve(estimate);
        self.append(commands, models);
        self.scene = self.vertices.len();
    }

    /// Add commands that may reach into the bars around the game view. They use the
    /// same logical positions, and their vertices are relative to the whole window.
    pub fn build_overlay(&mut self, commands: &RenderBuffer, window: (f32, f32)) {
        let first = self.vertices.len();
        self.append(commands, None);
        let view = ViewRect::fit(window.0, window.1);
        for vertex in &mut self.vertices[first..] {
            let [x, y] = vertex.position;
            vertex.position = [
                (view.x + (x + 1.0) * 0.5 * view.width) / window.0 * 2.0 - 1.0,
                1.0 - (view.y + (1.0 - y) * 0.5 * view.height) / window.1 * 2.0,
            ];
        }
    }

    fn append(&mut self, commands: &RenderBuffer, models: Option<&ClassicModels>) {
        for command in &commands.commands {
            match command {
                DrawCommand::Line(line) => {
                    self.line(line.start, line.end, line.thickness, line.color)
                }
                DrawCommand::Polygon { points, color } => {
                    if points.len() >= 3 {
                        for pair in points[1..].windows(2) {
                            self.triangle(points[0], pair[0], pair[1], *color);
                        }
                    }
                }
                DrawCommand::Circle {
                    center,
                    radius,
                    color,
                    filled,
                } => {
                    for i in 0..CIRCLE_SEGMENTS {
                        let p = Point2D::new(
                            center.x + radius * UNIT_CIRCLE[i].x,
                            center.y + radius * UNIT_CIRCLE[i].y,
                        );
                        let q = Point2D::new(
                            center.x + radius * UNIT_CIRCLE[(i + 1) % CIRCLE_SEGMENTS].x,
                            center.y + radius * UNIT_CIRCLE[(i + 1) % CIRCLE_SEGMENTS].y,
                        );
                        if *filled {
                            self.triangle(*center, p, q, *color);
                        } else {
                            self.line(p, q, 1.0, *color);
                        }
                    }
                }
                DrawCommand::Text {
                    text,
                    pos,
                    size,
                    color,
                    style,
                } => match style {
                    TextStyle::ClassicBitmap {
                        pixel_width,
                        pixel_height,
                    } => {
                        self.text(
                            text,
                            *pos,
                            *pixel_width,
                            *pixel_height,
                            *color,
                            models.map(ClassicModels::bitmap_font),
                        );
                    }
                    TextStyle::Host => {
                        let scale = (*size / 8.0).max(0.5);
                        self.text(
                            text,
                            Point2D::new(pos.x, pos.y - *size),
                            scale,
                            scale,
                            *color,
                            None,
                        );
                    }
                },
            }
        }
    }

    fn vertex(point: Point2D, color: Color) -> Vertex {
        Vertex {
            position: [
                point.x / (LOGICAL_WIDTH / 2.0) - 1.0,
                1.0 - point.y / (LOGICAL_HEIGHT / 2.0),
            ],
            color: [color.r, color.g, color.b, color.a],
        }
    }

    fn triangle(&mut self, a: Point2D, b: Point2D, c: Point2D, color: Color) {
        self.vertices.extend([
            Self::vertex(a, color),
            Self::vertex(b, color),
            Self::vertex(c, color),
        ]);
    }

    fn rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color) {
        let a = Point2D::new(x, y);
        let b = Point2D::new(x + width, y);
        let c = Point2D::new(x + width, y + height);
        let d = Point2D::new(x, y + height);
        self.triangle(a, b, c, color);
        self.triangle(a, c, d, color);
    }

    fn line(&mut self, a: Point2D, b: Point2D, width: f32, color: Color) {
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let length = dx.hypot(dy);
        if length <= f32::EPSILON {
            self.rect(a.x - width * 0.5, a.y - width * 0.5, width, width, color);
            return;
        }
        let x = -dy * width * 0.5 / length;
        let y = dx * width * 0.5 / length;
        let p = Point2D::new(a.x + x, a.y + y);
        let q = Point2D::new(b.x + x, b.y + y);
        let r = Point2D::new(b.x - x, b.y - y);
        let s = Point2D::new(a.x - x, a.y - y);
        self.triangle(p, q, r, color);
        self.triangle(p, r, s, color);
    }

    fn text(
        &mut self,
        text: &str,
        pos: Point2D,
        pixel_width: f32,
        pixel_height: f32,
        color: Color,
        classic: Option<&[u8; 2048]>,
    ) {
        let mut x = 0i32;
        for &character in text.as_bytes() {
            if character == 0 {
                break;
            }
            if character == b'_' && classic.is_some() {
                x -= 8;
            }
            let fallback = if classic.is_none() {
                BASIC_FONTS.get(char::from(character)).unwrap_or([0; 8])
            } else {
                [0; 8]
            };
            for row in 0..8 {
                let mask = if let Some(font) = classic {
                    font[usize::from(character) * 8 + row]
                } else {
                    fallback[row].reverse_bits()
                };
                let mut bit = 0;
                while bit < 8 {
                    if mask & (0x80 >> bit) == 0 {
                        bit += 1;
                        continue;
                    }
                    let first = bit;
                    while bit < 8 && mask & (0x80 >> bit) != 0 {
                        bit += 1;
                    }
                    self.rect(
                        pos.x + (x + first) as f32 * pixel_width,
                        pos.y + row as f32 * pixel_height,
                        (bit - first) as f32 * pixel_width,
                        pixel_height,
                        color,
                    );
                }
            }
            x += 8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use netwars_client::draw::classic_bitmap_pixels;
    use std::collections::BTreeSet;

    #[test]
    fn merged_font_spans_cover_the_same_classic_pixels() {
        let mut font = [0u8; 2048];
        font[b'A' as usize * 8] = 0b1110_1101;
        font[b'_' as usize * 8 + 7] = 0xff;
        let text = "A_A";
        let expected: BTreeSet<_> = classic_bitmap_pixels(&font, text.as_bytes()).collect();
        let mut batch = Batch::default();
        batch.text(
            text,
            Point2D::new(0.0, 0.0),
            1.0,
            1.0,
            Color::WHITE,
            Some(&font),
        );
        let mut actual = BTreeSet::new();
        for quad in batch.vertices.chunks_exact(6) {
            let x1 = ((quad[0].position[0] + 1.0) * 320.0).round() as i32;
            let x2 = ((quad[1].position[0] + 1.0) * 320.0).round() as i32;
            let y = ((1.0 - quad[0].position[1]) * 175.0).round() as i32;
            for x in x1..x2 {
                actual.insert((x, y));
            }
        }
        assert_eq!(actual, expected);
        assert!(batch.vertices.len() / 6 < expected.len());
    }

    #[test]
    fn overlay_reaches_the_bars_and_lines_up_with_the_view() {
        let window = (874.0, 402.0);
        let view = ViewRect::fit(window.0, window.1);
        let mut commands = RenderBuffer::new();
        let edge = -view.x * LOGICAL_WIDTH / view.width;
        commands.add_polygon(
            vec![
                Point2D::new(edge, 0.0),
                Point2D::new(320.0, 175.0),
                Point2D::new(0.0, LOGICAL_HEIGHT),
            ],
            Color::RED,
        );
        let mut batch = Batch::default();
        batch.build(&RenderBuffer::new(), None);
        batch.build_overlay(&commands, window);
        assert_eq!(batch.scene, 0);
        let left = view.x / window.0 * 2.0 - 1.0;
        for (vertex, want) in batch
            .vertices
            .iter()
            .zip([[-1.0, 1.0], [0.0, 0.0], [left, -1.0]])
        {
            assert!((vertex.position[0] - want[0]).abs() < 1e-4);
            assert!((vertex.position[1] - want[1]).abs() < 1e-4);
        }
    }

    #[test]
    fn circle_table_matches_independent_trigonometry() {
        let center = Point2D::new(110.0, 60.0);
        let radius = 44.0;
        let mut commands = RenderBuffer::new();
        commands.add_circle(center, radius, Color::RED, true);
        let mut batch = Batch::default();
        batch.build(&commands, None);

        // Filled circle: one triangle per segment, each [center, P_i, P_{i+1}].
        assert_eq!(batch.vertices.len(), CIRCLE_SEGMENTS * 3);

        let mut actual: Vec<Point2D> = Vec::with_capacity(CIRCLE_SEGMENTS);
        for tri in batch.vertices.chunks_exact(3) {
            let px = (tri[1].position[0] + 1.0) * (LOGICAL_WIDTH / 2.0);
            let py = (1.0 - tri[1].position[1]) * (LOGICAL_HEIGHT / 2.0);
            actual.push(Point2D::new(px, py));
        }
        assert_eq!(actual.len(), CIRCLE_SEGMENTS);

        // Independent reference: plain f32 trig, computed in the test only.
        let expected: Vec<Point2D> = (0..CIRCLE_SEGMENTS)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / CIRCLE_SEGMENTS as f32;
                Point2D::new(center.x + radius * a.cos(), center.y + radius * a.sin())
            })
            .collect();

        for (got, want) in actual.iter().zip(expected.iter()) {
            assert!(
                (got.x - want.x).abs() < 0.5,
                "circle point x mismatch: {got:?} vs {want:?}"
            );
            assert!(
                (got.y - want.y).abs() < 0.5,
                "circle point y mismatch: {got:?} vs {want:?}"
            );
        }
    }

    #[test]
    fn batch_reuses_allocation_and_handles_degenerate_lines() {
        let mut commands = RenderBuffer::new();
        commands.add_line(
            Point2D::new(3.0, 4.0),
            Point2D::new(3.0, 4.0),
            Color::WHITE,
            1.0,
        );
        let mut batch = Batch::default();
        batch.build(&commands, None);
        assert_eq!(batch.vertices.len(), 6);
        let capacity = batch.vertices.capacity();
        batch.build(&commands, None);
        assert_eq!(batch.vertices.capacity(), capacity);
        assert!(batch
            .vertices
            .iter()
            .flat_map(|v| v.position)
            .all(f32::is_finite));
    }
}
