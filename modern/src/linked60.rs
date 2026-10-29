//! Experimental 60 Hz linked-object motion and owner transitions.
use crate::{body_motion60::BodyMotion60, time60::FractionalStepper};
use netwars_spatial::{step_linked_object_model, Enemy, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Linked60 {
    pub state: Enemy,
    motion: BodyMotion60,
    explosion_age: FractionalStepper,
}

impl Linked60 {
    pub fn explosion_age_q16(&self) -> u32 {
        if self.state.phase == -1 {
            crate::explosion_age::visual_age_q16(self.state.visual_scale, &self.explosion_age)
        } else {
            0
        }
    }
    pub fn new(state: Enemy) -> Self {
        Self {
            state,
            motion: BodyMotion60::new(state.speed),
            explosion_age: FractionalStepper::default(),
        }
    }

    /// Returns false when a phase requires an owner that was not supplied.
    pub fn step(
        &mut self,
        home: Vec3,
        owner: Option<&Enemy>,
        observer: Vec3,
        model_exponent: i16,
    ) -> bool {
        if self.state.active == 0 {
            return true;
        }
        if self.state.phase == -1 {
            let increment = self.explosion_age.advance(0, 1) as i16;
            self.state.visual_scale = self.state.visual_scale.wrapping_add(increment);
            if self.state.visual_scale >= 64 {
                self.state.active = 0;
            }
            return true;
        }
        let Some(candidate) =
            step_linked_object_model(&self.state, home, owner, observer, model_exponent)
        else {
            return false;
        };
        self.state.phase = candidate.phase;
        self.state.active = candidate.active;
        self.motion.step(&mut self.state, &candidate, true);
        self.state.visual_scale =
            crate::rotation60::visual_range(self.state.pos, observer, model_exponent);
        true
    }
}
