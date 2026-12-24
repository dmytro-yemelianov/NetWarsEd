//! Autonomous AI Bot Controller for single-player engagements.
//!
//! Provides proportional steering, target acquisition, and weapon firing
//! within strict kernel input bounds (MAX_TURN = 2048, MAX_THRUST = 1024).

use netwars_ir::combat::{
    relative_axis, Ruleset, ShipInput, State as GameState, MAX_SHIPS, MAX_THRUST, MAX_TURN,
};
use std::f32::consts::PI;

pub struct BotController {
    pub slot: usize,
    pub fire_tolerance_bam: i16,
    pub max_engagement_range: f32,
    pub desired_standoff_range: f32,
}

impl BotController {
    pub fn new(slot: usize) -> Self {
        Self {
            slot,
            fire_tolerance_bam: 1024, // ~5.6 degrees
            max_engagement_range: 1100.0,
            desired_standoff_range: 500.0,
        }
    }

    /// Evaluates current world state and generates a verified bounded ShipInput.
    pub fn update(&self, state: &GameState) -> ShipInput {
        self.update_for(Ruleset::ArenaV2, state)
    }

    pub fn update_for(&self, ruleset: Ruleset, state: &GameState) -> ShipInput {
        if self.slot >= MAX_SHIPS {
            return ShipInput {
                turn: 0,
                thrust: 0,
                fire: false,
                brake: false,
            };
        }

        let bot = &state.ships[self.slot];
        if !bot.alive {
            return ShipInput {
                turn: 0,
                thrust: 0,
                fire: false,
                brake: false,
            };
        }

        let bot_x = bot.pos.x as f32 / 65536.0;
        let bot_y = bot.pos.y as f32 / 65536.0;

        // 1. Target Acquisition: find closest alive opponent ship
        let mut closest_target: Option<(usize, f32, f32, f32)> = None;

        for (i, other) in state.ships.iter().enumerate() {
            if i == self.slot || !other.alive {
                continue;
            }

            let ox = other.pos.x as f32 / 65536.0;
            let oy = other.pos.y as f32 / 65536.0;

            let dx = if ruleset == Ruleset::ArenaV2 {
                relative_axis(other.pos.x, bot.pos.x) as f32 / 65536.0
            } else {
                ox - bot_x
            };
            let dy = if ruleset == Ruleset::ArenaV2 {
                relative_axis(other.pos.y, bot.pos.y) as f32 / 65536.0
            } else {
                oy - bot_y
            };
            let dist_sq = dx * dx + dy * dy;

            match closest_target {
                Some((_, _, _, best_sq)) if dist_sq >= best_sq => {}
                _ => {
                    closest_target = Some((i, dx, dy, dist_sq));
                }
            }
        }

        let (dx, dy, dist) = match closest_target {
            Some((_, dx, dy, dist_sq)) => (dx, dy, dist_sq.sqrt()),
            None => {
                // No target: cruise gently
                return ShipInput {
                    turn: 0,
                    thrust: (MAX_THRUST / 4).clamp(0, MAX_THRUST),
                    fire: false,
                    brake: false,
                };
            }
        };

        // 2. Heading Angle Calculation
        // Target angle in radians [-PI, PI]
        let target_angle_rad = dy.atan2(dx);
        // Normalize to [0, 2*PI)
        let norm_angle = if target_angle_rad < 0.0 {
            target_angle_rad + 2.0 * PI
        } else {
            target_angle_rad
        };

        // Convert target angle to BAM [0, 65535]
        let target_bam = ((norm_angle / (2.0 * PI)) * 65536.0) as u16;

        // Signed angular error in [-32768, 32767]
        let angle_err = i32::from(target_bam.wrapping_sub(bot.heading) as i16);

        // 3. Proportional Steering Control
        // K_p gain = 0.25 (scaled for BAM units)
        let p_turn = (angle_err / 4).clamp(-MAX_TURN, MAX_TURN);

        let vx = bot.vel.x as f32 / 65536.0;
        let vy = bot.vel.y as f32 / 65536.0;
        let radial = (vx * dx + vy * dy) / dist.max(1.0);
        let lateral = (vx * dy - vy * dx) / dist.max(1.0);
        let brake = ruleset == Ruleset::ArenaV2
            && (dist < self.desired_standoff_range || lateral.abs() > 1.0 || radial < -0.5);

        // 4. Thrust Management
        let aligned = ruleset == Ruleset::LegacyV1 || angle_err.abs() < 4096;
        let p_thrust = if dist > self.desired_standoff_range && aligned && !brake {
            // Accelerate towards target if far
            (MAX_THRUST / 2).clamp(0, MAX_THRUST)
        } else {
            // Coast when within standoff range
            0
        };

        // 5. Weapon Fire Decision
        let in_firing_cone = angle_err.abs() <= i32::from(self.fire_tolerance_bam);
        let in_range = dist <= self.max_engagement_range;
        let fire = in_firing_cone && in_range && bot.cooldown == 0;

        ShipInput {
            turn: p_turn,
            thrust: p_thrust,
            fire,
            brake,
        }
    }
}
