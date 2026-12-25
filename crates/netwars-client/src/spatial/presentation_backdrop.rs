//! Mission and practice backdrop, directional starfield, and preview landmarks.
use super::*;

impl FlightScene {
    pub(super) fn render_backdrop(&self, world: &mut WorldRender<'_, '_>) {
        let vp = world.vp;
        let buffer = &mut *world.buffer;
        let view_state = world.view_state;
        let camera = world.camera;
        if self.mode != EncounterMode::Mission {
            for &(a, b) in &self.render.mesh.edges {
                let p = transform(self.render.mesh.vertices[a], view_state.basis);
                let q = transform(self.render.mesh.vertices[b], view_state.basis);
                line(&camera, vp, buffer, p, q, Color::CYAN);
            }
        }
        if self.mode == EncounterMode::Mission {
            // DOS backdrop is directional: translation does not cause parallax.
            let star_count = if self.render.wireframe {
                64
            } else {
                STAR_DIRECTIONS.len()
            };
            for (i, star) in STAR_DIRECTIONS.iter().copied().take(star_count).enumerate() {
                if let Some((x, y)) = project_star(view_state.basis, star) {
                    if self.render.smooth_geometry {
                        let offset = smooth_star_offset(view_state.basis, star);
                        draw_smooth_star((x, y), offset, i as i16, vp, buffer);
                    } else {
                        draw_classic_star(x, y, i as i16, vp, buffer);
                    }
                }
            }
        } else {
            // Practice landmarks are a preview lattice, not DOS geometry.
            for landmark in landmarks(view_state.pos) {
                let center = relative_point(landmark, view_state.pos);
                for axis in 0..3 {
                    let mut a = center;
                    let mut b = center;
                    match axis {
                        0 => {
                            a.x -= 120.0;
                            b.x += 120.0;
                        }
                        1 => {
                            a.y -= 120.0;
                            b.y += 120.0;
                        }
                        _ => {
                            a.z -= 120.0;
                            b.z += 120.0;
                        }
                    }
                    line(&camera, vp, buffer, a, b, Color::DARK_GREEN);
                }
                let size = 80.0;
                for axis in 0..3 {
                    for sign_a in [-1.0, 1.0] {
                        for sign_b in [-1.0, 1.0] {
                            let mut a = [center.x, center.y, center.z];
                            let mut b = a;
                            a[axis] -= size;
                            b[axis] += size;
                            a[(axis + 1) % 3] += sign_a * size;
                            b[(axis + 1) % 3] += sign_a * size;
                            a[(axis + 2) % 3] += sign_b * size;
                            b[(axis + 2) % 3] += sign_b * size;
                            line(
                                &camera,
                                vp,
                                buffer,
                                Point3D::new(a[0], a[1], a[2]),
                                Point3D::new(b[0], b[1], b[2]),
                                Color::DARK_GREEN,
                            );
                        }
                    }
                }
            }
        }
    }
}
