//! Mission and practice 3D world composition and finishing.
use super::*;

pub(super) struct WorldRender<'scene, 'frame> {
    pub(super) vp: &'frame Viewport,
    pub(super) buffer: &'frame mut RenderBuffer,
    pub(super) faces: Vec<QueuedFace>,
    pub(super) visual: Option<&'scene VisualFrame>,
    pub(super) mission_frame: bool,
    pub(super) explosion_ages: Option<ExplosionAges>,
    pub(super) view_state: &'scene Flight,
    pub(super) camera: Camera,
    pub(super) visible_enemies: &'scene [Enemy; 8],
    pub(super) visible_linked: &'scene [Enemy; 6],
    pub(super) visible_missiles: &'scene [Missile; MISSILE_CAPACITY],
    pub(super) visible_hostile_missiles: &'scene [Missile; MISSILE_CAPACITY],
    pub(super) pickup: &'scene Enemy,
}

impl<'scene, 'frame> WorldRender<'scene, 'frame> {
    pub(super) fn new(
        scene: &'scene FlightScene,
        vp: &'frame Viewport,
        buffer: &'frame mut RenderBuffer,
        visual: Option<&'scene VisualFrame>,
    ) -> Self {
        let mission_frame = scene.mode == EncounterMode::Mission && scene.ticks > 0;
        let explosion_ages = visual
            .and_then(|frame| frame.explosion_ages)
            .or(scene.presentation.explosion_ages);
        let view_state = if mission_frame {
            visual.map_or(&scene.presentation.display_state, |frame| &frame.state)
        } else {
            &scene.state
        };
        Self {
            vp,
            buffer,
            faces: Vec::with_capacity(128),
            visual,
            mission_frame,
            explosion_ages,
            view_state,
            camera: scene.camera_for(view_state),
            visible_enemies: if mission_frame {
                visual.map_or(&scene.presentation.enemy_display, |frame| &frame.enemies)
            } else {
                &scene.enemies
            },
            visible_linked: if mission_frame {
                visual.map_or(&scene.presentation.linked_display, |frame| &frame.linked)
            } else {
                &scene.linked_objects
            },
            visible_missiles: if mission_frame {
                visual.map_or(&scene.presentation.missile_display, |frame| &frame.missiles)
            } else {
                &scene.missiles
            },
            visible_hostile_missiles: if mission_frame {
                visual.map_or(&scene.presentation.hostile_missile_display, |frame| {
                    &frame.hostile_missiles
                })
            } else {
                &scene.hostile_missiles
            },
            pickup: if mission_frame {
                visual.map_or(&scene.presentation.pickup_display, |frame| &frame.pickup)
            } else {
                &scene.pickup
            },
        }
    }
}

impl FlightScene {
    pub(super) fn render_inner(
        &self,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
        trace: Option<&mut Vec<ClassicQueueFace>>,
        world_only: bool,
        omit_text: bool,
        visual: Option<&VisualFrame>,
    ) {
        let mut world = WorldRender::new(self, vp, buffer, visual);
        self.render_backdrop(&mut world);
        self.render_shots(&mut world);
        self.render_enemies(&mut world);
        self.render_linked_objects(&mut world);
        self.render_pickup(&mut world);
        self.render_missiles(&mut world);
        self.finish_world(world, trace, world_only, omit_text);
    }

    fn finish_world(
        &self,
        mut world: WorldRender<'_, '_>,
        trace: Option<&mut Vec<ClassicQueueFace>>,
        world_only: bool,
        omit_text: bool,
    ) {
        let vp = world.vp;
        let buffer = &mut *world.buffer;
        let view_state = world.view_state;
        let camera = world.camera;
        let visual = world.visual;
        let mission_frame = world.mission_frame;
        let faces = &mut world.faces;
        if self.mode == EncounterMode::Mission {
            if let Some(trace) = trace {
                sort_queued_faces_mode(faces, self.render.wireframe);
                trace.extend(faces.iter().map(trace_queue_face));
            }
            draw_queued_faces_mode(
                buffer,
                faces,
                vp,
                self.render.wireframe,
                self.render.smooth_geometry,
            );
            if world_only {
                return;
            }
            if if mission_frame {
                self.presentation.display_shields > 0
            } else {
                self.shields > 0
            } {
                let spread = self.render.instrument_spread;
                let first = buffer.commands.len();
                if visual.is_some() {
                    self.mission_radar_inner(vp, buffer, None, visual);
                } else {
                    self.mission_radar(vp, buffer);
                }
                buffer.spread_from(first, vp.width * 0.5, spread);
                draw_mission_reticle_mode(
                    vp,
                    buffer,
                    self.presentation.launch_enabled,
                    self.render.smooth_geometry,
                );
                if let Some((x, y)) = self.presentation.mouse_aim {
                    draw_mission_mouse_indicator(vp, buffer, x, y);
                }
                let first = buffer.commands.len();
                let state = MissionInstrumentState {
                    throttle: view_state.throttle,
                    shields: if mission_frame {
                        self.presentation.display_shields
                    } else {
                        self.shields
                    },
                    velocity: self.presentation.display_velocity,
                    gun: if mission_frame {
                        self.presentation.display_gun_power
                    } else {
                        self.gun_power
                    },
                    boost: if mission_frame {
                        self.presentation.display_boost
                    } else {
                        self.boost
                    },
                    wireframe: self.render.wireframe,
                    smooth: self.render.smooth_geometry,
                };
                if state.smooth {
                    draw_modern_instruments(vp, buffer, state);
                } else {
                    draw_mission_instruments(
                        vp,
                        buffer,
                        self.render.classic_models.as_deref(),
                        state,
                    );
                }
                buffer.spread_from(first, vp.width * 0.5, spread);
            }
            if omit_text {
                return;
            }
            let first = buffer.commands.len();
            draw_classic_text_calls(
                vp,
                buffer,
                self.render.classic_models.as_deref(),
                self.trace_mission_status()
                    .into_iter()
                    .map(|(x, y, text)| classic_text(x, y, 0, false, text))
                    .collect(),
            );
            buffer.spread_from(first, vp.width * 0.5, self.render.instrument_spread);
            if self.presentation.display_death || self.presentation.display_restart_prompt {
                draw_classic_text_calls(
                    vp,
                    buffer,
                    self.render.classic_models.as_deref(),
                    self.trace_mission_death_texts(),
                );
            }
            if let Some(message) = self.presentation.display_notice {
                let mut notice = classic_text(0, -80, 1, false, message.to_owned());
                notice.color = 10;
                draw_classic_text_calls(
                    vp,
                    buffer,
                    self.render.classic_models.as_deref(),
                    vec![notice],
                );
            }
            return;
        } else {
            self.radar(vp, buffer);
        }
        if !self.render.compact_text {
            let p = view_state.pos;
            buffer.add_text(
                if self.mode == EncounterMode::Mission {
                    format!("NETWARS / MISSION {}", i32::from(self.stage) + 1)
                } else if self.mode == EncounterMode::Combat {
                    "NETWARS / 3D COMBAT".to_owned()
                } else {
                    "NETWARS / FLIGHT TRAINING".to_owned()
                },
                Point2D::new(20.0, 28.0),
                24.0,
                Color::CYAN,
            );
            buffer.add_text(
                format!(
                    "X {:+.0}   Y {:+.0}   Z {:+.0}   THROTTLE {:+}",
                    units(p.x),
                    units(p.y),
                    units(p.z),
                    view_state.throttle
                ),
                Point2D::new(20.0, 52.0),
                17.0,
                Color::GREEN,
            );
            buffer.add_text(
                format!(
                    "MISSILES {}   {}   TARGETS {}/{}   OBJECTS {}",
                    self.missile_ammo,
                    if self.missile_ammo == 0 {
                        "EMPTY"
                    } else if self.missiles.iter().all(|m| m.active != 0) {
                        "BUSY"
                    } else if self.presentation.launch_enabled {
                        "LOCK"
                    } else {
                        "NO LOCK"
                    },
                    self.targets
                        .iter()
                        .filter(|t| t.phase != -1 && t.active > 0)
                        .count(),
                    if self.mode != EncounterMode::Practice {
                        4
                    } else {
                        8
                    },
                    self.linked_remaining,
                ),
                Point2D::new(20.0, 75.0),
                15.0,
                Color::DIM_GRAY,
            );
        }
        if self.mode != EncounterMode::Practice {
            if self.collision.control_lock > 0 {
                buffer.add_text(
                    "IMPACT / RECOVERING CONTROL",
                    Point2D::new(vp.width - 330.0, 52.0),
                    16.0,
                    Color::YELLOW,
                );
            }
            buffer.add_text(
                format!("SHIELDS {}/{}", self.shields, INITIAL_SHIELDS),
                Point2D::new(vp.width - 190.0, 28.0),
                18.0,
                if self.shields < 8 {
                    Color::RED
                } else {
                    Color::CYAN
                },
            );
            if self.presentation.damage_flash > 0 {
                let corners = [
                    Point2D::new(2.0, 2.0),
                    Point2D::new(vp.width - 2.0, 2.0),
                    Point2D::new(vp.width - 2.0, vp.height - 2.0),
                    Point2D::new(2.0, vp.height - 2.0),
                ];
                for i in 0..4 {
                    buffer.add_line(corners[i], corners[(i + 1) % 4], Color::RED, 3.0);
                }
            }
        }
        // Weapons follow the ship basis; the chase camera has a different eye.
        // Project the firing axis at the acquired target's depth to avoid a
        // decorative screen-center crosshair that points away from the shot.
        let depth = self
            .targets
            .iter()
            .enumerate()
            .find(|(i, t)| self.presentation.target_locks[*i] && t.active > 0 && t.phase != -1)
            .map_or(4500.0, |(_, t)| {
                radar_contact(view_state.pos, view_state.basis, t.pos).z
            });
        let forward = direction(view_state.basis.forward);
        let aim = camera.world_to_camera(Point3D::new(
            forward.x * depth,
            forward.y * depth,
            forward.z * depth,
        ));
        let c = if aim.z > camera.near_z {
            camera.camera_to_screen(aim, vp)
        } else {
            vp.center()
        };
        buffer.add_line(
            Point2D::new(c.x - 8.0, c.y),
            Point2D::new(c.x + 8.0, c.y),
            Color::GREEN,
            1.0,
        );
        buffer.add_line(
            Point2D::new(c.x, c.y - 8.0),
            Point2D::new(c.x, c.y + 8.0),
            Color::GREEN,
            1.0,
        );
    }
}
