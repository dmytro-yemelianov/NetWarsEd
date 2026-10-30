//! Independent practice session and its interactive frame handling.
use super::*;

impl Game {
    pub(super) fn practice60_frame(
        &mut self,
        dt: f64,
        input: &Input,
        window: (f32, f32),
    ) -> &RenderBuffer {
        if input.is_pressed(KeyCode::KeyQ) {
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
        if input.is_pressed(KeyCode::F3) {
            self.steering = self.steering.next_mode();
            self.set_banner(match self.steering {
                SteeringMode::Keyboard => "STEERING: KEYBOARD",
                SteeringMode::Mouse => "STEERING: MOUSE",
                SteeringMode::ReversedMouse => "STEERING: REVERSED MOUSE",
            });
        }
        if input.is_pressed(KeyCode::Escape) || input.is_pressed(KeyCode::F2) {
            self.paused = !self.paused;
            self.session
                .practice_mut()
                .expect("practice session")
                .clock
                .reset();
        }
        if input.is_pressed(KeyCode::KeyR) {
            self.scene = FlightScene::practice();
            let session = self.session.practice_mut().expect("practice session");
            session.world = Practice60::from_targets(self.scene.targets);
            session.clock.reset();
            session.ticks = 0;
            self.weapons.suspend();
        }
        let frame = input.frame(window);
        frame.sample_weapons(&mut self.weapons, self.paused);
        self.cue = None;
        // Alt or comma requests salvo fire: three projectiles at once on the next shot.
        let session = self.session.practice_mut().expect("practice session");
        session.world.set_salvo_request(
            input.is_held(KeyCode::AltLeft)
                || input.is_held(KeyCode::AltRight)
                || input.is_held(KeyCode::Comma),
        );
        if !self.paused {
            let elapsed = std::time::Duration::try_from_secs_f64(dt).unwrap_or_default();
            let batch = session
                .clock
                .advance(elapsed, crate::properties::MAX_CATCH_UP_STEPS);
            for _ in 0..batch.steps {
                let controls = frame.pilot_input(&mut self.weapons);
                let event = session.world.step_controls(
                    controls.flight,
                    controls.missile,
                    frame.mouse_aim(self.steering),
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
            session.world.flight.state,
            session.world.targets,
            session.world.display_shots(),
            session.world.display_missiles(),
            session.world.missile_ammo,
            session.ticks,
        );
        self.buffer.clear();
        let viewport = Viewport::new(
            crate::properties::LOGICAL_WIDTH,
            crate::properties::LOGICAL_HEIGHT,
        );
        self.scene.render(&viewport, &mut self.buffer);
        // Modern HUD overlay.
        let locked = session.world.targets.iter().any(|target| {
            target.active > 0
                && target.phase != -1
                && netwars_spatial::target_contact(&session.world.flight.state, target.pos).lock
        });
        crate::hud60::render_reticle(&mut self.buffer, locked);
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
        if self.help {
            crate::hud60::render_help(&mut self.buffer);
        }
        self.update_banner(dt);
        if let Some((text, _)) = &self.banner {
            crate::hud60::render_banner(&mut self.buffer, text);
        }
        &self.buffer
    }
}
