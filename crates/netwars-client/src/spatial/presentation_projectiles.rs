//! Mission and practice projectile and bullet presentation.
use super::*;

impl FlightScene {
    pub(super) fn render_shots(&self, world: &mut WorldRender<'_, '_>) {
        let vp = world.vp;
        let buffer = &mut *world.buffer;
        let view_state = world.view_state;
        let camera = world.camera;
        let visual = world.visual;
        let faces = &mut world.faces;
        if self.mode == EncounterMode::Mission {
            let queue = if self.render.smooth_geometry {
                queue_projectile_smooth
            } else {
                queue_projectile
            };
            let player_shots =
                visual.map_or(&self.presentation.player_shot_display, |v| &v.player_shots);
            let hostile_shots = visual.map_or(&self.presentation.hostile_shot_display, |v| {
                &v.hostile_shots
            });
            for (i, shot) in player_shots.iter().enumerate() {
                if let Some(&(pos, ttl)) = shot.as_ref() {
                    queue(view_state, pos, ttl, vp, faces, i as u8);
                }
            }
            for (i, shot) in hostile_shots.iter().enumerate() {
                if let Some(&(pos, ttl)) = shot.as_ref() {
                    queue(view_state, pos, ttl, vp, faces, 80 + i as u8);
                }
            }
        } else {
            for bullet in self.bullets.iter().filter(|b| b.remaining > 0) {
                let p = relative_point(bullet.shot.pos, view_state.pos);
                let f = direction(bullet.shot.basis.forward);
                let q = Point3D::new(p.x - 65.0 * f.x, p.y - 65.0 * f.y, p.z - 65.0 * f.z);
                line(&camera, vp, buffer, p, q, Color::YELLOW);
            }
            for bullet in self.hostile_shots.iter().filter(|b| b.ttl > 0) {
                let p = relative_point(bullet.shot.pos, view_state.pos);
                let f = direction(bullet.shot.basis.forward);
                let q = Point3D::new(p.x - 100.0 * f.x, p.y - 100.0 * f.y, p.z - 100.0 * f.z);
                line(&camera, vp, buffer, p, q, Color::rgb(1.0, 0.45, 0.05));
            }
        }
    }
}
