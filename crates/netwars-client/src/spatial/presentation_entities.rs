//! Enemies, linked objects, pickups, missiles, and explosion presentation.
use super::*;

impl FlightScene {
    pub(super) fn render_enemies(&self, world: &mut WorldRender<'_, '_>) {
        let vp = world.vp;
        let buffer = &mut *world.buffer;
        let view_state = world.view_state;
        let camera = world.camera;
        let faces = &mut world.faces;
        let visible_enemies = world.visible_enemies;
        let explosion_ages = world.explosion_ages;
        for (i, enemy) in visible_enemies
            .iter()
            .enumerate()
            .filter(|(_, e)| e.active > 0 && e.phase == -1)
        {
            if self.mode == EncounterMode::Mission {
                queue_explosion_smooth(
                    view_state,
                    vp,
                    faces,
                    ExplosionRender {
                        pos: enemy.pos,
                        age: enemy.visual_scale,
                        smooth_age: explosion_ages.map(|ages| ages.enemies[i]),
                        size: 192.0,
                        directions: if self.render.wireframe {
                            &self.render.explosion_directions()[..12]
                        } else {
                            self.render.explosion_directions()
                        },
                        priority: 16 + i as u8,
                    },
                );
            } else {
                let center = relative_point(enemy.pos, view_state.pos);
                burst(
                    &camera,
                    vp,
                    buffer,
                    center,
                    explosion_ages.map_or(f32::from(enemy.visual_scale), |ages| {
                        ages.enemies[i] as f32 / 65_536.0
                    }) * 8.0,
                );
            }
        }
        for (i, target) in self.targets.iter().enumerate().filter(|(i, t)| {
            if self.mode == EncounterMode::Mission {
                visible_enemies[*i].active > 0 && visible_enemies[*i].phase != -1
            } else {
                t.active > 0 && t.phase != -1
            }
        }) {
            let model_pos = if self.mode == EncounterMode::Mission {
                visible_enemies[i].pos
            } else {
                target.pos
            };
            let model_type = if self.mode == EncounterMode::Mission {
                visible_enemies[i].active
            } else {
                target.active
            };
            let center = relative_point(model_pos, view_state.pos);
            let basis = if self.mode != EncounterMode::Practice {
                visible_enemies[i].basis
            } else {
                Basis::default()
            };
            let model_kind = match model_type {
                1 => ModelKind::TypeOne,
                2 => ModelKind::TypeTwo,
                3 => ModelKind::TypeThree,
                4 if visible_enemies[i].phase == 4 => ModelKind::TypeFourAttack,
                4 => ModelKind::TypeFour,
                _ => ModelKind::TypeTwo,
            };
            if self.mode != EncounterMode::Practice {
                if self.mode == EncounterMode::Mission {
                    queue_classic_model_mode(
                        view_state,
                        vp,
                        (buffer, faces, 16 + i as u8),
                        (model_pos, basis),
                        self.render.model(model_kind),
                        1,
                        (self.render.wireframe, self.render.smooth_geometry),
                    );
                } else {
                    draw_classic_model(
                        &camera,
                        vp,
                        buffer,
                        center,
                        basis,
                        self.render.model(model_kind),
                        2.0,
                    );
                }
            } else {
                draw_preview_enemy(
                    &camera,
                    vp,
                    buffer,
                    center,
                    basis,
                    &self.render.mesh,
                    (self.presentation.target_locks[i], target.active),
                );
            }
            let c = camera.world_to_camera(center);
            if self.mode != EncounterMode::Mission && c.z > camera.near_z && c.z < camera.far_z {
                let screen = camera.camera_to_screen(c, vp);
                buffer.add_text(
                    format!(
                        "{}{} / {}",
                        if self.mode != EncounterMode::Practice {
                            match target.active {
                                1 => "CARRIER ",
                                3 => "GUARD ",
                                4 => "RAIDER ",
                                _ => "FIGHTER ",
                            }
                        } else {
                            "T"
                        },
                        i + 1,
                        target.hp
                    ),
                    Point2D::new(screen.x + 10.0, screen.y - 12.0),
                    self.label_size(),
                    Color::RED,
                );
            }
        }
    }

    pub(super) fn render_linked_objects(&self, world: &mut WorldRender<'_, '_>) {
        let vp = world.vp;
        let buffer = &mut *world.buffer;
        let view_state = world.view_state;
        let camera = world.camera;
        let faces = &mut world.faces;
        let visible_linked = world.visible_linked;
        let explosion_ages = world.explosion_ages;
        for (i, object) in visible_linked
            .iter()
            .enumerate()
            .filter(|(_, o)| o.active > 0 && o.phase == -1)
        {
            if self.mode == EncounterMode::Mission {
                queue_explosion_smooth(
                    view_state,
                    vp,
                    faces,
                    ExplosionRender {
                        pos: object.pos,
                        age: object.visual_scale,
                        smooth_age: explosion_ages.map(|ages| ages.linked[i]),
                        size: 192.0,
                        directions: if self.render.wireframe {
                            &self.render.explosion_directions()[..12]
                        } else {
                            self.render.explosion_directions()
                        },
                        priority: 64 + i as u8,
                    },
                );
            } else {
                burst(
                    &camera,
                    vp,
                    buffer,
                    relative_point(object.pos, view_state.pos),
                    explosion_ages.map_or(f32::from(object.visual_scale), |ages| {
                        ages.linked[i] as f32 / 65_536.0
                    }) * 8.0,
                );
            }
        }
        for (i, object) in visible_linked
            .iter()
            .enumerate()
            .filter(|(_, o)| o.active > 0 && o.phase != -1)
        {
            let center = relative_point(object.pos, view_state.pos);
            if self.mode == EncounterMode::Mission {
                queue_classic_model_mode(
                    view_state,
                    vp,
                    (buffer, faces, 64 + i as u8),
                    (object.pos, object.basis),
                    self.render.model(ModelKind::Linked),
                    1,
                    (self.render.wireframe, self.render.smooth_geometry),
                );
            } else {
                draw_classic_model(
                    &camera,
                    vp,
                    buffer,
                    center,
                    object.basis,
                    self.render.model(ModelKind::Linked),
                    2.0,
                );
            }
        }
    }

    pub(super) fn render_pickup(&self, world: &mut WorldRender<'_, '_>) {
        let vp = world.vp;
        let buffer = &mut *world.buffer;
        let view_state = world.view_state;
        let faces = &mut world.faces;
        let pickup = world.pickup;
        let explosion_ages = world.explosion_ages;
        if self.mode == EncounterMode::Mission && pickup.active != 0 {
            if pickup.active < 0 {
                queue_explosion_smooth(
                    view_state,
                    vp,
                    faces,
                    ExplosionRender {
                        pos: pickup.pos,
                        age: pickup.visual_scale,
                        smooth_age: explosion_ages.map(|ages| ages.pickup),
                        size: 96.0,
                        directions: &self.render.explosion_directions()[..12],
                        priority: 96,
                    },
                );
            } else {
                let kind = match pickup.active {
                    1 => ModelKind::Shield,
                    2 => ModelKind::Ammo,
                    3 => ModelKind::Boost,
                    _ => ModelKind::Gun,
                };
                queue_classic_model_mode(
                    view_state,
                    vp,
                    (buffer, faces, 96),
                    (pickup.pos, pickup.basis),
                    self.render.model(kind),
                    0,
                    (self.render.wireframe, self.render.smooth_geometry),
                );
            }
        }
    }

    pub(super) fn render_missiles(&self, world: &mut WorldRender<'_, '_>) {
        let vp = world.vp;
        let buffer = &mut *world.buffer;
        let view_state = world.view_state;
        let camera = world.camera;
        let faces = &mut world.faces;
        let visible_missiles = world.visible_missiles;
        let visible_hostile_missiles = world.visible_hostile_missiles;
        let explosion_ages = world.explosion_ages;
        for (i, missile, hostile) in visible_missiles
            .iter()
            .enumerate()
            .map(|(i, m)| (i, m, false))
            .chain(
                visible_hostile_missiles
                    .iter()
                    .enumerate()
                    .map(|(i, m)| (i, m, true)),
            )
            .filter(|(_, m, _)| m.active > 0)
        {
            let center = relative_point(missile.pos, view_state.pos);
            if missile.phase == -1 {
                if self.mode == EncounterMode::Mission {
                    queue_explosion_smooth(
                        view_state,
                        vp,
                        faces,
                        ExplosionRender {
                            pos: missile.pos,
                            age: missile.visual_scale,
                            smooth_age: explosion_ages.map(|ages| {
                                if hostile {
                                    ages.hostile_missiles[i]
                                } else {
                                    ages.missiles[i]
                                }
                            }),
                            size: 96.0,
                            directions: &self.render.explosion_directions()[..12],
                            priority: if hostile { 32 + i as u8 } else { 48 + i as u8 },
                        },
                    );
                } else {
                    let size = explosion_ages.map_or(f32::from(missile.visual_scale), |ages| {
                        let age = if hostile {
                            ages.hostile_missiles[i]
                        } else {
                            ages.missiles[i]
                        };
                        age as f32 / 65_536.0
                    }) * 8.0;
                    burst(&camera, vp, buffer, center, size);
                }
            } else {
                let kind = if !hostile {
                    ModelKind::PlayerMissile
                } else if missile.active == 1 {
                    ModelKind::HostileMissileOne
                } else {
                    ModelKind::HostileMissileTwo
                };
                if self.mode == EncounterMode::Mission {
                    queue_classic_model_mode(
                        view_state,
                        vp,
                        (
                            buffer,
                            faces,
                            if hostile { 32 + i as u8 } else { 48 + i as u8 },
                        ),
                        (missile.pos, missile.basis),
                        self.render.model(kind),
                        0,
                        (self.render.wireframe, self.render.smooth_geometry),
                    );
                } else {
                    draw_classic_model(
                        &camera,
                        vp,
                        buffer,
                        center,
                        missile.basis,
                        self.render.model(kind),
                        1.0,
                    );
                }
            }
        }
    }
}
