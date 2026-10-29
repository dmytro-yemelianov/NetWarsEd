//! Experimental 60 Hz type-1/type-4 raider and linked-object decisions.
use crate::{body_motion60::BodyMotion60, time60::FractionalStepper};
use netwars_spatial::{step_raider_model, Enemy, RaiderOutput, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Raider60 {
    pub state: Enemy,
    motion: BodyMotion60,
    explosion_age: FractionalStepper,
}

impl Raider60 {
    pub fn explosion_age_q16(&self) -> u32 {
        if self.state.phase == -1 {
            crate::explosion_age::visual_age_q16(self.state.visual_scale, &self.explosion_age)
        } else {
            0
        }
    }
    pub fn new(state: Enemy) -> Option<Self> {
        if !matches!(state.active, 1 | 4) || state.roll_rate != 0 {
            return None;
        }
        Some(Self {
            state,
            motion: BodyMotion60::new(state.speed),
            explosion_age: FractionalStepper::default(),
        })
    }

    /// Linked-object selection and pool allocation remain the caller's job.
    /// Gun requests are emitted only on a decision edge to preserve cadence.
    pub fn step(
        &mut self,
        observer: Vec3,
        linked: Option<Enemy>,
        missile_available: bool,
        shot_available: bool,
        decision_edge: bool,
        model_exponent: i16,
    ) -> Option<RaiderOutput> {
        if self.state.active == 0 {
            return None;
        }
        if self.state.phase == -1 {
            let increment = self.explosion_age.advance(0, 1) as i16;
            self.state.visual_scale = self.state.visual_scale.wrapping_add(increment);
            if self.state.visual_scale > 64 {
                self.state.active = 0;
            }
            self.motion.drift(&mut self.state);
            return Some(RaiderOutput {
                state: self.state,
                linked,
                claimed: false,
                removed: false,
                missile_requested: false,
                shot: None,
            });
        }
        let mut result = step_raider_model(
            &self.state,
            observer,
            linked,
            missile_available,
            shot_available && decision_edge,
            model_exponent,
        )?;
        let candidate = result.state;
        let instant = candidate.speed == 0 && candidate.phase != self.state.phase;
        self.state.phase = candidate.phase;
        self.state.active = candidate.active;
        self.state.acceleration = candidate.acceleration;
        self.motion.step(&mut self.state, &candidate, instant);
        self.state.visual_scale =
            crate::rotation60::visual_range(self.state.pos, observer, model_exponent);
        result.state = self.state;
        Some(result)
    }
}
