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
const YELLOW: Shades = [14, 14, 6];
const MAGENTA: Shades = [13, 5, 5];
const WHITE: Shades = [15, 7, 8];
const GREY: Shades = [7, 8, 8];
const GREY_LIGHT: Shades = [7, 7, 8];
const COW: Shades = [15, 15, 7];
const PINK: Shades = [13, 13, 5];
const ORANGE: Shades = [12, 6, 6];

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
            // About as long as the DOS vectors: the explosion rules multiply this by
            // the spread in 16 bits, so a unit vector would overflow.
            let unit = |v: f64| (v * 19.5).round() as i16;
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
        // The helper point only told `part` which side is inside.
        if self
            .0
            .faces
            .iter()
            .all(|f| !f.vertices.contains(&(self.0.vertices.len() - 1)))
        {
            self.0.vertices.pop();
        }
    }

    /// A square eye looking forward, `(from, to)` deep.
    fn eye(&mut self, (x, y): (i16, i16), span: (i16, i16), r: i16) {
        let square = |r: i16| {
            [
                (x - r, y - r),
                (x + r, y - r),
                (x + r, y + r),
                (x - r, y + r),
            ]
        };
        self.plate(Axis::Forward, &square(r), span, [15, 15, 7]);
        self.decal(Axis::Forward, &square(r / 2), span.1 + 1, 8);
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
        // Pirate: a crab with its claws out.
        ModelKind::TypeOne => {
            m.body(Up, 6, (0, -8), &[(-16, 34), (2, 52), (20, 30)], RED);
            for (from, to) in [(-6, -40), (-24, -72)] {
                let leg = [(42, from), (94, to), (40, from - 12)];
                m.plates(Up, &leg, (-10, -4), RED);
            }
            m.plates(Up, &[(38, 22), (48, 12), (80, 30), (66, 42)], (-5, 5), RED);
            m.plates(Up, &[(76, 42), (96, 40), (84, 94)], (-8, 8), RED);
            m.plates(Up, &[(56, 46), (68, 44), (66, 90)], (-8, 8), RED);
            for x in [-16, 16] {
                m.body(Up, 4, (x, 18), &[(20, 5), (40, 5)], RED);
                m.eye((x, 50), (10, 26), 10);
            }
        }
        // Fighter: a shark.
        ModelKind::TypeTwo => {
            let skin = [11, 3, 3];
            m.body(
                Forward,
                6,
                (0, 0),
                &[(-66, 8), (-6, 27), (44, 25), (96, 8)],
                skin,
            );
            m.plate(Right, &[(24, -18), (66, -36), (24, 14)], (-3, 3), skin);
            m.plate(Right, &[(3, -66), (56, -96), (3, -84)], (-3, 3), skin);
            m.plate(Right, &[(-3, -66), (-40, -96), (-3, -84)], (-3, 3), skin);
            m.plates(Up, &[(24, 22), (84, -28), (24, -8)], (-10, -5), skin);
            for x in [-1, 1] {
                m.plate(
                    Right,
                    &[(6, 52), (16, 52), (16, 62), (6, 62)],
                    sorted(20 * x, 25 * x),
                    WHITE,
                );
                m.decal(Right, &[(8, 55), (13, 55), (13, 60), (8, 60)], 26 * x, 8);
            }
            // Teeth.
            for x in [-12, 0, 12] {
                m.body(Up, 3, (x, 66), &[(-34, 0), (-18, 7)], WHITE);
            }
        }
        // Guardian: a flying saucer with its green pilot looking out.
        ModelKind::TypeThree => {
            m.body(Up, 6, (0, 0), &[(-30, 40), (-10, 94), (6, 46)], GREY_LIGHT);
            m.body(Up, 6, (0, 0), &[(6, 22), (36, 36), (58, 18)], GREEN);
            for x in [-15, 15] {
                m.eye((x, 36), (28, 38), 11);
                m.body(Up, 3, (x, 0), &[(56, 3), (82, 3)], GREEN);
                m.body(Up, 4, (x, 0), &[(82, 8), (96, 8)], YELLOW);
            }
        }
        // Commander: a giant rubber duck.
        ModelKind::TypeFour => {
            duck(&mut m, YELLOW);
            m.plate(
                Up,
                &[(-17, 50), (17, 50), (11, 92), (-11, 92)],
                (26, 36),
                RED,
            );
        }
        // Commander on the attack: the duck has had enough.
        ModelKind::TypeFourAttack => {
            duck(&mut m, RED);
            m.plate(
                Up,
                &[(-17, 50), (17, 50), (11, 92), (-11, 92)],
                (34, 41),
                YELLOW,
            );
            m.plate(
                Up,
                &[(-15, 48), (15, 48), (9, 80), (-9, 80)],
                (16, 23),
                YELLOW,
            );
            for x in [-1, 1] {
                m.body(Up, 4, (18 * x, 12), &[(64, 11), (96, 0)], WHITE);
            }
        }
        // Pod: the cow everyone is after.
        ModelKind::Linked => {
            m.plate(
                Right,
                &[(-16, -66), (36, -66), (36, 34), (-16, 34)],
                (-28, 28),
                COW,
            );
            for x in [-29, 29] {
                m.decal(Right, &[(4, -52), (30, -46), (26, -20), (0, -26)], x, 8);
                m.decal(Right, &[(-10, -4), (12, -10), (28, 14), (-2, 24)], x, 8);
            }
            m.decal(Up, &[(-20, -30), (12, -36), (18, -4), (-10, 6)], 37, 8);
            m.plate(
                Right,
                &[(14, 38), (52, 38), (52, 68), (14, 68)],
                (-17, 17),
                COW,
            );
            m.plate(
                Right,
                &[(10, 69), (32, 69), (32, 88), (10, 88)],
                (-14, 14),
                PINK,
            );
            for x in [-1, 1] {
                m.decal(
                    Forward,
                    &[(5 * x, 18), (10 * x, 18), (10 * x, 25), (5 * x, 25)],
                    89,
                    5,
                );
                m.decal(
                    Forward,
                    &[(5 * x, 37), (13 * x, 37), (13 * x, 47), (5 * x, 47)],
                    69,
                    8,
                );
                m.body(Up, 4, (14 * x, 50), &[(53, 7), (76, 0)], YELLOW);
                m.plate(
                    Right,
                    &[(36, 46), (46, 46), (42, 58)],
                    sorted(18 * x, 36 * x),
                    PINK,
                );
                for z in [-54, 20] {
                    m.body(Up, 4, (18 * x, z), &[(-66, 11), (-17, 13)], COW);
                }
            }
            m.body(Up, 4, (0, 0), &[(-30, 10), (-17, 18)], PINK);
            m.plate(
                Right,
                &[(34, -68), (28, -68), (-14, -86), (-8, -90)],
                (-2, 2),
                COW,
            );
        }
        // Player missile: a carrot.
        ModelKind::PlayerMissile => {
            m.body(Forward, 6, (0, 0), &[(-56, 24), (-26, 32), (96, 0)], ORANGE);
            m.plates(Up, &[(2, -58), (40, -92), (12, -96)], (-3, 3), GREEN);
            m.plates(Right, &[(2, -58), (40, -92), (12, -96)], (-3, 3), GREEN);
        }
        // Hostile missile: a hot dog with mustard.
        ModelKind::HostileMissileOne => {
            for x in [-20, 20] {
                m.body(Forward, 4, (x, -8), &[(-70, 26), (70, 26)], [14, 6, 6]);
            }
            m.body(
                Forward,
                6,
                (0, 16),
                &[(-94, 9), (-82, 17), (82, 17), (94, 9)],
                RED,
            );
            for (z, x) in [(-60, -6), (-24, 6), (12, -6), (48, 6)] {
                m.decal(
                    Up,
                    &[
                        (x - 5, z - 18),
                        (x + 5, z - 18),
                        (5 - x, z + 18),
                        (-5 - x, z + 18),
                    ],
                    34,
                    14,
                );
            }
        }
        // Heavy hostile missile: a fish.
        ModelKind::HostileMissileTwo => {
            let outline = [(0, -44), (34, -8), (32, 40), (6, 92), (-10, 92), (-30, 30)];
            m.plate(Right, &outline, (-15, 15), MAGENTA);
            m.plate(
                Right,
                &[(4, -46), (46, -94), (-42, -94), (-4, -46)],
                (-4, 4),
                YELLOW,
            );
            m.plate(Right, &[(35, -8), (58, -20), (34, 26)], (-3, 3), YELLOW);
            for x in [-16, 16] {
                m.decal(Right, &[(8, 48), (22, 48), (22, 62), (8, 62)], x, 15);
                m.decal(
                    Right,
                    &[(12, 53), (18, 53), (18, 59), (12, 59)],
                    x + x.signum(),
                    8,
                );
                m.decal(Right, &[(-6, 0), (8, -4), (2, 24)], x, 14);
            }
        }
        // Extra shields: an umbrella.
        ModelKind::Shield => {
            m.body(Up, 6, (0, 0), &[(16, 94), (52, 62), (74, 0)], CYAN);
            m.body(Up, 4, (0, 0), &[(75, 4), (94, 3)], WHITE);
            m.body(Up, 4, (0, 0), &[(-80, 6), (15, 6)], YELLOW);
            m.plate(
                Forward,
                &[(-5, -81), (-5, -92), (32, -92), (32, -81)],
                (-5, 5),
                YELLOW,
            );
            m.plate(
                Forward,
                &[(22, -80), (32, -80), (32, -62), (22, -62)],
                (-5, 5),
                YELLOW,
            );
        }
        // Extra missiles: a crate of carrots.
        ModelKind::Ammo => {
            m.plate(
                Forward,
                &[(-70, -70), (70, -70), (70, 0), (-70, 0)],
                (-34, 34),
                [14, 6, 6],
            );
            for z in [-35, 35] {
                m.decal(
                    Forward,
                    &[(-60, -40), (60, -40), (60, -30), (-60, -30)],
                    z,
                    8,
                );
            }
            for x in [-44, 0, 44] {
                m.body(Up, 4, (x, 0), &[(1, 22), (36, 25)], ORANGE);
                m.body(Up, 4, (x, 0), &[(37, 5), (88, 20)], GREEN);
            }
        }
        // Extra thrust: strong coffee.
        ModelKind::Boost => {
            m.body(Up, 6, (-12, 0), &[(-70, 46), (24, 54)], [15, 15, 7]);
            let coffee: Vec<_> = (0..6)
                .map(|i| {
                    let angle = std::f64::consts::TAU * (f64::from(i) + 0.5) / 6.0;
                    (
                        (44.0 * angle.cos()) as i16 - 12,
                        (44.0 * angle.sin()) as i16,
                    )
                })
                .collect();
            m.decal(Up, &coffee, 25, 6);
            m.plate(
                Forward,
                &[(34, 0), (78, 0), (78, 12), (34, 12)],
                (-7, 7),
                WHITE,
            );
            m.plate(
                Forward,
                &[(66, -37), (78, -37), (78, -1), (66, -1)],
                (-7, 7),
                WHITE,
            );
            m.plate(
                Forward,
                &[(30, -50), (78, -50), (78, -38), (30, -38)],
                (-7, 7),
                WHITE,
            );
            for x in [-30, 4] {
                m.plate(
                    Forward,
                    &[(x - 4, 36), (x + 4, 36), (x + 14, 62), (x + 6, 62)],
                    (-3, 3),
                    GREY,
                );
                m.plate(
                    Forward,
                    &[(x + 6, 63), (x + 14, 63), (x + 4, 92), (x - 4, 92)],
                    (-3, 3),
                    GREY,
                );
            }
        }
        // Extra fire power: a chilli pepper.
        ModelKind::Gun => {
            m.body(
                Up,
                6,
                (0, 0),
                &[(-94, 0), (-40, 14), (24, 25), (48, 16)],
                RED,
            );
            m.body(Up, 6, (0, 0), &[(49, 20), (58, 7)], GREEN);
            m.plate(
                Forward,
                &[(-5, 59), (5, 59), (22, 92), (12, 94)],
                (-5, 5),
                GREEN,
            );
        }
        // The player's ship on the level screen: a winged teapot.
        ModelKind::LevelSelector => {
            m.body(Up, 6, (0, 0), &[(-46, 34), (-8, 54), (28, 34)], [15, 7, 7]);
            m.body(Up, 6, (0, 0), &[(29, 36), (42, 14)], BLUE);
            m.body(Up, 4, (0, 0), &[(43, 10), (58, 10)], RED);
            m.plate(
                Right,
                &[(-24, 50), (4, 54), (44, 92), (32, 96)],
                (-8, 8),
                [15, 7, 7],
            );
            m.plate(
                Right,
                &[(22, -40), (22, -88), (10, -88), (10, -48)],
                (-6, 6),
                BLUE,
            );
            m.plate(
                Right,
                &[(9, -76), (9, -88), (-26, -80), (-26, -68)],
                (-6, 6),
                BLUE,
            );
            m.plate(
                Right,
                &[(-27, -48), (-27, -80), (-37, -76), (-37, -44)],
                (-6, 6),
                BLUE,
            );
            m.plates(
                Up,
                &[(50, 20), (97, -34), (90, -62), (50, -22)],
                (-10, -4),
                CYAN,
            );
        }
    }
    m.0
}

fn sorted(a: i16, b: i16) -> (i16, i16) {
    (a.min(b), a.max(b))
}

/// The duck without its beak.
fn duck(m: &mut Builder, feathers: Shades) {
    use Axis::{Right, Up};
    m.body(Up, 6, (0, -20), &[(-56, 40), (-22, 66), (6, 46)], feathers);
    m.plate(
        Right,
        &[(-20, -80), (28, -97), (4, -66)],
        (-16, 16),
        feathers,
    );
    m.body(Up, 6, (0, 16), &[(7, 24), (34, 38), (62, 20)], feathers);
    for x in [-17, 17] {
        m.eye((x, 48), (42, 52), 9);
    }
    m.plates(
        Up,
        &[(60, 10), (82, -30), (74, -62), (58, -30)],
        (-18, -8),
        feathers,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spatial::{trace_classic_model_queue, trace_explosion_queue};
    use netwars_spatial::{Basis, Flight, Vec3};

    #[test]
    fn models_fit_the_renderer_and_the_original_size() {
        for kind in KINDS {
            let model = model(kind);
            assert!(
                model.vertices.len() <= crate::spatial::MAX_MODEL_VERTICES,
                "{kind:?}"
            );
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
        let mut worst: f64 = 0.0;
        for kind in KINDS {
            // Rounded corners and depth sorting by face cost the DOS models 3-5%.
            let wrong = wrong_pixels(model(kind));
            println!("{kind:?}: {wrong:.1}%");
            worst = worst.max(wrong);
        }
        assert!(worst < 10.0, "{worst:.1}% of pixels are wrong");
        let mut inside_out = model(ModelKind::Linked).clone();
        for face in &mut inside_out.faces {
            face.vertices.reverse();
        }
        assert!(wrong_pixels(&inside_out) > 30.0);
    }

    #[test]
    fn explosion_fragments_fly_out_from_the_ship() {
        let pos = Vec3 {
            x: 0,
            y: 0,
            z: 6000 * 65536,
        };
        let reach = |age| {
            let fragments =
                trace_explosion_queue(&Flight::default(), pos, age, explosion_directions());
            assert_eq!(fragments.len(), 38, "age {age}");
            fragments
                .iter()
                .map(|f| f64::from(f.points[0].0).hypot(f64::from(f.points[0].1)))
                .fold(0.0, f64::max)
        };
        assert!(reach(1) < 10.0);
        assert!((30.0..80.0).contains(&reach(8)));
        assert!((90.0..180.0).contains(&reach(20)));
    }

    #[test]
    fn every_kind_has_its_own_model() {
        for (i, &a) in KINDS.iter().enumerate() {
            assert_eq!(a as usize, i);
            assert!(KINDS[..i].iter().all(|&b| model(a) != model(b)), "{a:?}");
        }
    }

    #[test]
    fn explosion_directions_are_balanced() {
        for count in [12, 38] {
            let mut sum = [0i32; 3];
            for d in &explosion_directions()[..count] {
                let v = [d.x, d.y, d.z].map(i32::from);
                let length = f64::from(v.iter().map(|c| c * c).sum::<i32>()).sqrt();
                assert!((length - 19.5).abs() < 1.0);
                sum = std::array::from_fn(|i| sum[i] + v[i]);
            }
            assert!(
                sum.iter().all(|c| c.abs() < 20 * count as i32 / 6),
                "{count}: {sum:?}"
            );
        }
    }
}
