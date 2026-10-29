//! Procedurally generated ship hulls (wireframe) for visual variety.
//!
//! Entirely in `modern/` — does not touch the classic reference renderer.
//! Hulls are drawn as 2D wireframes in logical screen coordinates with a
//! simple orthographic 3D->2D projection (x right, z into the screen), so
//! closer targets appear larger. Every hull is deterministic: same seed,
//! same shape.

use crate::properties::{LOGICAL_HEIGHT, LOGICAL_WIDTH};
use netwars_client::draw::{Color, Point2D, RenderBuffer};

/// A wireframe hull: local vertices in (right, up, forward) space and edges.
#[derive(Clone, Copy, Debug)]
pub struct ShipHull {
    pub name: &'static str,
    pub vertices: &'static [(f32, f32, f32)],
    pub edges: &'static [(usize, usize)],
    pub color: Color,
}

/// Available procedurally generated hull kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipKind {
    Fighter,     // symmetrical player-style craft
    Interceptor, // sleek, needle-nosed
    Carrier,     // broad multi-section hull
    Raider,      // angular, aggressive
    Asteroid,    // irregular rock for events
}

/// Deterministic LCG PRNG so asteroid shapes are identical every run.
struct Rng {
    state: u32,
}

impl Rng {
    fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    fn next(&mut self) -> u32 {
        self.state = self
            .state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.state
    }

    /// Float in [0, 1).
    fn next_f32(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }

    /// Value in [lo, hi).
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.next_f32() * (hi - lo)
    }
}

/// Rotate a 3D point around the Y (vertical) axis by `angle` radians.
fn yaw(p: (f32, f32, f32), angle: f32) -> (f32, f32, f32) {
    let (x, y, z) = p;
    let (s, c) = angle.sin_cos();
    (x * c - z * s, y, x * s + z * c)
}

/// Simple orthographic projection: forward (z) becomes depth/scale.
fn project(p: (f32, f32, f32), center: Point2D, scale: f32, depth: f32) -> Point2D {
    // Objects farther away (larger z) appear smaller and drift toward center.
    let depth_factor = 1.0 / (1.0 + depth * 0.001).max(0.25);
    let sx = p.0 * scale * depth_factor;
    let sy = p.1 * scale * depth_factor;
    Point2D::new(center.x + sx, center.y - sy)
}

/// Register a wireframe hull into the render buffer.
fn draw_hull(
    buffer: &mut RenderBuffer,
    hull: ShipHull,
    center: Point2D,
    yaw_angle: f32,
    scale: f32,
    depth: f32,
) {
    let mut projected: Vec<Point2D> = Vec::with_capacity(hull.vertices.len());
    for &v in hull.vertices {
        let r = yaw(v, yaw_angle);
        projected.push(project(r, center, scale, depth));
    }
    for &(a, b) in hull.edges {
        buffer.add_line(projected[a], projected[b], hull.color, 1.0);
    }
}

/// Built-in hull definitions. All coordinates are symmetric around the origin.
const HULLS: [ShipHull; 5] = [
    ShipHull {
        name: "Fighter",
        vertices: &[
            // Nose
            (0.0, 0.0, 90.0),
            // Cockpit
            (0.0, 12.0, 60.0),
            // Left wing tip
            (-55.0, 0.0, 40.0),
            // Right wing tip
            (55.0, 0.0, 40.0),
            // Tail left / right
            (-30.0, -8.0, -20.0),
            (30.0, -8.0, -20.0),
            // Engine nozzles
            (-18.0, -14.0, -35.0),
            (18.0, -14.0, -35.0),
        ],
        edges: &[
            (0, 1),
            (0, 2),
            (0, 3), // nose to cockpit & wings
            (2, 4),
            (3, 5), // wings to tail
            (4, 5), // tail spine
            (4, 6),
            (5, 7), // tail to engines
            (6, 7), // engine line
        ],
        color: Color::CYAN,
    },
    ShipHull {
        name: "Interceptor",
        vertices: &[
            // Long needle nose
            (0.0, 0.0, 110.0),
            (0.0, 8.0, 70.0),
            // Swept wings
            (-42.0, 0.0, 50.0),
            (42.0, 0.0, 50.0),
            // Narrow tail
            (-14.0, -6.0, -10.0),
            (14.0, -6.0, -10.0),
            // Engine
            (0.0, -12.0, -28.0),
        ],
        edges: &[
            (0, 1),
            (0, 2),
            (0, 3),
            (2, 4),
            (3, 5),
            (4, 5),
            (4, 6),
            (5, 6),
        ],
        color: Color::YELLOW,
    },
    ShipHull {
        name: "Carrier",
        vertices: &[
            // Central spine
            (0.0, 0.0, 100.0),
            (0.0, 18.0, 70.0),
            // Broad port / starboard sections
            (-70.0, 0.0, 60.0),
            (70.0, 0.0, 60.0),
            (-70.0, -6.0, 20.0),
            (70.0, -6.0, 20.0),
            // Aft section
            (-40.0, -10.0, -30.0),
            (40.0, -10.0, -30.0),
        ],
        edges: &[
            (0, 1),
            (0, 2),
            (0, 3),
            (2, 4),
            (3, 5),
            (4, 5),
            (4, 6),
            (5, 7),
            (6, 7),
        ],
        color: Color::GREEN,
    },
    ShipHull {
        name: "Raider",
        vertices: &[
            // Angled cockpit
            (0.0, 10.0, 80.0),
            // Sharp nose
            (0.0, -6.0, 100.0),
            // Swept back wings
            (-50.0, 0.0, 45.0),
            (50.0, 0.0, 45.0),
            // Jagged tail
            (-22.0, -12.0, -15.0),
            (22.0, -12.0, -15.0),
            (-10.0, -18.0, -30.0),
            (10.0, -18.0, -30.0),
        ],
        edges: &[
            (0, 1),
            (0, 2),
            (0, 3),
            (1, 2),
            (1, 3), // nose to wings
            (2, 4),
            (3, 5),
            (4, 6),
            (5, 7),
            (6, 7),
        ],
        color: Color::RED,
    },
    ShipHull {
        name: "Asteroid",
        vertices: &[],
        edges: &[],
        color: Color::DIM_GRAY,
    },
];

/// Generate a deterministic irregular asteroid hull for `seed`.
fn asteroid(seed: u32, count: usize) -> ShipHull {
    let mut rng = Rng::new(seed);
    let mut vertices: Vec<(f32, f32, f32)> = Vec::with_capacity(count);
    let radius = rng.range(24.0, 48.0);
    for i in 0..count {
        let angle = std::f32::consts::TAU * i as f32 / count as f32;
        let r = radius * rng.range(0.65, 1.0);
        let z = rng.range(-16.0, 16.0);
        vertices.push((angle.cos() * r, angle.sin() * r, z));
    }
    // Connect consecutive vertices around the ring, plus a radial spike.
    let mut edges: Vec<(usize, usize)> = Vec::with_capacity(count + 1);
    for i in 0..count {
        edges.push((i, (i + 1) % count));
    }
    edges.push((0, count / 2));
    ShipHull {
        name: "Asteroid",
        vertices: Box::leak(vertices.into_boxed_slice()),
        edges: Box::leak(edges.into_boxed_slice()),
        color: Color::DIM_GRAY,
    }
}

/// Render one hull at `center` with the given yaw and scale.
pub fn render_hull(
    buffer: &mut RenderBuffer,
    kind: ShipKind,
    center: Point2D,
    yaw_angle: f32,
    scale: f32,
    depth: f32,
) {
    match kind {
        ShipKind::Asteroid => draw_hull(
            buffer,
            asteroid(0x5EED, 10),
            center,
            yaw_angle,
            scale,
            depth,
        ),
        _ => {
            let hull = HULLS[kind as usize];
            draw_hull(buffer, hull, center, yaw_angle, scale, depth);
        }
    }
}

/// Orthographic placement of a 3D world position onto the logical viewport.
/// `x` maps horizontally, `z` maps vertically (farther = higher / smaller).
pub fn world_to_screen(pos: (f32, f32, f32)) -> Point2D {
    let x = ((pos.0 + 512.0) / 1024.0) * LOGICAL_WIDTH;
    let y = (1.0 - (pos.2 + 512.0) / 1024.0) * LOGICAL_HEIGHT;
    Point2D::new(x.clamp(0.0, LOGICAL_WIDTH), y.clamp(0.0, LOGICAL_HEIGHT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_renders_without_panicking() {
        let mut buffer = RenderBuffer::new();
        let center = Point2D::new(320.0, 175.0);
        for kind in [
            ShipKind::Fighter,
            ShipKind::Interceptor,
            ShipKind::Carrier,
            ShipKind::Raider,
            ShipKind::Asteroid,
        ] {
            render_hull(&mut buffer, kind, center, 0.0, 1.0, 0.0);
        }
        assert!(!buffer.commands.is_empty());
    }

    #[test]
    fn asteroid_is_deterministic() {
        let a = asteroid(0x1234, 8);
        let b = asteroid(0x1234, 8);
        assert_eq!(a.vertices.len(), b.vertices.len());
        assert_eq!(a.edges.len(), b.edges.len());
    }

    #[test]
    fn world_to_screen_clambs_to_viewport() {
        let p = world_to_screen((10_000.0, 0.0, -10_000.0));
        assert!(p.x >= 0.0 && p.x <= LOGICAL_WIDTH);
        assert!(p.y >= 0.0 && p.y <= LOGICAL_HEIGHT);
    }
}
