//! Autonomous AI Bot Controller for single-player engagements.
//!
//! Provides proportional steering, target acquisition, and weapon firing
//! within strict kernel input bounds (MAX_TURN = 2048, MAX_THRUST = 1024).

use netwars_kernel::step::{MAX_THRUST, MAX_TURN, ShipInput};
use netwars_kernel::types::{GameState, MAX_SHIPS};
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
            max_engagement_range: 3500.0,
            desired_standoff_range: 500.0,
        }
    }

    /// Evaluates current world state and generates a verified bounded ShipInput.
    pub fn update(&self, state: &GameState) -> ShipInput {
        if self.slot >= MAX_SHIPS {
            return ShipInput {
                turn: 0,
                thrust: 0,
                fire: false,
            };
        }

        let bot = &state.ships[self.slot];
        if !bot.alive {
            return ShipInput {
                turn: 0,
                thrust: 0,
                fire: false,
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

            let dx = ox - bot_x;
            let dy = oy - bot_y;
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
                    thrust: (MAX_THRUST / 4).clamp(-MAX_THRUST, MAX_THRUST),
                    fire: false,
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
        let angle_err = (target_bam.wrapping_sub(bot.heading)) as i16;

        // 3. Proportional Steering Control
        // K_p gain = 0.25 (scaled for BAM units)
        let p_turn = (angle_err as i32 / 4).clamp(-MAX_TURN as i32, MAX_TURN as i32) as i16;

        // 4. Thrust Management
        let p_thrust = if dist > self.desired_standoff_range {
            // Accelerate towards target if far
            (MAX_THRUST / 2).clamp(-MAX_THRUST, MAX_THRUST)
        } else if dist < self.desired_standoff_range * 0.5 {
            // Decelerate if crowding target
            (-MAX_THRUST / 4).clamp(-MAX_THRUST, MAX_THRUST)
        } else {
            0
        };

        // 5. Weapon Fire Decision
        let in_firing_cone = angle_err.abs() <= self.fire_tolerance_bam;
        let in_range = dist <= self.max_engagement_range;
        let fire = in_firing_cone && in_range && bot.cooldown == 0;

        ShipInput {
            turn: p_turn,
            thrust: p_thrust,
            fire,
        }
    }
}
