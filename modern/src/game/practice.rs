//! Independent practice session and its interactive frame handling.
use super::*;

impl Game {
    pub(super) fn practice60_frame(
        &mut self,
        dt: f64,
        input: &Input,
        window: (f32, f32),
    ) -> &RenderBuffer {
        // Q alone is Roll CCW and Ctrl is the brake, so only Cmd/Super+Q quits.
        if (input.is_held(KeyCode::SuperLeft) || input.is_held(KeyCode::SuperRight))
            && input.is_pressed(KeyCode::KeyQ)
        {
            self.quit = true;
        }

        if input.is_pressed(KeyCode::KeyM) {
            self.muted = !self.muted;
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
        if input.is_pressed(KeyCode::Equal) || input.is_pressed(KeyCode::NumpadAdd) {
            self.scene.zoom_radar(true);
        }
        if input.is_pressed(KeyCode::Minus) || input.is_pressed(KeyCode::NumpadSubtract) {
            self.scene.zoom_radar(false);
        }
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
        if input.is_pressed(KeyCode::F3) {
            self.steering = self.steering.next_mode();
            self.set_banner(match self.steering {
                SteeringMode::Keyboard => "STEERING: KEYBOARD",
                SteeringMode::Mouse => "STEERING: MOUSE",
                SteeringMode::ReversedMouse => "STEERING: REVERSED MOUSE",
            });
        }
        if (self.help || self.showcase) && input.is_pressed(KeyCode::Escape) {
            self.help = false;
            self.showcase = false;
        } else if input.is_pressed(KeyCode::Escape) || input.is_pressed(KeyCode::F2) {
            self.paused = !self.paused;
            self.session
                .practice_mut()
                .expect("practice session")
                .clock
                .reset();
        }
        if input.is_pressed(KeyCode::KeyR) && !self.showcase {
            self.scene = practice_scene();
            let session = self.session.practice_mut().expect("practice session");
            session.world = Practice60::from_targets(self.scene.targets);
            session.clock.reset();
            session.ticks = 0;
            self.weapons.suspend();
        }
        let frame = input.frame(window, self.wide);
        frame.sample_weapons(&mut self.weapons, self.paused || self.showcase);
        self.cue = None;

        // Roll keys: Q for CCW, E for CW
        let roll_ccw = input.is_held(KeyCode::KeyQ);
        let roll_cw = input.is_held(KeyCode::KeyE);

        // Alt or comma requests salvo fire: three projectiles at once on the next shot.
        let session = self.session.practice_mut().expect("practice session");
        session.world.set_salvo_request(
            input.is_held(KeyCode::AltLeft)
                || input.is_held(KeyCode::AltRight)
                || input.is_held(KeyCode::Comma),
        );
        let salvo_armed = session.world.salvo_request;

        if !self.paused && !self.showcase {
            let elapsed = std::time::Duration::try_from_secs_f64(dt).unwrap_or_default();
            let batch = session
                .clock
                .advance(elapsed, crate::properties::MAX_CATCH_UP_STEPS);
            for _ in 0..batch.steps {
                let mut controls = frame.pilot_input(&mut self.weapons);
                let ship = &mut session.world.flight;
                let step = crate::control60::ControlRates60::THROTTLE_STEP;
                if let Some(speed) = input.touch.speed_keys(ship.state.throttle, step) {
                    (controls.flight.accelerate, controls.flight.decelerate) = speed;
                }
                if let Some(throttle) = input.touch.throttle() {
                    ship.settle_throttle(throttle);
                }
                let event = session.world.step_controls_with_roll(
                    controls.flight,
                    controls.missile,
                    frame.mouse_aim(self.steering),
                    roll_ccw,
                    roll_cw,
                );
                if event.destroyed > 0 {
                    self.cue = Some(SpeakerCue::Explosion);
                } else if event.fired {
                    self.cue = Some(SpeakerCue::Shot);
                }
                session.ticks = session.ticks.wrapping_add(1);
            }
        }
        self.scene.present_practice_snapshot(
            session.world.flight.view_state(),
            session.world.targets,
            session.world.display_shots(),
            session.world.display_missiles(),
            session.world.missile_ammo,
            session.ticks,
        );

        self.buffer.clear();

        // 1. Sky behind the scene, using the same view
        self.sky = Some(self.scene.view_rays(None));

        // 2. Practice environment geometry & targets
        let viewport = Viewport::new(
            crate::properties::LOGICAL_WIDTH,
            crate::properties::LOGICAL_HEIGHT,
        );
        self.scene.render(&viewport, &mut self.buffer);

        // 3. Modern HUD overlay
        let locked = session.world.targets.iter().any(|target| {
            target.active > 0
                && target.phase != -1
                && netwars_spatial::target_contact(&session.world.flight.state, target.pos).lock
        });
        crate::hud60::render_reticle(&mut self.buffer, locked);
        self.status = crate::touch::ShipStatus {
            ammo: session.world.missile_ammo,
            locked,
            throttle: session.world.flight.state.throttle,
        };

        let live = session.world.targets.iter();
        crate::hud60::render_practice_status(
            &mut self.buffer,
            live.filter(|t| t.active > 0 && t.phase != -1).count(),
            session.world.missile_ammo,
            session.world.flight.state.throttle,
        );

        // Dedicated Weapons & Systems status HUD
        crate::hud60::render_weapons_hud(
            &mut self.buffer,
            session.world.missile_ammo,
            locked,
            salvo_armed,
            true,
        );

        // Tactical Target Scanner HUD preview for first live drone
        if let Some((idx, target)) = session
            .world
            .targets
            .iter()
            .enumerate()
            .find(|(_, t)| t.active > 0 && t.phase != -1)
        {
            let contact = netwars_spatial::target_contact(&session.world.flight.state, target.pos);
            let distance = target_distance(session.world.flight.state.pos, target.pos);
            let kind = match idx % 5 {
                0 => crate::ship_models::ShipKind::Fighter,
                1 => crate::ship_models::ShipKind::Interceptor,
                2 => crate::ship_models::ShipKind::Raider,
                3 => crate::ship_models::ShipKind::Carrier,
                _ => crate::ship_models::ShipKind::Asteroid,
            };
            crate::ship_models::render_target_scanner(
                &mut self.buffer,
                format!("DRONE T{}", idx + 1).as_str(),
                distance,
                contact.lock,
                self.elapsed_time as f32,
                kind,
                (idx as u32 + 1).wrapping_mul(0x1337),
            );
        }

        let all_cleared = session
            .world
            .targets
            .iter()
            .all(|target| target.active == 0 || target.phase == -1);
        if all_cleared {
            crate::hud60::render_notice(
                &mut self.buffer,
                Some("TRAINING COMPLETE - PRESS R TO RESET"),
            );
        }

        if self.showcase {
            crate::ship_models::render_ship_showcase(
                &mut self.buffer,
                self.showcase_kind,
                self.showcase_seed,
                self.elapsed_time as f32,
            );
        } else if self.help {
            crate::hud60::render_help_modal(&mut self.buffer);
        } else if self.paused {
            crate::hud60::render_pause(&mut self.buffer);
        }

        self.update_banner(dt);
        if let Some((text, _)) = &self.banner {
            crate::hud60::render_banner(&mut self.buffer, text);
        }
        &self.buffer
    }
}
