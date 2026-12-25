//! Active mission input, simulation, transitions, and rendering.
use super::*;

impl Game {
    pub(super) fn active_frame(
        &mut self,
        dt: f64,
        input: &Input,
        window: (f32, f32),
        viewport: &Viewport,
        click: bool,
        animation_steps: u32,
    ) -> &RenderBuffer {
        let before = self.scene.battle_status();
        let flow = self.handle_active_input(input, click, before, animation_steps);
        self.update_banner(dt);
        let mut frame = input.frame(window, self.wide);
        if let Some(pointer) = input.touch.pointer(self.steering) {
            frame.cursor = pointer;
        }
        // The 18.2 Hz simulation changes the throttle by eight in each step.
        if let Some(speed) = input.touch.speed_keys(self.scene.state.throttle, 8) {
            (frame.shift, frame.control) = speed;
        }
        self.sample_active_controls(frame, flow);
        self.advance_active_simulation(dt, input, frame, flow);
        self.render_active_frame(viewport, before, flow.skip, animation_steps)
    }

    fn handle_active_input(
        &mut self,
        input: &Input,
        click: bool,
        before: BattleStatus,
        animation_steps: u32,
    ) -> FlowResult {
        // Q alone is Roll CCW and Ctrl is the brake, so only Cmd/Super+Q quits.
        if (input.is_held(KeyCode::SuperLeft) || input.is_held(KeyCode::SuperRight))
            && input.is_pressed(KeyCode::KeyQ)
        {
            self.quit = true;
        }

        let mut skip = false;
        if input.is_pressed(KeyCode::F1) {
            self.help = !self.help;
        }
        if input.is_pressed(KeyCode::F4) {
            self.showcase = !self.showcase;
        }
        if self.showcase {
            if input.is_pressed(KeyCode::ArrowRight) {
                self.showcase_kind = self.showcase_kind.next();
            } else if input.is_pressed(KeyCode::ArrowLeft) {
                self.showcase_kind = self.showcase_kind.prev();
            } else if input.is_pressed(KeyCode::ArrowUp) {
                self.showcase_seed = self.showcase_seed.wrapping_add(1);
            } else if input.is_pressed(KeyCode::ArrowDown) {
                self.showcase_seed = self.showcase_seed.wrapping_sub(1);
            } else if input.is_pressed(KeyCode::KeyR) {
                self.showcase_seed = self
                    .showcase_seed
                    .wrapping_mul(1664525)
                    .wrapping_add(1013904223);
            }
        }

        if (self.help || self.showcase) && input.is_pressed(KeyCode::Escape) {
            self.help = false;
            self.showcase = false;
            skip = true;
        } else if input.is_pressed(KeyCode::Escape) || input.is_pressed(KeyCode::F2) {
            self.paused = !self.paused;
            if !self.paused {
                let _ = self.scene.sync_timer_phase(self.clock.phase());
            }
            skip = true;
            self.session.reset_mission_clock();
            self.animation.reset_clock();
        }

        if input.is_pressed(KeyCode::KeyM) {
            self.muted = !self.muted;
            self.menu.sound_enabled = !self.muted;
            self.menu.selected[2] = [self.muted, !self.muted, false];
            self.set_banner(if self.muted {
                "AUDIO: MUTED"
            } else {
                "AUDIO: UNMUTED"
            });
        }
        if input.is_pressed(KeyCode::BracketLeft) {
            self.volume = self.volume.saturating_sub(10);
            self.set_banner(format!("VOLUME: {}%", self.volume));
        }
        if input.is_pressed(KeyCode::BracketRight) {
            self.volume = (self.volume + 10).min(100);
            self.set_banner(format!("VOLUME: {}%", self.volume));
        }
        if input.is_pressed(KeyCode::F3) {
            self.steering = self.steering.next_mode();
            self.menu.mouse_enabled = self.steering != SteeringMode::Keyboard;
            self.menu.mouse_reversed = self.steering == SteeringMode::ReversedMouse;
            self.menu.selected[1] = [
                self.steering == SteeringMode::Keyboard,
                self.steering == SteeringMode::Mouse,
                self.steering == SteeringMode::ReversedMouse,
            ];
            self.set_banner(match self.steering {
                SteeringMode::Keyboard => "STEERING: KEYBOARD",
                SteeringMode::Mouse => "STEERING: MOUSE",
                SteeringMode::ReversedMouse => "STEERING: REVERSED MOUSE",
            });
        }
        let accept = input.is_pressed(KeyCode::Enter) || click;
        if let Some(session) = self.session.mission_mut() {
            if input.is_pressed(KeyCode::KeyR) && !self.showcase {
                session.world = None;
                session.clock.reset();
                self.animation.reset_intro();
            } else if before == BattleStatus::Victory && accept {
                if let Some(mission) = &mut session.world {
                    mission.continue_stage();
                }
                session.clock.reset();
                self.animation.reset_intro();
            } else if before == BattleStatus::Defeat && accept {
                if let Some(mission) = &mut session.world {
                    mission.acknowledge_death();
                }
            }
        }
        let flow = mission_flow::advance_with_animation(
            &mut self.scene,
            &mut self.intro,
            FlowInput {
                paused: self.paused,
                skip,
                restart: input.is_pressed(KeyCode::KeyR) && !self.showcase,
                accept,
            },
            !self.session.is_mission(),
        );
        if self.session.is_mission() && flow.intro_frame {
            self.animation.intro(&mut self.scene, animation_steps);
        }
        if self.paused || flow.skip || self.intro || flow.intro_accepted {
            self.previous_visual = None;
        }
        flow
    }

    fn sample_active_controls(&mut self, frame: ControlFrame, flow: FlowResult) {
        self.scene.set_mouse_aim(frame.mouse_aim(self.steering));
        frame.sample_weapons(
            &mut self.weapons,
            self.paused
                || self.showcase
                || flow.skip
                || self.intro
                || flow.intro_accepted
                || self.scene.shields <= 0
                || !self.scene.is_simulating(),
        );
    }

    fn advance_active_simulation(
        &mut self,
        dt: f64,
        input: &Input,
        frame: ControlFrame,
        flow: FlowResult,
    ) {
        if self.paused || self.showcase || flow.skip || self.intro || !self.scene.is_simulating() {
            return;
        }
        if input.is_pressed(KeyCode::Equal) || input.is_pressed(KeyCode::NumpadAdd) {
            self.scene.zoom_radar(true);
        }
        if input.is_pressed(KeyCode::Minus) || input.is_pressed(KeyCode::NumpadSubtract) {
            self.scene.zoom_radar(false);
        }

        // Roll keys: Q for CCW, E for CW
        let roll_ccw = input.is_held(KeyCode::KeyQ);
        let roll_cw = input.is_held(KeyCode::KeyE);

        let before_update = self.scene.visual_frame();
        if let Some(session) = self.session.mission_mut() {
            if flow.intro_accepted {
                let mission = session
                    .world
                    .get_or_insert_with(|| Mission60::new(self.scene.stage));
                mission.high_score_threshold = self.scene.high_scores[0];
                if mission.ticks == 0 {
                    mission.combat.collision.rng = self.scene.collision.rng;
                }
                if let Some(flight) = Flight60::from_flight(self.scene.state) {
                    mission.combat.player.flight = flight;
                }
                session.clock.reset();
            }
            if session.world.is_some() {
                let elapsed = if flow.intro_accepted {
                    std::time::Duration::from_secs_f64(1.0 / crate::clock60::SIMULATION_HZ as f64)
                } else {
                    std::time::Duration::try_from_secs_f64(dt).unwrap_or_default()
                };
                let batch = session
                    .clock
                    .advance(elapsed, crate::properties::MAX_CATCH_UP_STEPS);
                let mission = session.world.as_mut().expect("initialized mission");
                for _ in 0..batch.steps {
                    let before_update = self.scene.visual_frame();
                    let mut controls = frame.pilot_input(&mut self.weapons);
                    let ship = &mut mission.combat.player.flight;
                    let step = crate::control60::ControlRates60::THROTTLE_STEP;
                    if let Some(speed) = input.touch.speed_keys(ship.state.throttle, step) {
                        (controls.flight.accelerate, controls.flight.decelerate) = speed;
                    }
                    if let Some(throttle) = input.touch.throttle() {
                        ship.settle_throttle(throttle);
                    }
                    let event = mission.step_with_roll(
                        controls.flight,
                        controls.missile,
                        frame.mouse_aim(self.steering),
                        roll_ccw,
                        roll_cw,
                    );
                    if event.pickup_collected {
                        self.cue = Some(SpeakerCue::Pickup);
                    } else if event.hostile_missiles > 0 {
                        self.cue = Some(SpeakerCue::Alert);
                    } else if event.shield_hits > 0 {
                        self.cue = Some(SpeakerCue::Damage);
                    } else if event.player.destroyed > 0 || event.player.missile_hits > 0 {
                        self.cue = Some(SpeakerCue::Explosion);
                    } else if event.player.fired {
                        self.cue = Some(SpeakerCue::Shot);
                    }
                    self.scene.present_mission_snapshot(mission.presentation());
                    self.previous_visual = Some(before_update);
                }
            }
        } else if flow.intro_accepted {
            let controls = frame.pilot_input(&mut self.weapons);
            let _ = self.scene.start_after_intro(self.clock.phase(), controls);
        } else if let Ok(1) = self
            .scene
            .frame_with_controls(dt, |_| frame.pilot_input(&mut self.weapons))
        {
            self.previous_visual = Some(before_update);
        }
    }

    fn render_active_frame(
        &mut self,
        viewport: &Viewport,
        before: BattleStatus,
        skip: bool,
        animation_steps: u32,
    ) -> &RenderBuffer {
        if !self.session.is_mission() {
            self.cue = self.scene.take_last_speaker_event();
        }
        let just_won =
            before == BattleStatus::Playing && self.scene.battle_status() == BattleStatus::Victory;
        if self.session.is_mission() && just_won {
            self.scene
                .set_interstage_basis(netwars_spatial::Basis::default());
            self.animation.reset_interstage();
        }
        if !self.paused && !skip && self.scene.battle_status() == BattleStatus::Victory && !just_won
        {
            if self.session.is_mission() {
                self.animation.interstage(&mut self.scene, animation_steps);
            } else {
                self.scene.interstage_frame();
            }
        }

        // 1. Sky behind the scene, using the same view
        let sky_visible = !self.intro && before != BattleStatus::Victory;
        if sky_visible {
            self.sky = Some(self.scene.view_rays(None));
        }

        // 2. Mission 3D visual rendering
        if self.intro {
            self.scene.render_stage_intro(viewport, &mut self.buffer);
        } else if just_won {
            self.scene
                .render_completed_mission_frame(viewport, &mut self.buffer);
        } else if let Some(previous) = self
            .previous_visual
            .filter(|_| !self.paused && !skip && self.scene.is_simulating())
        {
            if self.session.is_mission() {
                let phase = self
                    .session
                    .mission()
                    .map_or(0, |session| session.clock.phase());
                let fraction = phase as f64 / crate::clock60::NANOS_PER_SECOND as f64;
                if sky_visible {
                    self.sky = Some(self.scene.view_rays(Some((previous, fraction))));
                }
                self.scene
                    .render_interpolated_at(previous, fraction, viewport, &mut self.buffer);
            } else {
                if sky_visible {
                    let fraction = self.scene.visual_fraction();
                    self.sky = Some(self.scene.view_rays(Some((previous, fraction))));
                }
                self.scene
                    .render_interpolated(previous, viewport, &mut self.buffer);
            }
        } else {
            self.scene.render(viewport, &mut self.buffer);
        }

        // 3. Dedicated Weapons & Systems status HUD
        if !self.intro && self.scene.battle_status() == BattleStatus::Playing {
            let missile_ammo = if let Some(session) = self.session.mission() {
                session
                    .world
                    .as_ref()
                    .map_or(0, |m| m.combat.player.missile_ammo)
            } else {
                0
            };
            let locked = if let Some(session) = self.session.mission() {
                session.world.as_ref().is_some_and(|m| {
                    m.combat.player.targets.iter().any(|t| {
                        t.active > 0
                            && t.phase != -1
                            && netwars_spatial::target_contact(&m.combat.player.flight.state, t.pos)
                                .lock
                    })
                })
            } else {
                false
            };
            self.status = ShipStatus {
                ammo: missile_ammo,
                locked,
                throttle: self.scene.state.throttle,
            };
            // The missile button shows the same state on a touch screen.
            if !self.touch {
                crate::hud60::render_weapons_hud(
                    &mut self.buffer,
                    missile_ammo,
                    locked,
                    false,
                    false,
                );
            }

            // Tactical Target Scanner HUD preview for tracked enemy
            if let Some(session) = self.session.mission() {
                if let Some(m) = session.world.as_ref() {
                    if let Some(target) = m
                        .combat
                        .player
                        .targets
                        .iter()
                        .find(|t| t.active > 0 && t.phase != -1)
                    {
                        let contact = netwars_spatial::target_contact(
                            &m.combat.player.flight.state,
                            target.pos,
                        );
                        let distance =
                            target_distance(m.combat.player.flight.state.pos, target.pos);
                        // The original names, in enemy type order.
                        let name = match target.active {
                            1 => "PIRATE",
                            2 => "FIGHTER",
                            3 => "GUARDIAN",
                            _ => "COMMANDER",
                        };
                        let kind = match target.active {
                            1 => crate::ship_models::ShipKind::Fighter,
                            2 => crate::ship_models::ShipKind::Interceptor,
                            3 => crate::ship_models::ShipKind::Raider,
                            4 => crate::ship_models::ShipKind::Carrier,
                            _ => crate::ship_models::ShipKind::Fighter,
                        };
                        let first = self.buffer.commands.len();
                        crate::ship_models::render_target_scanner(
                            &mut self.buffer,
                            name,
                            distance,
                            contact.lock,
                            self.elapsed_time as f32,
                            kind,
                            target.active as u32 * 0x1337,
                        );
                        self.buffer.spread_from(first, 0.0, self.spread);
                    }
                }
            }
        }

        // 4. Overlays & Modals
        if self.showcase {
            crate::ship_models::render_ship_showcase(
                &mut self.buffer,
                self.showcase_kind,
                self.showcase_seed,
                self.elapsed_time as f32,
            );
        } else if self.help && !self.intro && self.scene.battle_status() != BattleStatus::Victory {
            crate::hud60::render_help_modal(&mut self.buffer);
        } else if self.paused && !self.touch {
            crate::hud60::render_pause(&mut self.buffer);
        }

        if let Some((text, _)) = &self.banner {
            crate::hud60::render_banner(&mut self.buffer, text);
        }
        &self.buffer
    }
}
