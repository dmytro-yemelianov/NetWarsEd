//! Original models used when no verified DOS image is available.
//!
//! These shapes were designed for this project; only their overall size follows
//! the DOS records, so they fill the same space on screen. Vertices are right, down
//! and forward, as in those records; the shapes below are written with up positive.
use crate::classic_models::{ClassicModel, Face, ModelKind};
use netwars_spatial::Axis3;
use std::sync::OnceLock;

/// Palette indices for faces that look up or down, right and left.
type Shades = [u8; 3];
const RED: Shades = [12, 4, 4];
const CYAN: Shades = [11, 3, 1];
const BLUE: Shades = [9, 1, 1];
const GREEN: Shades = [10, 2, 2];
const YELLOW: Shades = [14, 6, 6];
const MAGENTA: Shades = [13, 5, 5];
const WHITE: Shades = [15, 7, 8];
const GREY: Shades = [7, 8, 8];

const KINDS: [ModelKind; 14] = [
    ModelKind::TypeOne,
    ModelKind::TypeTwo,
    ModelKind::TypeThree,
    ModelKind::TypeFour,
    ModelKind::TypeFourAttack,
    ModelKind::Linked,
    ModelKind::PlayerMissile,
    ModelKind::HostileMissileOne,
    ModelKind::HostileMissileTwo,
    ModelKind::Shield,
    ModelKind::Ammo,
    ModelKind::Boost,
    ModelKind::Gun,
    ModelKind::LevelSelector,
];

pub fn model(kind: ModelKind) -> &'static ClassicModel {
    static MODELS: OnceLock<Vec<ClassicModel>> = OnceLock::new();
    &MODELS.get_or_init(|| KINDS.map(build).into())[kind as usize]
}

/// Evenly spread fragment directions. Neighbouring entries point far apart, so
/// the first twelve also cover the whole sphere.
pub fn explosion_directions() -> &'static [Axis3; 38] {
    static DIRECTIONS: OnceLock<[Axis3; 38]> = OnceLock::new();
    DIRECTIONS.get_or_init(|| {
        std::array::from_fn(|i| {
            let i = (i * 17 % 38) as f64;
            let y = 1.0 - (2.0 * i + 1.0) / 38.0;
            let radius = (1.0 - y * y).sqrt();
            let angle = i * 2.399_963_229_728_653;
            let unit = |v: f64| (v * 16384.0).round() as i16;
            Axis3 {
                x: unit(radius * angle.cos()),
                y: unit(y),
                z: unit(radius * angle.sin()),
            }
        })
    })
}

#[derive(Clone, Copy)]
enum Axis {
    Right,
    Up,
    Forward,
}

impl Axis {
    /// Place a cross-section point at `along` on this axis.
    fn point(self, (a, b): (i16, i16), along: i16) -> [i16; 3] {
        match self {
            Self::Right => [along, -a, b],
            Self::Up => [a, -along, b],
            Self::Forward => [a, -b, along],
        }
    }
}

struct Builder(ClassicModel);

impl Builder {
    /// Add one convex part; faces are wound as the renderer expects.
    fn part(&mut self, points: &[[i16; 3]], faces: Vec<Vec<usize>>, shades: Shades) {
        let point = |i: usize| points[i].map(f64::from);
        let middle: [f64; 3] = std::array::from_fn(|axis| {
            points.iter().map(|p| f64::from(p[axis])).sum::<f64>() / points.len() as f64
        });
        // Joined sections share their corners.
        let mut index = Vec::with_capacity(points.len());
        for point in points {
            let known = self.0.vertices.iter().position(|v| v == point);
            index.push(known.unwrap_or(self.0.vertices.len()));
            if known.is_none() {
                self.0.vertices.push(*point);
            }
        }
        for mut vertices in faces {
            let mut normal = [0.0; 3];
            for (i, &a) in vertices.iter().enumerate() {
                let (p, q) = (point(a), point(vertices[(i + 1) % vertices.len()]));
                for (axis, value) in normal.iter_mut().enumerate() {
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    *value += p[u] * q[v] - p[v] * q[u];
                }
            }
            let first = point(vertices[0]);
            let outward: f64 = (0..3).map(|i| normal[i] * (first[i] - middle[i])).sum();
            // The renderer draws a face when this normal points away from the
            // viewer, as in the DOS records, so vertices must run inwards.
            if outward > 0.0 {
                vertices.reverse();
            } else {
                normal = normal.map(|v| -v);
            }
            let length = normal.iter().map(|v| v * v).sum::<f64>().sqrt();
            let shade = if normal[1].abs() > 0.5 * length {
                0
            } else if normal[0] + 0.3 * normal[2] >= 0.0 {
                1
            } else {
                2
            };
            self.0.faces.push(Face {
                color: shades[shade],
                vertices: vertices.into_iter().map(|i| index[i]).collect(),
            });
        }
    }

    /// A flat convex outline with thickness along `axis`.
    fn plate(&mut self, axis: Axis, outline: &[(i16, i16)], (from, to): (i16, i16), s: Shades) {
        let n = outline.len();
        let points: Vec<_> = [from, to]
            .into_iter()
            .flat_map(|along| outline.iter().map(move |&p| axis.point(p, along)))
            .collect();
        let mut faces = vec![(0..n).collect(), (n..2 * n).collect()];
        faces.extend((0..n).map(|i| vec![i, (i + 1) % n, n + (i + 1) % n, n + i]));
        self.part(&points, faces, s);
    }

    /// A single painted face just above a surface, hidden from behind.
    fn decal(&mut self, axis: Axis, outline: &[(i16, i16)], along: i16, color: u8) {
        let mut points: Vec<_> = outline.iter().map(|&p| axis.point(p, along)).collect();
        points.push(axis.point((0, 0), 0));
        self.part(&points, vec![(0..outline.len()).collect()], [color; 3]);
    }

    /// The same plate on both sides of the ship.
    fn plates(&mut self, axis: Axis, outline: &[(i16, i16)], span: (i16, i16), s: Shades) {
        self.plate(axis, outline, span, s);
        let mirrored: Vec<_> = outline.iter().map(|&(a, b)| (-a, b)).collect();
        self.plate(axis, &mirrored, span, s);
    }

    /// A round body: `(position along axis, radius)` sections with `sides` corners.
    fn body(
        &mut self,
        axis: Axis,
        sides: usize,
        (a, b): (i16, i16),
        sections: &[(i16, i16)],
        s: Shades,
    ) {
        for pair in sections.windows(2) {
            let mut points = Vec::new();
            let mut rings: Vec<Vec<usize>> = Vec::new();
            for &(along, radius) in pair {
                let corners = if radius == 0 { 1 } else { sides };
                rings.push((points.len()..points.len() + corners).collect());
                points.extend((0..corners).map(|i| {
                    let angle = std::f64::consts::TAU * (i as f64 + 0.5) / sides as f64;
                    let at = |v: f64| (f64::from(radius) * v).round() as i16;
                    axis.point((a + at(angle.cos()), b + at(angle.sin())), along)
                }));
            }
            let mut faces: Vec<Vec<usize>> = (0..sides)
                .map(|i| {
                    let next = (i + 1) % sides;
                    let mut face = vec![rings[0][i % rings[0].len()]];
                    if rings[0].len() > 1 {
                        face.push(rings[0][next]);
                    }
                    face.push(rings[1][next % rings[1].len()]);
                    if rings[1].len() > 1 {
                        face.push(rings[1][i]);
                    }
                    face
                })
                .collect();
            // Close only the ends; inner joints are hidden.
            if pair[0] == sections[0] && rings[0].len() > 1 {
                faces.push(rings[0].clone());
            }
            if pair[1] == sections[sections.len() - 1] && rings[1].len() > 1 {
                faces.push(rings[1].clone());
            }
            self.part(&points, faces, s);
        }
    }
}

fn build(kind: ModelKind) -> ClassicModel {
    use Axis::{Forward, Right, Up};
    let mut m = Builder(ClassicModel {
        vertices: Vec::new(),
        faces: Vec::new(),
    });
    match kind {
        // Pirate: a stubby hull between two grabbing claws.
        ModelKind::TypeOne => {
            m.body(Forward, 5, (0, 0), &[(-80, 34), (20, 34), (56, 0)], RED);
            m.plates(
                Up,
                &[(34, -60), (84, -30), (84, 24), (34, -10)],
                (-8, 8),
                GREY,
            );
            m.plates(Up, &[(58, 8), (84, 24), (54, 96)], (-8, 8), RED);
        }
        // Fighter: a swept dart with a tail fin.
        ModelKind::TypeTwo => {
            m.plates(
                Up,
                &[(12, 46), (96, -76), (66, -90), (12, -60)],
                (-6, 4),
                CYAN,
            );
            m.body(
                Forward,
                4,
                (0, 2),
                &[(-90, 15), (-40, 16), (10, 17), (96, 0)],
                WHITE,
            );
            m.plate(Right, &[(12, -30), (46, -92), (12, -84)], (-3, 3), CYAN);
        }
        // Guardian: a six-sided armoured disc with a turret and a cannon.
        ModelKind::TypeThree => {
            m.body(Up, 6, (0, -6), &[(-24, 44), (0, 88), (20, 48)], GREEN);
            m.body(Up, 6, (0, -6), &[(20, 28), (44, 18)], WHITE);
            m.body(Forward, 4, (0, 30), &[(14, 8), (92, 8)], GREY);
        }
        // Commander: two long hulls joined by a bridge.
        ModelKind::TypeFour => {
            m.plate(
                Up,
                &[(-36, -50), (36, -50), (36, 10), (-36, 10)],
                (-7, 7),
                GREY,
            );
            m.body(Forward, 4, (56, 0), &[(-96, 28), (30, 28), (90, 0)], YELLOW);
            m.body(
                Forward,
                4,
                (-56, 0),
                &[(-96, 28), (30, 28), (90, 0)],
                YELLOW,
            );
            m.body(Up, 4, (0, -24), &[(7, 26), (30, 12)], WHITE);
        }
        // Commander on the attack: red hulls with blades out.
        ModelKind::TypeFourAttack => {
            m.plate(
                Up,
                &[(-35, -50), (35, -50), (35, 10), (-35, 10)],
                (-7, 7),
                GREY,
            );
            m.body(Forward, 4, (52, 0), &[(-96, 24), (20, 24), (96, 0)], RED);
            m.body(Forward, 4, (-52, 0), &[(-96, 24), (20, 24), (96, 0)], RED);
            m.plates(Up, &[(70, -80), (96, -96), (70, 0)], (-4, 4), YELLOW);
            m.body(Up, 4, (0, -24), &[(7, 26), (30, 12)], YELLOW);
        }
        // Pod: a pressure capsule with two solar wings.
        ModelKind::Linked => {
            m.plates(
                Forward,
                &[(36, -26), (96, -26), (96, 26), (36, 26)],
                (-4, 4),
                BLUE,
            );
            m.body(
                Up,
                6,
                (0, 0),
                &[(-92, 14), (-52, 42), (52, 42), (92, 14)],
                WHITE,
            );
        }
        ModelKind::PlayerMissile => rocket(&mut m, 4, WHITE, CYAN),
        ModelKind::HostileMissileOne => rocket(&mut m, 4, YELLOW, RED),
        ModelKind::HostileMissileTwo => rocket(&mut m, 3, MAGENTA, RED),
        // Extra shields: a heraldic shield.
        ModelKind::Shield => {
            let outline = [(-66, 66), (66, 66), (66, -10), (0, -92), (-66, -10)];
            m.plate(Forward, &outline, (-14, 14), [3, 11, 11]);
            let badge = outline.map(|(x, y)| (x * 5 / 9, y * 5 / 9 + 2));
            m.decal(Forward, &badge, 15, 15);
            m.decal(Forward, &badge, -15, 15);
        }
        // Extra missiles: a pair of rockets on a rack.
        ModelKind::Ammo => {
            m.plate(
                Up,
                &[(-60, -40), (60, -40), (60, 10), (-60, 10)],
                (-34, -22),
                GREY,
            );
            for x in [-34, 34] {
                m.body(Forward, 4, (x, 0), &[(-80, 26), (30, 26), (96, 0)], RED);
            }
        }
        // Extra thrust: a double arrow.
        ModelKind::Boost => {
            m.plate(
                Forward,
                &[(-80, 14), (80, 14), (0, 96)],
                (-16, 16),
                [6, 14, 14],
            );
            m.plate(
                Forward,
                &[(-80, -76), (80, -76), (0, 6)],
                (-16, 16),
                [6, 14, 14],
            );
        }
        // Extra fire power: a twin cannon.
        ModelKind::Gun => {
            m.plate(
                Up,
                &[(-50, -88), (50, -88), (50, -14), (-50, -14)],
                (-30, 26),
                GREEN,
            );
            for x in [-28, 28] {
                m.body(Forward, 4, (x, 0), &[(-14, 16), (92, 12)], WHITE);
            }
        }
        // The player's ship on the level screen.
        ModelKind::LevelSelector => {
            m.plates(
                Up,
                &[(23, 30), (92, -40), (92, -80), (23, -70)],
                (-6, 4),
                BLUE,
            );
            m.body(Forward, 5, (0, 4), &[(-84, 24), (10, 24), (96, 0)], WHITE);
            for span in [(92, 97), (-97, -92)] {
                m.plate(Right, &[(-10, -40), (-10, -84), (36, -92)], span, CYAN);
            }
        }
    }
    m.0
}

/// A finned rocket flying forward.
fn rocket(m: &mut Builder, sides: usize, body: Shades, fins: Shades) {
    let outline = [(14, -30), (62, -76), (62, -96), (14, -90)];
    m.plates(Axis::Up, &outline, (-3, 3), fins);
    m.plates(Axis::Right, &outline, (-3, 3), fins);
    m.body(
        Axis::Forward,
        sides,
        (0, 0),
        &[(-92, 24), (-26, 24), (40, 24), (96, 0)],
        body,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spatial::trace_classic_model_queue;
    use netwars_spatial::{Basis, Flight, Vec3};

    #[test]
    fn models_fit_the_renderer_and_the_original_size() {
        for kind in KINDS {
            let model = model(kind);
            assert!(model.vertices.len() <= 48, "{kind:?}");
            assert!(
                model.vertices.iter().flatten().all(|v| v.abs() <= 98),
                "{kind:?}"
            );
            assert!(model
                .faces
                .iter()
                .all(|f| (3..=6).contains(&f.vertices.len())
                    && (1..16).contains(&f.color)
                    && f.vertices.iter().all(|&i| i < model.vertices.len())));
        }
    }

    fn inside(polygon: &[(f64, f64)], (x, y): (f64, f64)) -> bool {
        let mut inside = false;
        for (i, a) in polygon.iter().enumerate() {
            let b = polygon[(i + 1) % polygon.len()];
            if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                inside = !inside;
            }
        }
        inside
    }

    /// Share of pixels where the renderer shows another colour than the surface
    /// nearest to the viewer, over several rotations.
    fn wrong_pixels(model: &ClassicModel) -> f64 {
        let (mut wrong, mut total) = (0, 0);
        for turn in 0..24 {
            let (yaw, pitch) = (f64::from(turn) * 0.37, f64::from(turn) * 0.61);
            let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
            let axes = [
                [cy, sy * sp, -sy * cp],
                [0.0, cp, sp],
                [sy, -cy * sp, cy * cp],
            ];
            let [right, up, forward] = axes.map(|axis| {
                let [x, y, z] = axis.map(|v| (v * 16384.0).round() as i16);
                Axis3 { x, y, z }
            });
            let position = Vec3 {
                x: 0,
                y: 0,
                z: 500 * 65536,
            };
            let basis = Basis { right, up, forward };
            let drawn: Vec<_> =
                trace_classic_model_queue(&Flight::default(), &[(position, basis, model, 0)])
                    .into_iter()
                    .map(|face| {
                        let point = |&(x, y): &(i16, i16)| (f64::from(x), f64::from(y));
                        let points: Vec<_> = face.points.iter().map(point).collect();
                        (points, face.color)
                    })
                    .collect();
            // Both sides of every face with its plane, for exact depth.
            let surfaces: Vec<_> = model
                .faces
                .iter()
                .map(|face| {
                    let points: Vec<[f64; 3]> = face
                        .vertices
                        .iter()
                        .map(|&i| {
                            let v = model.vertices[i].map(f64::from);
                            std::array::from_fn(|k| {
                                (0..3).map(|a| axes[a][k] * v[a]).sum::<f64>()
                                    + if k == 2 { 500.0 } else { 0.0 }
                            })
                        })
                        .collect();
                    let edge = |i: usize| -> [f64; 3] {
                        std::array::from_fn(|k| points[i][k] - points[0][k])
                    };
                    let (u, v) = (edge(1), edge(2));
                    let normal: [f64; 3] = std::array::from_fn(|k| {
                        let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                        u[a] * v[b] - u[b] * v[a]
                    });
                    let offset: f64 = (0..3).map(|k| normal[k] * points[0][k]).sum();
                    let screen: Vec<_> = points
                        .iter()
                        .map(|p| (512.0 * p[0] / p[2], 384.0 * p[1] / p[2]))
                        .collect();
                    (screen, normal, offset, face.color)
                })
                .collect();
            for y in (-80..80).step_by(4) {
                for x in (-116..116).step_by(4) {
                    let at = (f64::from(x) + 0.3, f64::from(y) + 0.3);
                    let nearest = surfaces
                        .iter()
                        .filter(|surface| inside(&surface.0, at))
                        .map(|(_, n, offset, color)| {
                            let slope = n[0] * at.0 / 512.0 + n[1] * at.1 / 384.0 + n[2];
                            (offset / slope, *color)
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|(_, color)| color);
                    let shown = drawn.iter().rev().find(|face| inside(&face.0, at));
                    let shown = shown.map(|&(_, color)| color);
                    if nearest.is_some() || shown.is_some() {
                        total += 1;
                        wrong += usize::from(nearest != shown);
                    }
                }
            }
        }
        100.0 * wrong as f64 / total as f64
    }

    #[test]
    fn rotating_models_show_their_near_side() {
        for kind in KINDS {
            // Rounded corners and depth sorting by face cost the DOS models 3-5%.
            let wrong = wrong_pixels(model(kind));
            println!("{kind:?}: {wrong:.1}%");
            assert!(wrong < 10.0, "{kind:?}: {wrong:.1}% of pixels are wrong");
        }
        let mut inside_out = model(ModelKind::Linked).clone();
        for face in &mut inside_out.faces {
            face.vertices.reverse();
        }
        assert!(wrong_pixels(&inside_out) > 30.0);
    }

    #[test]
    fn every_kind_has_its_own_model() {
        for (i, &a) in KINDS.iter().enumerate() {
            assert_eq!(a as usize, i);
            assert!(KINDS[..i].iter().all(|&b| model(a) != model(b)), "{a:?}");
        }
    }

    #[test]
    fn explosion_directions_are_balanced_unit_vectors() {
        for count in [12, 38] {
            let mut sum = [0i32; 3];
            for d in &explosion_directions()[..count] {
                let v = [d.x, d.y, d.z].map(i32::from);
                let length = f64::from(v.iter().map(|c| c * c).sum::<i32>()).sqrt();
                assert!((length - 16384.0).abs() < 2.0);
                sum = std::array::from_fn(|i| sum[i] + v[i]);
            }
            assert!(
                sum.iter().all(|c| c.abs() < 16384 * count as i32 / 6),
                "{count}: {sum:?}"
            );
        }
    }
}
