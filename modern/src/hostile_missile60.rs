//! Experimental 60 Hz hostile guided missile.
use crate::{body_motion60::BodyMotion60, clock60::ReferencePulse60, time60::FractionalStepper};
use netwars_spatial::{step_hostile_missile, Missile, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostileMissile60 {
    pub state: Missile,
    motion: BodyMotion60,
    explosion_age: FractionalStepper,
    lifetime_clock: ReferencePulse60,
}

impl HostileMissile60 {
    pub fn explosion_age_q16(&self) -> u32 {
        if self.state.phase == -1 {
            crate::explosion_age::visual_age_q16(self.state.visual_scale, &self.explosion_age)
        } else {
            0
        }
    }
    pub fn new(state: Missile) -> Option<Self> {
        if !matches!(state.active, 1 | 2) || state.roll_rate != 0 {
            return None;
        }
        Some(Self {
            state,
            motion: BodyMotion60::new(state.speed),
            explosion_age: FractionalStepper::default(),
            lifetime_clock: ReferencePulse60::default(),
        })
    }

    /// Update guidance and movement; apply the original range-based hit at the
    /// actual 60 Hz position rather than at a full-DOS-tick prediction.
    pub fn step(&mut self, player: Vec3, shields: &mut i16) -> bool {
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
        // Zero shields suppresses the original routine's hit side effect while
        // retaining its Lean-generated guidance and retirement decisions.
        let retirement_edge = self.lifetime_clock.step();
        let candidate = step_hostile_missile(&self.state, player, 0).state;
        self.motion.step(&mut self.state, &candidate, false);
        self.state.visual_scale = crate::rotation60::visual_range(self.state.pos, player, 0);
        if self.state.active == 1 && self.state.visual_scale < 0 && retirement_edge {
            self.state.active = 0;
        }
        if self.state.visual_scale > 5 && *shields > 0 {
            *shields -= 1;
            self.state.phase = -1;
            self.state.visual_scale = 0;
            true
        } else {
            false
        }
    }
}
