//! Enhanced deep-space celestial skybox: spiral galaxies, nebulae, clusters, and pulsars.
//!
//! Entirely in `modern/` — renders behind active gameplay with full 3-axis
//! view-basis projection (pitch, yaw, and roll).

use crate::properties::{LOGICAL_HEIGHT, LOGICAL_WIDTH};
use netwars_client::draw::{Color, Point2D, RenderBuffer};
use netwars_spatial::Basis;

/// Deep-space celestial backdrop manager.
#[derive(Clone, Debug)]
pub struct Skybox60 {
    galaxy_points: Vec<(f32, f32, f32, Color, f32)>, // (x, y, z, color, size)
    galaxy_filaments: Vec<(usize, usize, Color)>,
    nebula_clouds: Vec<NebulaCloud>,
    cluster_stars: Vec<(f32, f32, f32, Color)>,
    pulsar_dir: (f32, f32, f32),
}

#[derive(Clone, Debug)]
struct NebulaCloud {
    vertices: Vec<(f32, f32, f32)>,
    color: Color,
    stars: Vec<(f32, f32, f32, Color)>,
}

fn normalize(x: f32, y: f32, z: f32) -> (f32, f32, f32) {
    let len = (x * x + y * y + z * z).sqrt();
    if len > 1e-6 {
        (x / len, y / len, z / len)
    } else {
        (0.0, 0.0, 1.0)
    }
}

/// Compute two orthogonal tangent vectors perpendicular to a normal vector.
fn tangents(n: (f32, f32, f32)) -> ((f32, f32, f32), (f32, f32, f32)) {
    let up = if n.1.abs() < 0.9 {
        (0.0, 1.0, 0.0)
    } else {
        (1.0, 0.0, 0.0)
    };
    // t1 = up x n
    let t1 = normalize(
        up.1 * n.2 - up.2 * n.1,
        up.2 * n.0 - up.0 * n.2,
        up.0 * n.1 - up.1 * n.0,
    );
    // t2 = n x t1
    let t2 = normalize(
        n.1 * t1.2 - n.2 * t1.1,
        n.2 * t1.0 - n.0 * t1.2,
        n.0 * t1.1 - n.1 * t1.0,
    );
    (t1, t2)
}

impl Default for Skybox60 {
    fn default() -> Self {
        Self::new()
    }
}

impl Skybox60 {
    /// Initialize celestial skybox with procedural astronomical structures.
    pub fn new() -> Self {
        let mut skybox = Self {
            galaxy_points: Vec::new(),
            galaxy_filaments: Vec::new(),
            nebula_clouds: Vec::new(),
            cluster_stars: Vec::new(),
            pulsar_dir: normalize(0.72, -0.48, 0.50),
        };
        skybox.build_galaxy();
        skybox.build_nebulae();
        skybox.build_cluster();
        skybox
    }

    /// Construct a grand-design spiral galaxy with 2 logarithmic arms and dense core.
    fn build_galaxy(&mut self) {
        // Galaxy center on celestial sphere
        let center = normalize(0.42, 0.38, 0.82);
        let (t1, t2) = tangents(center);

        // Core bright nucleus
        self.galaxy_points
            .push((center.0, center.1, center.2, Color::WHITE, 2.5));

        // Core rings (concentric halos)
        for ring in 1..=3 {
            let radius = ring as f32 * 0.022;
            let segments = 12;
            let start_idx = self.galaxy_points.len();
            for s in 0..segments {
                let angle = std::f32::consts::TAU * s as f32 / segments as f32;
                let u = angle.cos() * radius;
                let v = angle.sin() * radius * 0.65; // Inclined ellipse
                let p = normalize(
                    center.0 + u * t1.0 + v * t2.0,
                    center.1 + u * t1.1 + v * t2.1,
                    center.2 + u * t1.2 + v * t2.2,
                );
                let core_color = Color::rgba(1.0, 0.92, 0.65, 0.75 - ring as f32 * 0.15);
                self.galaxy_points.push((p.0, p.1, p.2, core_color, 1.2));
            }
            for s in 0..segments {
                self.galaxy_filaments.push((
                    start_idx + s,
                    start_idx + (s + 1) % segments,
                    Color::rgba(1.0, 0.85, 0.45, 0.35),
                ));
            }
        }

        // Two logarithmic spiral arms: r = a * exp(b * theta)
        let a = 0.035;
        let b = 0.18;
        let steps = 28;
        for arm in 0..2 {
            let arm_offset = arm as f32 * std::f32::consts::PI;
            let mut prev_idx: Option<usize> = None;
            for i in 0..steps {
                let theta = 0.4 + (i as f32 / steps as f32) * 8.5;
                let r = a * (b * theta).exp();
                let angle = theta + arm_offset;
                let u = angle.cos() * r;
                let v = angle.sin() * r * 0.65; // Viewed at inclination
                let p = normalize(
                    center.0 + u * t1.0 + v * t2.0,
                    center.1 + u * t1.1 + v * t2.1,
                    center.2 + u * t1.2 + v * t2.2,
                );

                // Arm color gradient: warm gold at inner arm, cyan/violet at outer arms
                let t = i as f32 / steps as f32;
                let arm_color = if t < 0.35 {
                    Color::rgba(1.0, 0.88, 0.50, 0.80)
                } else if t < 0.7 {
                    Color::rgba(0.25, 0.85, 1.0, 0.75)
                } else {
                    Color::rgba(0.78, 0.38, 0.95, 0.70)
                };

                let cur_idx = self.galaxy_points.len();
                self.galaxy_points.push((
                    p.0,
                    p.1,
                    p.2,
                    arm_color,
                    if i % 3 == 0 { 1.8 } else { 1.2 },
                ));
                if let Some(prev) = prev_idx {
                    self.galaxy_filaments
                        .push((prev, cur_idx, Color::rgba(0.2, 0.6, 0.8, 0.35)));
                }
                prev_idx = Some(cur_idx);

                // Star dust particles surrounding the spiral arms
                if i % 2 == 0 {
                    let scatter = 0.015 * (1.0 + t);
                    let su = u + ((i * 7 + arm * 13) % 5) as f32 * 0.005 - scatter;
                    let sv = v + ((i * 11 + arm * 17) % 7) as f32 * 0.005 - scatter;
                    let sp = normalize(
                        center.0 + su * t1.0 + sv * t2.0,
                        center.1 + su * t1.1 + sv * t2.1,
                        center.2 + su * t1.2 + sv * t2.2,
                    );
                    self.galaxy_points.push((
                        sp.0,
                        sp.1,
                        sp.2,
                        Color::rgba(0.5, 0.8, 1.0, 0.55),
                        1.0,
                    ));
                }
            }
        }
    }

    /// Construct glowing emission and reflection nebulae clouds.
    fn build_nebulae(&mut self) {
        // Nebula 1: The Carina Veil (Deep Magenta & Ruby Emission Cloud)
        let n1_center = normalize(-0.65, 0.45, 0.61);
        let (t1, t2) = tangents(n1_center);
        let poly_coords: [(f32, f32); 7] = [
            (-0.16, -0.08),
            (-0.10, 0.12),
            (0.04, 0.18),
            (0.18, 0.10),
            (0.20, -0.06),
            (0.06, -0.15),
            (-0.08, -0.14),
        ];
        let mut poly1 = Vec::new();
        for &(u, v) in &poly_coords {
            poly1.push(normalize(
                n1_center.0 + u * t1.0 + v * t2.0,
                n1_center.1 + u * t1.1 + v * t2.1,
                n1_center.2 + u * t1.2 + v * t2.2,
            ));
        }
        let mut n1_stars = Vec::new();
        for i in 0..16 {
            let u = (((i * 17) % 25) as f32 / 25.0 - 0.5) * 0.28;
            let v = (((i * 31) % 25) as f32 / 25.0 - 0.5) * 0.24;
            let p = normalize(
                n1_center.0 + u * t1.0 + v * t2.0,
                n1_center.1 + u * t1.1 + v * t2.1,
                n1_center.2 + u * t1.2 + v * t2.2,
            );
            n1_stars.push((p.0, p.1, p.2, Color::rgba(1.0, 0.6, 0.9, 0.75)));
        }
        self.nebula_clouds.push(NebulaCloud {
            vertices: poly1,
            color: Color::rgba(0.75, 0.12, 0.50, 0.20),
            stars: n1_stars,
        });

        // Nebula 2: The Cygnus Loop (Teal & Emerald Reflection Cloud)
        let n2_center = normalize(-0.50, -0.40, 0.77);
        let (nt1, nt2) = tangents(n2_center);
        let poly2_coords: [(f32, f32); 6] = [
            (-0.14, 0.05),
            (-0.02, 0.15),
            (0.15, 0.12),
            (0.18, -0.05),
            (0.05, -0.14),
            (-0.10, -0.10),
        ];
        let mut poly2 = Vec::new();
        for &(u, v) in &poly2_coords {
            poly2.push(normalize(
                n2_center.0 + u * nt1.0 + v * nt2.0,
                n2_center.1 + u * nt1.1 + v * nt2.1,
                n2_center.2 + u * nt1.2 + v * nt2.2,
            ));
        }
        let mut n2_stars = Vec::new();
        for i in 0..14 {
            let u = (((i * 19) % 23) as f32 / 23.0 - 0.5) * 0.25;
            let v = (((i * 29) % 23) as f32 / 23.0 - 0.5) * 0.22;
            let p = normalize(
                n2_center.0 + u * nt1.0 + v * nt2.0,
                n2_center.1 + u * nt1.1 + v * nt2.1,
                n2_center.2 + u * nt1.2 + v * nt2.2,
            );
            n2_stars.push((p.0, p.1, p.2, Color::rgba(0.3, 0.95, 0.85, 0.75)));
        }
        self.nebula_clouds.push(NebulaCloud {
            vertices: poly2,
            color: Color::rgba(0.08, 0.65, 0.70, 0.18),
            stars: n2_stars,
        });
    }

    /// Construct a dense globular star cluster with 50+ stars.
    fn build_cluster(&mut self) {
        let center = normalize(-0.35, -0.68, 0.64);
        let (t1, t2) = tangents(center);

        for i in 0..52 {
            let seed = ((i as u32).wrapping_mul(2_654_435_761) >> 8) as f32 / 16_777_216.0;
            let angle = seed * std::f32::consts::TAU;
            let r = (seed.sqrt()) * 0.09; // Clustered tightly toward center
            let u = angle.cos() * r;
            let v = angle.sin() * r;
            let p = normalize(
                center.0 + u * t1.0 + v * t2.0,
                center.1 + u * t1.1 + v * t2.1,
                center.2 + u * t1.2 + v * t2.2,
            );
            let color = if i % 4 == 0 {
                Color::rgba(1.0, 0.95, 0.8, 0.85)
            } else if i % 2 == 0 {
                Color::rgba(0.6, 0.85, 1.0, 0.80)
            } else {
                Color::rgba(0.4, 0.75, 1.0, 0.70)
            };
            self.cluster_stars.push((p.0, p.1, p.2, color));
        }
    }

    /// Project a celestial 3D unit direction vector onto the logical viewport.
    fn project(
        &self,
        pos: (f32, f32, f32),
        f: (f32, f32, f32),
        r: (f32, f32, f32),
        u: (f32, f32, f32),
    ) -> Option<Point2D> {
        let vx = pos.0 * r.0 + pos.1 * r.1 + pos.2 * r.2;
        let vy = pos.0 * u.0 + pos.1 * u.1 + pos.2 * u.2;
        let vz = pos.0 * f.0 + pos.1 * f.1 + pos.2 * f.2;

        if vz > 0.05 {
            let cx = LOGICAL_WIDTH * 0.5;
            let cy = LOGICAL_HEIGHT * 0.5;
            let focal = 320.0;
            let sx = cx + (vx / vz) * focal;
            let sy = cy - (vy / vz) * focal;
            if (-80.0..=LOGICAL_WIDTH + 80.0).contains(&sx)
                && (-80.0..=LOGICAL_HEIGHT + 80.0).contains(&sy)
            {
                return Some(Point2D::new(sx, sy));
            }
        }
        None
    }

    /// Render all celestial bodies onto the render buffer using the player's 3D orientation basis.
    pub fn render(&self, buffer: &mut RenderBuffer, basis: Basis, clock_sec: f32) {
        let f = (
            basis.forward.x as f32 / 16384.0,
            basis.forward.y as f32 / 16384.0,
            basis.forward.z as f32 / 16384.0,
        );
        let r = (
            basis.right.x as f32 / 16384.0,
            basis.right.y as f32 / 16384.0,
            basis.right.z as f32 / 16384.0,
        );
        let u = (
            basis.up.x as f32 / 16384.0,
            basis.up.y as f32 / 16384.0,
            basis.up.z as f32 / 16384.0,
        );

        // 1. Nebulae clouds (rendered first as soft background gas volumes)
        for cloud in &self.nebula_clouds {
            let mut screen_pts = Vec::with_capacity(cloud.vertices.len());
            let mut all_visible = true;
            for &v in &cloud.vertices {
                if let Some(pt) = self.project(v, f, r, u) {
                    screen_pts.push(pt);
                } else {
                    all_visible = false;
                    break;
                }
            }
            if all_visible && screen_pts.len() >= 3 {
                buffer.add_polygon(screen_pts, cloud.color);
            }
            for &(sx, sy, sz, color) in &cloud.stars {
                if let Some(pt) = self.project((sx, sy, sz), f, r, u) {
                    buffer.add_circle(pt, 1.2, color, true);
                }
            }
        }

        // 2. Spiral Galaxy: Filaments & luminous dust knots
        let projected_galaxy: Vec<Option<Point2D>> = self
            .galaxy_points
            .iter()
            .map(|&(gx, gy, gz, _, _)| self.project((gx, gy, gz), f, r, u))
            .collect();

        for &(a, b, color) in &self.galaxy_filaments {
            if let (Some(pa), Some(pb)) = (projected_galaxy[a], projected_galaxy[b]) {
                buffer.add_line(pa, pb, color, 1.0);
            }
        }

        for (i, &pt_opt) in projected_galaxy.iter().enumerate() {
            if let Some(pt) = pt_opt {
                let (_, _, _, color, size) = self.galaxy_points[i];
                buffer.add_circle(pt, size, color, true);
            }
        }

        // 3. Globular Star Cluster
        for &(cx, cy, cz, color) in &self.cluster_stars {
            if let Some(pt) = self.project((cx, cy, cz), f, r, u) {
                buffer.add_circle(pt, 1.2, color, true);
            }
        }

        // 4. Vela Pulsar: Fast spinning beacon with relativistic radiation jets
        if let Some(pt) = self.project(self.pulsar_dir, f, r, u) {
            let pulse = (clock_sec * 8.0).sin().abs() * 0.4 + 0.6;
            let pulsar_color = Color::rgba(0.9, 0.95, 1.0, pulse);
            buffer.add_circle(pt, 2.0 * pulse, pulsar_color, true);

            // Relativistic jet beams
            let jet_len = 16.0;
            let jet_angle = clock_sec * 3.5;
            let (js, jc) = jet_angle.sin_cos();
            let jet1 = Point2D::new(pt.x + jc * jet_len, pt.y + js * jet_len);
            let jet2 = Point2D::new(pt.x - jc * jet_len, pt.y - js * jet_len);
            buffer.add_line(jet1, jet2, Color::rgba(0.4, 0.8, 1.0, 0.65 * pulse), 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skybox_initializes_and_renders_without_panicking() {
        let skybox = Skybox60::new();
        let mut buffer = RenderBuffer::new();
        skybox.render(&mut buffer, Basis::default(), 1.0);
        assert!(!buffer.commands.is_empty());
    }

    #[test]
    fn skybox_rotates_with_orientation_basis() {
        let skybox = Skybox60::new();
        let mut buffer1 = RenderBuffer::new();
        let mut buffer2 = RenderBuffer::new();

        // Standard forward orientation
        skybox.render(&mut buffer1, Basis::default(), 0.0);

        // Basis slightly rotated by pitch/yaw
        let rotated = Basis {
            forward: netwars_spatial::Axis3 {
                x: 3000,
                y: 2000,
                z: 15968,
            },
            right: netwars_spatial::Axis3 {
                x: 16104,
                y: 0,
                z: -3025,
            },
            up: netwars_spatial::Axis3 {
                x: -370,
                y: 16260,
                z: -1966,
            },
        };
        skybox.render(&mut buffer2, rotated, 0.0);

        assert!(!buffer1.commands.is_empty());
        assert!(!buffer2.commands.is_empty());
        assert_ne!(buffer1.commands, buffer2.commands);
    }
}
