//! Render-only snapshots and interpolation.
use super::*;

/// A render-only snapshot. It never participates in simulation or collisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisualFrame {
    pub(super) ticks: u64,
    pub(super) stage: i16,
    pub(super) state: Flight,
    pub(super) enemies: [Enemy; 8],
    pub(super) linked: [Enemy; 6],
    pub(super) missiles: [Missile; MISSILE_CAPACITY],
    pub(super) hostile_missiles: [Missile; MISSILE_CAPACITY],
    pub(super) pickup: Enemy,
    pub(super) player_shots: [Option<(Vec3, i16)>; LOCAL_PROJECTILES],
    pub(super) hostile_shots: [Option<(Vec3, i16)>; HOSTILE_CAPACITY],
    pub(super) explosion_ages: Option<ExplosionAges>,
}

/// World directions through the middle of the view and from there to its edges.
/// The view point `(x, y)`, each from -1 to 1 with y down, looks along
/// `center + x * right_edge + y * bottom_edge`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewRays {
    pub center: [f32; 3],
    pub right_edge: [f32; 3],
    pub bottom_edge: [f32; 3],
}

impl FlightScene {
    /// View rays of the frame drawn by `render`, or by `render_interpolated_at`
    /// when given the same previous frame and fraction.
    pub fn view_rays(&self, interpolation: Option<(VisualFrame, f64)>) -> ViewRays {
        let mission = self.mode == EncounterMode::Mission;
        let basis = match interpolation {
            _ if !mission || self.ticks == 0 => self.state.basis,
            Some((previous, fraction)) => {
                VisualFrame::between(previous, self.visual_frame(), fraction)
                    .state
                    .basis
            }
            None => self.presentation.display_state.basis,
        };
        let axis = |a: Axis3| [a.x, a.y, a.z].map(|v| f32::from(v) / 16384.0);
        let (forward, right, up) = (axis(basis.forward), axis(basis.right), axis(basis.up));
        let mix = |a: f32, b: f32| std::array::from_fn(|i| forward[i] * a + up[i] * b);
        if mission {
            // Inverse of the DOS star projection: 512 and 384 units, screen y along up.
            return ViewRays {
                center: forward,
                right_edge: right.map(|v| v * 320.0 / 512.0),
                bottom_edge: up.map(|v| v * 175.0 / 384.0),
            };
        }
        // The practice chase camera looks 600 units ahead and 180 down.
        let (ahead, below) = (600.0f32, 180.0f32);
        let length = ahead.hypot(below);
        let scale = 30.0f32.to_radians().tan();
        ViewRays {
            center: mix(ahead / length, -below / length),
            right_edge: right.map(|v| v * scale * 640.0 / 350.0),
            bottom_edge: mix(-below / length * scale, -ahead / length * scale),
        }
    }
}

fn visual_lerp_i64(old: i64, new: i64, fraction: f64) -> i64 {
    let delta = new.wrapping_sub(old);
    old.wrapping_add((delta as f64 * fraction).round() as i64)
}

fn visual_lerp_vec(old: Vec3, new: Vec3, fraction: f64) -> Vec3 {
    // New spawns and resets must not streak across the world.
    if [
        new.x.wrapping_sub(old.x),
        new.y.wrapping_sub(old.y),
        new.z.wrapping_sub(old.z),
    ]
    .into_iter()
    .any(|delta| delta.unsigned_abs() > 16_384 * 65_536)
    {
        return new;
    }
    Vec3 {
        x: visual_lerp_i64(old.x, new.x, fraction),
        y: visual_lerp_i64(old.y, new.y, fraction),
        z: visual_lerp_i64(old.z, new.z, fraction),
    }
}

fn visual_lerp_axis(old: Axis3, new: Axis3, fraction: f64) -> Axis3 {
    let component = |a: i16, b: i16| {
        (f64::from(a) + f64::from(i32::from(b) - i32::from(a)) * fraction).round() as i16
    };
    Axis3 {
        x: component(old.x, new.x),
        y: component(old.y, new.y),
        z: component(old.z, new.z),
    }
}

fn visual_lerp_basis(old: Basis, new: Basis, fraction: f64) -> Basis {
    Basis {
        forward: visual_lerp_axis(old.forward, new.forward, fraction),
        right: visual_lerp_axis(old.right, new.right, fraction),
        up: visual_lerp_axis(old.up, new.up, fraction),
    }
}

fn visual_lerp_body(old: Enemy, current: &mut Enemy, fraction: f64) {
    if old.active > 0 && old.active == current.active && old.phase == current.phase {
        current.pos = visual_lerp_vec(old.pos, current.pos, fraction);
        current.basis = visual_lerp_basis(old.basis, current.basis, fraction);
    }
}

fn visual_lerp_shot(old: Option<(Vec3, i16)>, current: &mut Option<(Vec3, i16)>, fraction: f64) {
    if let (Some((old_pos, old_ttl)), Some((pos, ttl))) = (old, current) {
        if old_ttl > 0 && *ttl >= 0 && (*ttl == old_ttl || ttl.checked_add(1) == Some(old_ttl)) {
            *pos = visual_lerp_vec(old_pos, *pos, fraction);
        }
    }
}

impl VisualFrame {
    pub(super) fn between(previous: Self, mut current: Self, fraction: f64) -> Self {
        if previous.ticks == 0
            || previous.stage != current.stage
            || previous.ticks.wrapping_add(1) != current.ticks
        {
            return current;
        }
        let fraction = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            1.0
        };
        current.state.pos = visual_lerp_vec(previous.state.pos, current.state.pos, fraction);
        current.state.basis =
            visual_lerp_basis(previous.state.basis, current.state.basis, fraction);
        for (old, current) in previous.enemies.into_iter().zip(&mut current.enemies) {
            visual_lerp_body(old, current, fraction);
        }
        for (old, current) in previous.linked.into_iter().zip(&mut current.linked) {
            visual_lerp_body(old, current, fraction);
        }
        for (old, current) in previous.missiles.into_iter().zip(&mut current.missiles) {
            visual_lerp_body(old, current, fraction);
        }
        for (old, current) in previous
            .hostile_missiles
            .into_iter()
            .zip(&mut current.hostile_missiles)
        {
            visual_lerp_body(old, current, fraction);
        }
        visual_lerp_body(previous.pickup, &mut current.pickup, fraction);
        if let (Some(old), Some(new)) = (previous.explosion_ages, &mut current.explosion_ages) {
            let lerp = |a: u32, b: &mut u32| {
                if *b >= a && *b - a <= 2 * 65_536 {
                    *b = a + (f64::from(*b - a) * fraction).round() as u32;
                }
            };
            for (i, value) in new.enemies.iter_mut().enumerate() {
                if previous.enemies[i].phase == -1 && current.enemies[i].phase == -1 {
                    lerp(old.enemies[i], value);
                }
            }
            for (i, value) in new.linked.iter_mut().enumerate() {
                if previous.linked[i].phase == -1 && current.linked[i].phase == -1 {
                    lerp(old.linked[i], value);
                }
            }
            for (i, value) in new.missiles.iter_mut().enumerate() {
                if previous.missiles[i].phase == -1 && current.missiles[i].phase == -1 {
                    lerp(old.missiles[i], value);
                }
            }
            for (i, value) in new.hostile_missiles.iter_mut().enumerate() {
                if previous.hostile_missiles[i].phase == -1
                    && current.hostile_missiles[i].phase == -1
                {
                    lerp(old.hostile_missiles[i], value);
                }
            }
            if previous.pickup.active < 0 && current.pickup.active < 0 {
                lerp(old.pickup, &mut new.pickup);
            }
        }
        for (old, current) in previous
            .player_shots
            .into_iter()
            .zip(&mut current.player_shots)
        {
            visual_lerp_shot(old, current, fraction);
        }
        for (old, current) in previous
            .hostile_shots
            .into_iter()
            .zip(&mut current.hostile_shots)
        {
            visual_lerp_shot(old, current, fraction);
        }
        current
    }
}

#[cfg(test)]
mod visual_interpolation_tests {
    use super::*;

    #[test]
    fn smooth_projection_preserves_fractional_motion_and_tracks_original() {
        let observer = Flight::default();
        let vp = Viewport::new(640.0, 350.0);
        let position = Vec3 {
            x: 0,
            y: 0,
            z: 4000 * 65536,
        };
        let vertex = [120, 80, 40];
        for exponent in [0, 1] {
            let view = netwars_spatial::model_view(&observer, position, Basis::default(), exponent);
            let original = netwars_spatial::model_vertex(
                &view,
                Axis3 {
                    x: vertex[0],
                    y: vertex[1],
                    z: vertex[2],
                },
                exponent,
            )
            .unwrap();
            let a =
                smooth_model_vertex(&observer, position, Basis::default(), vertex, exponent, &vp)
                    .unwrap();
            assert!((a.x - 320.0 - f32::from(original.x)).abs() < 2.0);
            assert!((a.y - 175.0 - f32::from(original.y)).abs() < 2.0);
            let moved = Vec3 {
                x: position.x + 65536 / 2,
                ..position
            };
            let b = smooth_model_vertex(&observer, moved, Basis::default(), vertex, exponent, &vp)
                .unwrap();
            assert!(b.x > a.x && b.x - a.x < 1.0);
        }
    }

    fn turned() -> Basis {
        // Yaw, pitch and roll together, so a flipped or swapped axis shows.
        let (yaw, pitch, roll) = (0.4f64, 0.3f64, 0.5f64);
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();
        let axis = |v: [f64; 3]| {
            let [x, y, z] = v.map(|c| (c * 16384.0).round() as i16);
            Axis3 { x, y, z }
        };
        let (right, up) = ([cy, 0.0, -sy], [-sy * sp, cp, -cy * sp]);
        Basis {
            forward: axis([sy * cp, sp, cy * cp]),
            right: axis(std::array::from_fn(|i| right[i] * cr + up[i] * sr)),
            up: axis(std::array::from_fn(|i| up[i] * cr - right[i] * sr)),
        }
    }

    fn along(rays: ViewRays, x: f32, y: f32) -> [f32; 3] {
        let v: [f32; 3] = std::array::from_fn(|i| {
            rays.center[i] + x * rays.right_edge[i] + y * rays.bottom_edge[i]
        });
        let length = v.iter().map(|c| c * c).sum::<f32>().sqrt();
        v.map(|c| c / length)
    }

    #[test]
    fn view_rays_meet_the_stars_where_the_mission_draws_them() {
        let mut scene = FlightScene::mission();
        scene.state.basis = turned();
        let mut checked = 0;
        for star in STAR_DIRECTIONS {
            let Some((x, y)) = project_star(turned(), star) else {
                continue;
            };
            let (fx, fy) = smooth_star_offset(turned(), star).unwrap();
            assert!((fx - f32::from(x)).abs() < 1.1 && (fy - f32::from(y)).abs() < 1.1);
            let ray = along(scene.view_rays(None), fx / 320.0, fy / 175.0);
            for (a, b) in ray.into_iter().zip([star.x, star.y, star.z]) {
                assert!((a - f32::from(b) / 16384.0).abs() < 0.001, "{star:?}");
            }
            checked += 1;
        }
        assert!(checked > 10);
    }

    #[test]
    fn view_rays_match_the_practice_camera() {
        let mut scene = FlightScene::practice();
        scene.state.basis = turned();
        let camera = scene.camera_for(&scene.state);
        let vp = Viewport::new(640.0, 350.0);
        for (x, y) in [(0.0, 0.0), (0.8, 0.1), (-0.3, 0.9), (0.5, -0.7)] {
            let [dx, dy, dz] = along(scene.view_rays(None), x, y).map(|v| v * 1000.0);
            // Same axis order as `direction`.
            let point = Point3D::new(camera.eye.x + dz, camera.eye.y - dx, camera.eye.z + dy);
            let screen = camera.camera_to_screen(camera.world_to_camera(point), &vp);
            assert!(
                (screen.x - 320.0 * (1.0 + x)).abs() < 0.2,
                "{x} {y} {screen:?}"
            );
            assert!(
                (screen.y - 175.0 * (1.0 + y)).abs() < 0.2,
                "{x} {y} {screen:?}"
            );
        }
    }

    #[test]
    fn view_rays_follow_the_interpolated_view() {
        let mut scene = FlightScene::mission();
        scene.ticks = 11;
        let mut previous = scene.visual_frame();
        previous.ticks = 10;
        scene.presentation.display_state.basis = turned();
        let start = scene.view_rays(Some((previous, 0.0)));
        let middle = scene.view_rays(Some((previous, 0.5)));
        let end = scene.view_rays(Some((previous, 1.0)));
        assert_eq!(end, scene.view_rays(None));
        assert!(start.center != middle.center && middle.center != end.center);
    }

    #[test]
    fn smooth_reticle_uses_lines_instead_of_pixel_spans() {
        let mut buffer = RenderBuffer::new();
        draw_mission_reticle_mode(&Viewport::new(640.0, 350.0), &mut buffer, false, true);
        assert_eq!(buffer.commands.len(), 4);
        assert!(buffer
            .commands
            .iter()
            .all(|c| matches!(c, crate::draw::DrawCommand::Line(_))));
    }

    #[test]
    fn restart_preserves_selected_visual_mode() {
        let mut scene = FlightScene::mission();
        scene.set_smooth_geometry(true);
        scene.restart_at_level(2);
        assert!(scene.render.smooth_geometry);
        scene.set_smooth_geometry(false);
        scene.restart();
        assert!(!scene.render.smooth_geometry);
    }

    #[test]
    fn a_destroyed_ship_flashes_and_leaves_large_debris() {
        let faces = |age: u32, size: f32| {
            let mut faces = Vec::new();
            queue_explosion_smooth(
                &Flight::default(),
                &Viewport::new(640.0, 350.0),
                &mut faces,
                ExplosionRender {
                    pos: Vec3 {
                        x: 0,
                        y: 0,
                        z: 14_000 * 65_536,
                    },
                    age: age as i16,
                    smooth_age: Some(age * 65_536),
                    size,
                    directions: crate::stand_in_models::explosion_directions(),
                    priority: 0,
                },
            );
            faces
        };
        let radius = |face: &QueuedFace| face.projectile.as_ref().unwrap().smooth_radius;
        let early = faces(2, 192.0);
        assert_eq!(early.len(), 3 + 38);
        assert!(radius(&early[0]).unwrap() >= 6.0);
        assert!(radius(&early[40]).unwrap() > 0.8);
        assert_eq!(faces(20, 192.0).len(), 38);
        assert_eq!(faces(2, 0.0).len(), 38);
    }

    #[test]
    fn smooth_projectiles_keep_hollow_centers_and_fractional_positions() {
        let projectile = QueuedProjectile {
            center: Point2D::new(100.25, 120.5),
            pixel: Point2D::new(1.0, 1.0),
            kind: 1,
            radius: 6,
            inner_radius: 3,
            x: -220,
            y: -55,
            offset: Point2D::new(0.25, 0.5),
            smooth_radius: None,
        };
        let mut faces = vec![QueuedFace {
            depth: 1,
            order: 0,
            points: SmallPoints::empty(),
            color: Color::WHITE,
            projectile: Some(projectile),
        }];
        let mut buffer = RenderBuffer::new();
        draw_queued_faces_mode(
            &mut buffer,
            &mut faces,
            &Viewport::new(640.0, 350.0),
            false,
            true,
        );
        assert_eq!(buffer.commands.len(), 16);
        for command in &buffer.commands {
            let crate::draw::DrawCommand::Polygon { points, .. } = command else {
                panic!("expected ring segment")
            };
            assert_eq!(points.len(), 4);
            assert!(points
                .iter()
                .all(|p| (p.x - 100.25).abs() > 0.1 || (p.y - 120.5).abs() > 0.1));
        }
    }

    #[test]
    fn fractional_explosion_age_moves_fragments_without_changing_simulation() {
        let observer = Flight::default();
        let position = Vec3 {
            z: 4000 * 65_536,
            ..Vec3::default()
        };
        let directions = [Axis3 {
            x: 100,
            y: 20,
            z: 0,
        }];
        let viewport = Viewport::new(640.0, 350.0);
        let mut initial = Vec::new();
        let mut halfway = Vec::new();
        queue_explosion_smooth(
            &observer,
            &viewport,
            &mut initial,
            ExplosionRender {
                pos: position,
                age: 5,
                smooth_age: Some(5 * 65_536),
                size: 0.0,
                directions: &directions,
                priority: 0,
            },
        );
        queue_explosion_smooth(
            &observer,
            &viewport,
            &mut halfway,
            ExplosionRender {
                pos: position,
                age: 5,
                smooth_age: Some(5 * 65_536 + 32_768),
                size: 0.0,
                directions: &directions,
                priority: 0,
            },
        );
        assert_eq!(initial.len(), 1);
        assert_eq!(halfway.len(), 1);
        let a = initial[0].projectile.as_ref().unwrap();
        let b = halfway[0].projectile.as_ref().unwrap();
        assert_ne!(a.center, b.center);
        assert!(b.offset.x != 0.0 || b.offset.y != 0.0);
        let mut first_buffer = RenderBuffer::new();
        let mut second_buffer = RenderBuffer::new();
        draw_queued_projectile(&mut first_buffer, a, Color::WHITE);
        draw_queued_projectile(&mut second_buffer, b, Color::WHITE);
        assert_ne!(
            format!("{:?}", first_buffer.commands),
            format!("{:?}", second_buffer.commands)
        );
        assert_eq!(observer, Flight::default());
    }

    #[test]
    fn interpolation_uses_fractional_explosion_age_between_simulation_updates() {
        let scene = FlightScene::mission();
        let mut old = scene.visual_frame();
        old.ticks = 10;
        old.enemies[0].active = 2;
        old.enemies[0].phase = -1;
        let mut ages = ExplosionAges::default();
        ages.enemies[0] = 2 * 65_536 + 10_000;
        old.explosion_ages = Some(ages);
        let mut next = old;
        next.ticks = 11;
        next.explosion_ages.as_mut().unwrap().enemies[0] += 20_000;
        let interpolated = VisualFrame::between(old, next, 0.5);
        assert_eq!(
            interpolated.explosion_ages.unwrap().enemies[0],
            2 * 65_536 + 20_000
        );
        assert_eq!(old.enemies[0].visual_scale, next.enemies[0].visual_scale);
    }

    #[test]
    fn visual_interpolation_handles_lifetimes_wrap_and_discontinuities() {
        let scene = FlightScene::mission();
        let mut old = scene.visual_frame();
        old.ticks = 12;
        old.state.pos.x = i64::MAX - 20;
        old.enemies[0].active = 1;
        old.enemies[0].phase = 0;
        old.enemies[0].pos.x = 1_000;
        old.enemies[1].active = 2;
        old.enemies[1].phase = 0;
        old.player_shots[0] = Some((
            Vec3 {
                x: 2_000,
                ..Vec3::default()
            },
            10,
        ));
        let mut new = old;
        new.ticks = 13;
        new.state.pos.x = old.state.pos.x.wrapping_add(100);
        new.enemies[0].pos.x = 3_000;
        new.enemies[1].pos.x = 32_768 * 65_536;
        new.player_shots[0] = Some((
            Vec3 {
                x: 4_000,
                ..Vec3::default()
            },
            9,
        ));
        let halfway = VisualFrame::between(old, new, 0.5);
        assert_eq!(halfway.state.pos.x, old.state.pos.x.wrapping_add(50));
        assert_eq!(halfway.enemies[0].pos.x, 2_000);
        assert_eq!(halfway.enemies[1].pos.x, new.enemies[1].pos.x);
        assert_eq!(halfway.player_shots[0].unwrap().0.x, 3_000);
        assert_eq!(VisualFrame::between(old, new, f64::NAN), new);

        new.enemies[0].phase = -1;
        new.player_shots[0].as_mut().unwrap().1 = 20;
        assert_eq!(
            VisualFrame::between(old, new, 0.5).enemies[0],
            new.enemies[0]
        );
        assert_eq!(
            VisualFrame::between(old, new, 0.5).player_shots[0],
            new.player_shots[0]
        );
        new.stage = 1;
        assert_eq!(VisualFrame::between(old, new, 0.0), new);
    }
}
