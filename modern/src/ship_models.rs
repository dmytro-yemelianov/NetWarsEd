//! Procedurally generated ship hulls (wireframe) for visual variety.
//!
//! Entirely in `modern/` — does not touch the classic reference renderer.
//! Generates deterministic 3D wireframe models for Fighters, Interceptors,
//! Carriers, Raiders, and Asteroids with full 3-axis rotation and projection.

use crate::properties::{LOGICAL_HEIGHT, LOGICAL_WIDTH};
use netwars_client::draw::{Color, Point2D, RenderBuffer};

/// Available procedurally generated hull classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipKind {
    Fighter,     // Balanced player-style multi-role fighter
    Interceptor, // Needle-nosed, swept-wing high-speed craft
    Carrier,     // Broad multi-section heavy capital vessel
    Raider,      // Aggressive forward-swept pirate attacker
    Asteroid,    // Irregular 3D polyhedral space rock
}

impl ShipKind {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Fighter => "FIGHTER",
            Self::Interceptor => "INTERCEPTOR",
            Self::Carrier => "HEAVY CARRIER",
            Self::Raider => "RAIDER CORVETTE",
            Self::Asteroid => "ASTEROID HAZARD",
        }
    }

    pub fn role(&self) -> &'static str {
        match self {
            Self::Fighter => "Tactical Space Superiority",
            Self::Interceptor => "Fast Interception & Pursuit",
            Self::Carrier => "Fleet Support & Drone Deployment",
            Self::Raider => "High-Speed Reconnaissance",
            Self::Asteroid => "Dense Mineral / Navigation Obstacle",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::Fighter => Self::Interceptor,
            Self::Interceptor => Self::Carrier,
            Self::Carrier => Self::Raider,
            Self::Raider => Self::Asteroid,
            Self::Asteroid => Self::Fighter,
        }
    }

    pub fn prev(&self) -> Self {
        match self {
            Self::Fighter => Self::Asteroid,
            Self::Interceptor => Self::Fighter,
            Self::Carrier => Self::Interceptor,
            Self::Raider => Self::Carrier,
            Self::Asteroid => Self::Raider,
        }
    }
}

/// A procedurally generated 3D wireframe hull.
#[derive(Clone, Debug)]
pub struct ProceduralHull {
    pub kind: ShipKind,
    pub name: &'static str,
    pub seed: u32,
    pub vertices: Vec<(f32, f32, f32)>,
    pub edges: Vec<(usize, usize)>,
    pub color: Color,
}

/// Deterministic LCG PRNG for consistent procedural generation.
struct Rng {
    state: u32,
}

impl Rng {
    fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x1337_BEEF } else { seed },
        }
    }

    fn next(&mut self) -> u32 {
        self.state = self
            .state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.state
    }

    fn next_f32(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.next_f32() * (hi - lo)
    }
}

/// Generate a procedural ship or asteroid hull from class and seed.
pub fn generate_hull(kind: ShipKind, seed: u32) -> ProceduralHull {
    let mut rng = Rng::new(seed);
    match kind {
        ShipKind::Fighter => generate_fighter(&mut rng, seed),
        ShipKind::Interceptor => generate_interceptor(&mut rng, seed),
        ShipKind::Carrier => generate_carrier(&mut rng, seed),
        ShipKind::Raider => generate_raider(&mut rng, seed),
        ShipKind::Asteroid => generate_asteroid(&mut rng, seed),
    }
}

fn generate_fighter(rng: &mut Rng, seed: u32) -> ProceduralHull {
    let nose_z = rng.range(75.0, 95.0);
    let cockpit_y = rng.range(10.0, 15.0);
    let cockpit_z = rng.range(45.0, 65.0);
    let wing_x = rng.range(45.0, 65.0);
    let wing_z = rng.range(25.0, 45.0);
    let wingtip_y = rng.range(2.0, 8.0);
    let tail_x = rng.range(20.0, 32.0);
    let tail_y = rng.range(-6.0, -10.0);
    let tail_z = rng.range(-15.0, -25.0);
    let nozzle_x = rng.range(12.0, 18.0);
    let nozzle_y = rng.range(-10.0, -16.0);
    let nozzle_z = rng.range(-30.0, -40.0);

    let vertices = vec![
        (0.0, 0.0, nose_z),              // 0: Nose
        (0.0, cockpit_y, cockpit_z),     // 1: Cockpit
        (-wing_x, wingtip_y, wing_z),    // 2: Port wing
        (wing_x, wingtip_y, wing_z),     // 3: Starboard wing
        (-tail_x, tail_y, tail_z),       // 4: Port tail
        (tail_x, tail_y, tail_z),        // 5: Starboard tail
        (-nozzle_x, nozzle_y, nozzle_z), // 6: Port nozzle
        (nozzle_x, nozzle_y, nozzle_z),  // 7: Starboard nozzle
        (0.0, tail_y, tail_z),           // 8: Center aft keel
    ];

    let edges = vec![
        (0, 1),
        (0, 2),
        (0, 3), // Nose to cockpit & wings
        (1, 2),
        (1, 3), // Cockpit canopy to wings
        (2, 4),
        (3, 5), // Wings to tail
        (4, 5), // Tail spar
        (1, 8),
        (8, 4),
        (8, 5), // Keel framing
        (4, 6),
        (5, 7), // Tail to nozzles
        (6, 7), // Exhaust bridge
    ];

    ProceduralHull {
        kind: ShipKind::Fighter,
        name: "FIGHTER",
        seed,
        vertices,
        edges,
        color: Color::CYAN,
    }
}

fn generate_interceptor(rng: &mut Rng, seed: u32) -> ProceduralHull {
    let nose_z = rng.range(100.0, 125.0);
    let spine_y = rng.range(6.0, 10.0);
    let spine_z = rng.range(60.0, 75.0);
    let wing_x = rng.range(36.0, 48.0);
    let wing_z = rng.range(40.0, 55.0);
    let tail_x = rng.range(10.0, 16.0);
    let tail_z = rng.range(-10.0, -18.0);
    let engine_y = rng.range(-8.0, -14.0);
    let engine_z = rng.range(-28.0, -36.0);

    let vertices = vec![
        (0.0, 0.0, nose_z),        // 0: Needle nose
        (0.0, spine_y, spine_z),   // 1: Spine canopy
        (-wing_x, 0.0, wing_z),    // 2: Left delta
        (wing_x, 0.0, wing_z),     // 3: Right delta
        (-tail_x, -4.0, tail_z),   // 4: Left aft
        (tail_x, -4.0, tail_z),    // 5: Right aft
        (0.0, engine_y, engine_z), // 6: Afterburner
        (0.0, -2.0, tail_z),       // 7: Ventral fin
    ];

    let edges = vec![
        (0, 1),
        (0, 2),
        (0, 3),
        (1, 2),
        (1, 3),
        (2, 4),
        (3, 5),
        (4, 5),
        (4, 6),
        (5, 6),
        (1, 7),
        (7, 6),
    ];

    ProceduralHull {
        kind: ShipKind::Interceptor,
        name: "INTERCEPTOR",
        seed,
        vertices,
        edges,
        color: Color::YELLOW,
    }
}

fn generate_carrier(rng: &mut Rng, seed: u32) -> ProceduralHull {
    let prow_z = rng.range(90.0, 115.0);
    let deck_w = rng.range(60.0, 80.0);
    let bridge_y = rng.range(16.0, 24.0);
    let bay_z = rng.range(30.0, 50.0);
    let aft_z = rng.range(-30.0, -45.0);

    let vertices = vec![
        (0.0, 0.0, prow_z),    // 0: Prow
        (0.0, bridge_y, 50.0), // 1: Command bridge
        (-deck_w, 0.0, bay_z), // 2: Port flight deck
        (deck_w, 0.0, bay_z),  // 3: Starboard flight deck
        (-deck_w, -8.0, 0.0),  // 4: Port hangar aft
        (deck_w, -8.0, 0.0),   // 5: Starboard hangar aft
        (-35.0, -12.0, aft_z), // 6: Port main drive
        (35.0, -12.0, aft_z),  // 7: Starboard main drive
        (0.0, -14.0, aft_z),   // 8: Center bulkhead
    ];

    let edges = vec![
        (0, 1),
        (0, 2),
        (0, 3),
        (1, 2),
        (1, 3),
        (2, 4),
        (3, 5),
        (4, 6),
        (5, 7),
        (6, 8),
        (7, 8),
        (1, 8),
        (4, 5),
    ];

    ProceduralHull {
        kind: ShipKind::Carrier,
        name: "HEAVY CARRIER",
        seed,
        vertices,
        edges,
        color: Color::GREEN,
    }
}

fn generate_raider(rng: &mut Rng, seed: u32) -> ProceduralHull {
    let beak_z = rng.range(85.0, 110.0);
    let wing_x = rng.range(48.0, 62.0);
    let wing_z = rng.range(35.0, 50.0);
    let pincer_x = rng.range(25.0, 35.0);
    let pincer_z = rng.range(70.0, 90.0);
    let aft_z = rng.range(-20.0, -35.0);

    let vertices = vec![
        (0.0, -6.0, beak_z),        // 0: Ventral beak
        (0.0, 12.0, beak_z - 20.0), // 1: Dorsal cockpit
        (-wing_x, 0.0, wing_z),     // 2: Port forward-swept wing
        (wing_x, 0.0, wing_z),      // 3: Starboard wing
        (-pincer_x, 6.0, pincer_z), // 4: Port cannon pincer
        (pincer_x, 6.0, pincer_z),  // 5: Starboard cannon pincer
        (-22.0, -12.0, aft_z),      // 6: Port drive
        (22.0, -12.0, aft_z),       // 7: Starboard drive
    ];

    let edges = vec![
        (0, 1),
        (0, 4),
        (0, 5),
        (1, 4),
        (1, 5),
        (4, 2),
        (5, 3),
        (2, 6),
        (3, 7),
        (6, 7),
        (1, 6),
        (1, 7),
    ];

    ProceduralHull {
        kind: ShipKind::Raider,
        name: "RAIDER CORVETTE",
        seed,
        vertices,
        edges,
        color: Color::RED,
    }
}

fn generate_asteroid(rng: &mut Rng, seed: u32) -> ProceduralHull {
    let base_radius = rng.range(28.0, 42.0);
    let count = 8;
    let mut vertices = Vec::with_capacity(count * 2 + 2);
    let mut edges = Vec::with_capacity(count * 5);

    // North pole
    let np_r = base_radius * rng.range(0.7, 1.1);
    vertices.push((0.0, np_r, 0.0)); // 0: Top

    // Upper ring
    for i in 0..count {
        let angle = std::f32::consts::TAU * i as f32 / count as f32;
        let r = base_radius * rng.range(0.75, 1.15);
        let y = base_radius * rng.range(0.2, 0.5);
        vertices.push((angle.cos() * r, y, angle.sin() * r));
    }

    // Lower ring
    for i in 0..count {
        let angle = std::f32::consts::TAU * (i as f32 + 0.5) / count as f32;
        let r = base_radius * rng.range(0.7, 1.1);
        let y = -base_radius * rng.range(0.2, 0.5);
        vertices.push((angle.cos() * r, y, angle.sin() * r));
    }

    // South pole
    let sp_r = -base_radius * rng.range(0.7, 1.1);
    let south_idx = vertices.len();
    vertices.push((0.0, sp_r, 0.0));

    // Connect top pole to upper ring
    for i in 0..count {
        let u = 1 + i;
        edges.push((0, u));
        let next_u = 1 + (i + 1) % count;
        edges.push((u, next_u));

        let l = 1 + count + i;
        edges.push((u, l));
        let next_l = 1 + count + (i + 1) % count;
        edges.push((l, next_l));

        edges.push((l, south_idx));
    }

    ProceduralHull {
        kind: ShipKind::Asteroid,
        name: "ASTEROID HAZARD",
        seed,
        vertices,
        edges,
        color: Color::rgba(0.75, 0.75, 0.8, 0.9),
    }
}

/// 3D Euler rotation around pitch, yaw, and roll axes.
fn rotate_point(p: (f32, f32, f32), pitch: f32, yaw: f32, roll: f32) -> (f32, f32, f32) {
    let (mut x, mut y, mut z) = p;

    // Pitch (around X axis)
    if pitch != 0.0 {
        let (s, c) = pitch.sin_cos();
        let py = y * c - z * s;
        let pz = y * s + z * c;
        y = py;
        z = pz;
    }

    // Yaw (around Y axis)
    if yaw != 0.0 {
        let (s, c) = yaw.sin_cos();
        let px = x * c + z * s;
        let pz = -x * s + z * c;
        x = px;
        z = pz;
    }

    // Roll (around Z axis)
    if roll != 0.0 {
        let (s, c) = roll.sin_cos();
        let px = x * c - y * s;
        let py = x * s + y * c;
        x = px;
        y = py;
    }

    (x, y, z)
}

/// Project a rotated 3D point to 2D screen space.
fn project_point(p: (f32, f32, f32), center: Point2D, scale: f32, depth: f32) -> Point2D {
    let depth_factor = 1.0 / (1.0 + depth * 0.001).max(0.25);
    Point2D::new(
        center.x + p.0 * scale * depth_factor,
        center.y - p.1 * scale * depth_factor,
    )
}

/// Render a procedural wireframe hull into the buffer.
#[allow(clippy::too_many_arguments)]
pub fn render_hull(
    buffer: &mut RenderBuffer,
    hull: &ProceduralHull,
    center: Point2D,
    pitch: f32,
    yaw: f32,
    roll: f32,
    scale: f32,
    depth: f32,
) {
    let projected: Vec<Point2D> = hull
        .vertices
        .iter()
        .map(|&v| {
            let r = rotate_point(v, pitch, yaw, roll);
            project_point(r, center, scale, depth)
        })
        .collect();

    for &(a, b) in &hull.edges {
        if a < projected.len() && b < projected.len() {
            buffer.add_line(projected[a], projected[b], hull.color, 1.0);
        }
    }
}

/// Backward compatible helper for existing call sites and tests.
pub fn render_hull_kind(
    buffer: &mut RenderBuffer,
    kind: ShipKind,
    center: Point2D,
    yaw_angle: f32,
    scale: f32,
    depth: f32,
) {
    let hull = generate_hull(kind, 0x1337);
    render_hull(buffer, &hull, center, 0.2, yaw_angle, 0.0, scale, depth);
}

/// Tactical Target Scanner: Upper-right HUD preview displaying rotating 3D wireframe of tracked/locked target.
pub fn render_target_scanner(
    buffer: &mut RenderBuffer,
    target_name: &str,
    distance: f64,
    locked: bool,
    clock_sec: f32,
    kind: ShipKind,
    seed: u32,
) {
    let x = LOGICAL_WIDTH - 135.0;
    let y = 78.0;
    let w = 125.0;
    let h = 80.0;

    // Translucent dark scanner backing
    crate::hud60::add_rect(buffer, x, y, w, h, Color::rgba(0.02, 0.06, 0.12, 0.85));
    let border_color = if locked {
        Color::YELLOW
    } else {
        Color::rgba(0.2, 0.6, 0.8, 0.6)
    };
    crate::hud60::add_frame(buffer, x, y, w, h, border_color);

    // Scanner header
    buffer.add_text(
        "TARGET SCANNER",
        Point2D::new(x + 6.0, y + 12.0),
        7.0,
        Color::CYAN,
    );

    // Target info lines
    let lock_text = if locked {
        "LOCK: ACTIVE"
    } else {
        "LOCK: TRACKING"
    };
    let lock_color = if locked {
        Color::YELLOW
    } else {
        Color::rgba(0.6, 0.6, 0.6, 1.0)
    };
    buffer.add_text(lock_text, Point2D::new(x + 6.0, y + 22.0), 6.5, lock_color);
    buffer.add_text(
        target_name.to_string(),
        Point2D::new(x + 6.0, y + 31.0),
        6.5,
        Color::WHITE,
    );
    buffer.add_text(
        format!("DIST: {distance:.0}"),
        Point2D::new(x + 6.0, y + 40.0),
        6.5,
        Color::CYAN,
    );

    // Render 3D rotating preview inside scanner box
    let hull = generate_hull(kind, seed);
    let center = Point2D::new(x + w / 2.0, y + 61.0);
    let yaw = clock_sec * 1.6;
    let pitch = 0.25;
    render_hull(buffer, &hull, center, pitch, yaw, 0.0, 0.42, 0.0);
}

/// Tactical Ship Showcase / Hull Generator Viewer overlay (toggled with F4).
pub fn render_ship_showcase(buffer: &mut RenderBuffer, kind: ShipKind, seed: u32, clock_sec: f32) {
    let x = 70.0;
    let y = 35.0;
    let w = 500.0;
    let h = 275.0;

    // Translucent dark background
    crate::hud60::add_rect(buffer, x, y, w, h, Color::rgba(0.02, 0.05, 0.10, 0.95));
    crate::hud60::add_frame(buffer, x, y, w, h, Color::CYAN);
    crate::hud60::add_frame(
        buffer,
        x + 3.0,
        y + 3.0,
        w - 6.0,
        h - 6.0,
        Color::rgba(0.15, 0.5, 0.7, 0.5),
    );

    // Header banner
    crate::hud60::add_rect(
        buffer,
        x + 4.0,
        y + 4.0,
        w - 8.0,
        24.0,
        Color::rgba(0.08, 0.2, 0.35, 0.95),
    );
    let middle = x + w / 2.0;
    crate::hud60::add_centered(buffer, "SHIP VIEWER", middle, y + 16.0, 10.0, Color::CYAN);
    crate::hud60::add_centered(
        buffer,
        "GENERATED WIREFRAME HULLS",
        middle,
        y + 26.0,
        7.0,
        Color::WHITE,
    );

    // Generate hull
    let hull = generate_hull(kind, seed);

    // Left info block
    let left_x = x + 16.0;
    let mut iy = y + 42.0;
    buffer.add_text(
        format!("CLASS: {}", hull.name),
        Point2D::new(left_x, iy),
        8.0,
        hull.color,
    );
    iy += 13.0;
    buffer.add_text(
        format!("SEED : 0x{seed:08X}"),
        Point2D::new(left_x, iy),
        7.0,
        Color::YELLOW,
    );
    iy += 11.0;
    buffer.add_text(
        format!("ROLE : {}", kind.role()),
        Point2D::new(left_x, iy),
        7.0,
        Color::WHITE,
    );
    iy += 11.0;
    buffer.add_text(
        format!(
            "VERTICES: {}  EDGES: {}",
            hull.vertices.len(),
            hull.edges.len()
        ),
        Point2D::new(left_x, iy),
        7.0,
        Color::CYAN,
    );

    // Center large rotating 3D preview
    let center = Point2D::new(x + w / 2.0, y + 140.0);
    let yaw = clock_sec * 1.2;
    let pitch = (clock_sec * 0.7).sin() * 0.25 + 0.2;
    let roll = (clock_sec * 0.5).cos() * 0.15;
    render_hull(buffer, &hull, center, pitch, yaw, roll, 1.25, 0.0);

    // Bottom interactive navigation prompts
    crate::hud60::add_rect(
        buffer,
        x + 4.0,
        y + h - 22.0,
        w - 8.0,
        18.0,
        Color::rgba(0.04, 0.14, 0.24, 0.9),
    );
    crate::hud60::add_centered(
        buffer,
        "LEFT/RIGHT CLASS   UP/DOWN SEED   R RANDOM   F4/ESC EXIT",
        middle,
        y + h - 9.0,
        7.0,
        Color::YELLOW,
    );
}

/// Orthographic placement of a 3D world position onto the logical viewport.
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
            let hull = generate_hull(kind, 0x42);
            render_hull(&mut buffer, &hull, center, 0.1, 0.2, 0.0, 1.0, 0.0);
        }
        assert!(!buffer.commands.is_empty());
    }

    #[test]
    fn asteroid_is_deterministic() {
        let a = generate_hull(ShipKind::Asteroid, 0x1234);
        let b = generate_hull(ShipKind::Asteroid, 0x1234);
        assert_eq!(a.vertices.len(), b.vertices.len());
        assert_eq!(a.edges.len(), b.edges.len());
        assert_eq!(a.vertices, b.vertices);
    }

    #[test]
    fn world_to_screen_clambs_to_viewport() {
        let p = world_to_screen((10_000.0, 0.0, -10_000.0));
        assert!(p.x >= 0.0 && p.x <= LOGICAL_WIDTH);
        assert!(p.y >= 0.0 && p.y <= LOGICAL_HEIGHT);
    }

    #[test]
    fn showcase_text_fits_its_frame() {
        for kind in [
            ShipKind::Fighter,
            ShipKind::Interceptor,
            ShipKind::Carrier,
            ShipKind::Raider,
            ShipKind::Asteroid,
        ] {
            let mut buffer = RenderBuffer::new();
            render_ship_showcase(&mut buffer, kind, u32::MAX, 0.0);
            crate::hud60::tests::assert_text_is_clear(&buffer, "ship viewer");
            crate::hud60::tests::assert_text_is_inside(&buffer, (70.0, 35.0, 500.0, 275.0));
        }
    }

    #[test]
    fn target_scanner_and_showcase_render() {
        let mut buffer = RenderBuffer::new();
        render_target_scanner(
            &mut buffer,
            "FIGHTER",
            1200.0,
            true,
            1.5,
            ShipKind::Fighter,
            123,
        );
        assert!(!buffer.commands.is_empty());

        let mut showcase_buf = RenderBuffer::new();
        render_ship_showcase(&mut showcase_buf, ShipKind::Interceptor, 456, 2.0);
        assert!(!showcase_buf.commands.is_empty());
    }
}
