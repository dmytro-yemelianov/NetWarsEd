//! 100 Hz simulation presentation loop and scene renderer.

use crate::bot::BotController;
use crate::camera::Camera;
use crate::draw::{Color, RenderBuffer, Viewport};
use crate::hud::Hud;
use crate::mesh::{interceptor, projectile, scout, WireframeMesh};
use netwars_kernel::step::{step, Event, JointInput, ShipInput, StepError};
use netwars_kernel::store::spawn_ship;
use netwars_kernel::types::{GameState, MAX_SHIPS};
use std::f32::consts::PI;

pub const TICK_DURATION_SECS: f32 = 0.010; // 100 Hz (10 ms per tick)

pub struct GameEngine {
    pub state: GameState,
    pub player_slot: usize,
    pub bots: [Option<BotController>; MAX_SHIPS],
    pub hud: Hud,
    pub accumulator: f32,
    pub tick_count: u64,
    pub player_mesh: WireframeMesh,
    pub enemy_mesh: WireframeMesh,
    pub projectile_mesh: WireframeMesh,
    pub recent_events: Vec<Event>,
}

impl GameEngine {
    /// Creates a new game instance with player at player_slot and autonomous bots in bot_slots.
    pub fn new(player_slot: usize, bot_slots: &[usize]) -> Self {
        let mut state = GameState::empty();

        // Spawn player ship at origin
        let _player_h = spawn_ship(&mut state, 0, 0, 0);
        state.ships[player_slot].hp = 4;

        // Spawn bots at standard tactical standoff offsets
        let bot_spawns = [
            (2500 * 65536, 1800 * 65536, 32768),   // facing West
            (-2500 * 65536, 2200 * 65536, 49152),  // facing South
            (0, -3000 * 65536, 16384),             // facing North
        ];

        let mut bots: [Option<BotController>; MAX_SHIPS] = [None, None, None, None];
        let mut spawn_idx = 0;

        for &slot in bot_slots {
            if slot < MAX_SHIPS && slot != player_slot {
                let (sx, sy, sh) = bot_spawns[spawn_idx % bot_spawns.len()];
                spawn_idx += 1;
                spawn_ship(&mut state, sx, sy, sh as u16);
                state.ships[slot].hp = 4;
                bots[slot] = Some(BotController::new(slot));
            }
        }

        Self {
            state,
            player_slot,
            bots,
            hud: Hud::new(),
            accumulator: 0.0,
            tick_count: 0,
            player_mesh: interceptor(),
            enemy_mesh: scout(),
            projectile_mesh: projectile(),
            recent_events: Vec::new(),
        }
    }

    /// Advances simulation by wall-clock delta dt seconds, consuming fixed 10ms steps.
    pub fn update(
        &mut self,
        dt: f32,
        player_input: ShipInput,
    ) -> Result<usize, StepError> {
        self.accumulator += dt;
        let mut steps_run = 0;
        self.recent_events.clear();

        while self.accumulator >= TICK_DURATION_SECS {
            let mut joint = JointInput {
                ships: [
                    ShipInput { turn: 0, thrust: 0, fire: false },
                    ShipInput { turn: 0, thrust: 0, fire: false },
                    ShipInput { turn: 0, thrust: 0, fire: false },
                    ShipInput { turn: 0, thrust: 0, fire: false },
                ],
            };

            // Player input
            if self.player_slot < MAX_SHIPS {
                joint.ships[self.player_slot] = player_input;
            }

            // AI Bot inputs
            for i in 0..MAX_SHIPS {
                if let Some(bot) = &self.bots[i] {
                    joint.ships[i] = bot.update(&self.state);
                }
            }

            let outcome = step(&mut self.state, &joint)?;
            for i in 0..outcome.event_count {
                self.recent_events.push(outcome.events[i]);
            }

            self.accumulator -= TICK_DURATION_SECS;
            self.tick_count += 1;
            steps_run += 1;
        }

        Ok(steps_run)
    }

    /// Renders 3D wireframe ships, projectiles, and tactical 2D HUD into RenderBuffer.
    pub fn render_scene(&self, vp: &Viewport, buf: &mut RenderBuffer) {
        let player = &self.state.ships[self.player_slot];
        let p_x = player.pos.x as f32 / 65536.0;
        let p_y = player.pos.y as f32 / 65536.0;
        let heading_rad = (player.heading as f32) * (2.0 * PI / 65536.0);

        // Chase camera positioned behind player ship
        let cam = Camera::new_chase(p_x, p_y, heading_rad, 260.0, 75.0);

        // 1. Render all live ships
        for (i, ship) in self.state.ships.iter().enumerate() {
            if !ship.alive {
                continue;
            }

            let sx = ship.pos.x as f32 / 65536.0;
            let sy = ship.pos.y as f32 / 65536.0;
            let sh_rad = (ship.heading as f32) * (2.0 * PI / 65536.0);

            let mesh = if i == self.player_slot {
                &self.player_mesh
            } else {
                &self.enemy_mesh
            };

            let lines = mesh.transform_to_world(sx, sy, 0.0, sh_rad);
            let color = mesh.default_color;

            for (w1, w2) in lines {
                if let Some((s1, s2)) = cam.project_line(w1, w2, vp) {
                    buf.add_line(s1, s2, color, 1.5);
                }
            }
        }

        // 2. Render all active projectiles
        for proj in self.state.projectiles.iter() {
            if !proj.alive {
                continue;
            }

            let px = proj.pos.x as f32 / 65536.0;
            let py = proj.pos.y as f32 / 65536.0;
            let vx = proj.vel.x as f32 / 65536.0;
            let vy = proj.vel.y as f32 / 65536.0;
            let p_heading_rad = vy.atan2(vx);

            let lines = self.projectile_mesh.transform_to_world(px, py, 0.0, p_heading_rad);
            for (w1, w2) in lines {
                if let Some((s1, s2)) = cam.project_line(w1, w2, vp) {
                    buf.add_line(s1, s2, Color::YELLOW, 2.0);
                }
            }
        }

        // 3. Render 2D tactical HUD overlay
        self.hud.render(&self.state, self.player_slot, vp, buf);
    }
}
