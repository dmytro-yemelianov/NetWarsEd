//! Projection, classic primitives, HUD geometry and rasterization.
use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn radar_line(
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    trace: &mut Option<&mut Vec<[i16; 6]>>,
    x1: i16,
    y1: i16,
    x2: i16,
    y2: i16,
    color: u8,
) {
    if let Some(trace) = trace.as_deref_mut() {
        trace.push([0, x1, y1, x2, y2, i16::from(color)]);
    }
    draw_direct_classic_line(x1, y1, x2, y2, ega_color(color), vp, buffer);
}

pub(super) fn translate(a: Point3D, b: Point3D) -> Point3D {
    Point3D::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

// The original stores model coordinates in right/up/forward order, while the
// preview mesh uses forward/left/up. Runtime model exponents 1 and 0 scale
// enemy/linked and projectile/pickup geometry respectively.
pub(super) fn classic_vertex(v: [i16; 3], basis: Basis, scale: f32) -> Point3D {
    transform(
        Point3D::new(
            f32::from(v[2]) * scale,
            -f32::from(v[0]) * scale,
            f32::from(v[1]) * scale,
        ),
        basis,
    )
}

pub(super) fn ega_color(index: u8) -> Color {
    const PALETTE: [[u8; 3]; 16] = [
        [0, 0, 0],
        [0, 0, 170],
        [0, 170, 0],
        [0, 170, 170],
        [170, 0, 0],
        [170, 0, 170],
        [170, 85, 0],
        [170, 170, 170],
        [85, 85, 85],
        [85, 85, 255],
        [85, 255, 85],
        [85, 255, 255],
        [255, 85, 85],
        [255, 85, 255],
        [255, 255, 85],
        [255, 255, 255],
    ];
    let c = PALETTE[usize::from(index)];
    Color::rgb(
        f32::from(c[0]) / 255.0,
        f32::from(c[1]) / 255.0,
        f32::from(c[2]) / 255.0,
    )
}

pub(super) fn burst(
    camera: &Camera,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    center: Point3D,
    size: f32,
) {
    for i in 0..12 {
        let angle = i as f32 * std::f32::consts::TAU / 12.0;
        let tip = Point3D::new(
            center.x + size * angle.cos(),
            center.y + size * angle.sin(),
            center.z + size * (angle * 2.0).sin(),
        );
        line(camera, vp, buffer, center, tip, Color::YELLOW);
    }
}

pub(super) fn practice_targets() -> [Target; 8] {
    [
        (0, 0, 4500),
        (800, 700, 6500),
        (-1500, -600, 5500),
        (2300, 1400, 7000),
        (-2800, 2100, 9000),
        (3500, -1800, 8000),
        (0, 3200, 6000),
        (-4000, -2600, 11000),
    ]
    .map(|(x, y, z)| Target {
        pos: Vec3 {
            x: x * 65536,
            y: y * 65536,
            z: z * 65536,
        },
        active: 1,
        phase: 0,
        hp: 32,
    })
}

pub fn units(raw: i64) -> f64 {
    raw as f64 / 65536.0
}

// Player-relative subtraction occurs before conversion, preserving local precision.
pub fn relative_point(pos: Vec3, origin: Vec3) -> Point3D {
    Point3D::new(
        units(pos.z.wrapping_sub(origin.z)) as f32,
        -units(pos.x.wrapping_sub(origin.x)) as f32,
        units(pos.y.wrapping_sub(origin.y)) as f32,
    )
}
pub(super) fn direction(a: Axis3) -> Point3D {
    Point3D::new(
        f32::from(a.z) / 16384.0,
        -f32::from(a.x) / 16384.0,
        f32::from(a.y) / 16384.0,
    )
}
pub(super) fn transform(v: Point3D, basis: Basis) -> Point3D {
    let f = direction(basis.forward);
    let r = direction(basis.right);
    let u = direction(basis.up);
    Point3D::new(
        v.x * f.x - v.y * r.x + v.z * u.x,
        v.x * f.y - v.y * r.y + v.z * u.y,
        v.x * f.z - v.y * r.z + v.z * u.z,
    )
}
pub(super) fn line(
    camera: &Camera,
    vp: &Viewport,
    buf: &mut RenderBuffer,
    a: Point3D,
    b: Point3D,
    color: Color,
) {
    if let Some((p, q)) = camera.project_line(a, b, vp) {
        buf.add_line(p, q, color, 1.0);
    }
}

/// Ship-local contact coordinates: right, up (height), forward.
pub fn radar_contact(origin: Vec3, basis: Basis, pos: Vec3) -> Point3D {
    let delta = [
        units(pos.x.wrapping_sub(origin.x)),
        units(pos.y.wrapping_sub(origin.y)),
        units(pos.z.wrapping_sub(origin.z)),
    ];
    let dot = |a: Axis3| {
        ((delta[0] * f64::from(a.x) + delta[1] * f64::from(a.y) + delta[2] * f64::from(a.z))
            / 16384.0) as f32
    };
    Point3D::new(dot(basis.right), dot(basis.up), dot(basis.forward))
}

pub fn landmarks(origin: Vec3) -> impl Iterator<Item = Vec3> {
    // A fixed world lattice, culled around the observer. Moving between cells
    // reveals more landmarks; it does not move or wrap the ship or world.
    const SPACING: i64 = 3000 * 65536;
    let cells = [
        origin.x.div_euclid(SPACING),
        origin.y.div_euclid(SPACING),
        origin.z.div_euclid(SPACING),
    ];
    (-2i64..=2).flat_map(move |x| {
        (-2i64..=2).flat_map(move |y| {
            (-2i64..=2).map(move |z| Vec3 {
                x: (cells[0] + x)
                    .wrapping_mul(SPACING)
                    .wrapping_add(SPACING / 2),
                y: (cells[1] + y)
                    .wrapping_mul(SPACING)
                    .wrapping_add(SPACING / 2),
                z: (cells[2] + z)
                    .wrapping_mul(SPACING)
                    .wrapping_add(SPACING / 2),
            })
        })
    })
}
