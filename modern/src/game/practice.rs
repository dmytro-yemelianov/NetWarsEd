//! Independent practice session and its interactive frame handling.
use crate::ship_models::{render_hull, ShipKind, world_to_screen};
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
        // Alt requests salvo fire: three projectiles at once on the next shot.
        let session = self.session.practice_mut().expect("practice session");
        session.world.set_salvo_request(input.is_held(KeyCode::Comma));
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
        // Procedural ship hulls: player in the center, targets in the distance.
        let player_pos = session.world.flight.state.pos;
        render_hull(
            &mut self.buffer,
            ShipKind::Fighter,
            world_to_screen((
                player_pos.x as f32,
                player_pos.y as f32,
                player_pos.z as f32,
            )),
            0.0,
            3.0,
            player_pos.z as f32,
        );
        for target in &session.world.targets {
            if target.active > 0 && target.phase != -1 {
                let kind = match target.active {
                    1 => ShipKind::Carrier,
                    3 => ShipKind::Raider,
                    4 => ShipKind::Interceptor,
                    _ => ShipKind::Fighter,
                };
                render_hull(
                    &mut self.buffer,
                    kind,
                    world_to_screen((
                        target.pos.x as f32,
                        target.pos.y as f32,
                        target.pos.z as f32,
                    )),
                    0.0,
                    2.0,
                    target.pos.z as f32,
                );
            }
        }
        if self.help {
            self.buffer.add_text(
                "60 HZ PRACTICE: MOUSE STEER, W/S THRUST, Q/E ROLL, COMMA SALVO, LMB FIRE, RMB MISSILE",
                Point2D::new(8.0, 335.0),
                8.0,
                Color::WHITE,
            );
        }
        &self.buffer
    }
}
