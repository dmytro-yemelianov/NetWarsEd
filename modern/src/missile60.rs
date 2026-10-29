//! Experimental high-frequency guided missile used by the practice preview.
//!
//! Guidance and target-hit decisions come from the original generated IR.
//! Rotation, acceleration and movement integrate their per-DOS-step values
//! over smaller intervals. This currently supports the player missile's
//! zero-roll launch state only.
use crate::{body_motion60::BodyMotion60, time60::FractionalStepper};
use netwars_spatial::{step_missile, Missile, Target, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Missile60 {
    pub state: Missile,
    motion: BodyMotion60,
    explosion_age: FractionalStepper,
}

impl Missile60 {
    pub fn explosion_age_q16(&self) -> u32 {
        if self.state.phase == -1 {
            crate::explosion_age::visual_age_q16(self.state.visual_scale, &self.explosion_age)
        } else {
            0
        }
    }
    pub fn new(state: Missile) -> Option<Self> {
        if state.roll_rate != 0 {
            return None;
        }
        Some(Self {
            state,
            motion: BodyMotion60::new(state.speed),
            explosion_age: FractionalStepper::default(),
        })
    }

    /// Advances one update and returns whether the target was hit.
    pub fn step(&mut self, target: &mut Target, observer: Vec3) -> bool {
        if self.state.active <= 0 {
            return false;
        }
        if self.state.phase == -1 {
            let increment = self.explosion_age.advance(0, 1) as i16;
            self.state.visual_scale = self.state.visual_scale.wrapping_add(increment);
            if self.state.visual_scale > 64 {
                self.state.active = 0;
            }
            return false;
        }
        let original = step_missile(&self.state, *target, observer);
        if original.hit {
            self.state = original.state;
            target.hp = original.target_hp;
            target.phase = original.target_phase;
            return true;
        }
        let candidate = original.state;
        self.state.phase = candidate.phase;
        self.state.active = candidate.active;
        if self.state.active <= 0 {
            return false;
        }
        self.motion.step(&mut self.state, &candidate, false);
        self.state.visual_scale = crate::rotation60::visual_range(self.state.pos, observer, 0);
        false
    }
}
