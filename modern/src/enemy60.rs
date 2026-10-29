//! 60 Hz fighter/guard mechanics.
use crate::{body_motion60::BodyMotion60, time60::FractionalStepper};
use netwars_spatial::{step_enemy_model, Enemy, Shot, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Enemy60 {
    pub state: Enemy,
    motion: BodyMotion60,
    explosion_age: FractionalStepper,
}

impl Enemy60 {
    pub fn explosion_age_q16(&self) -> u32 {
        if self.state.phase == -1 {
            crate::explosion_age::visual_age_q16(self.state.visual_scale, &self.explosion_age)
        } else {
            0
        }
    }
    /// This first implementation covers the fighter and guard, whose recovered
    /// guidance rules do not use roll. Raiders have separate linked-object rules.
    pub fn new(state: Enemy) -> Option<Self> {
        if !matches!(state.active, 2 | 3) || state.roll_rate != 0 {
            return None;
        }
        Some(Self {
            state,
            motion: BodyMotion60::new(state.speed),
            explosion_age: FractionalStepper::default(),
        })
    }

    /// The caller supplies the original-rate decision edge and its global tick
    /// so firing cadence stays independent of the 60 Hz motion frequency.
    pub fn step(
        &mut self,
        observer: Vec3,
        reference_tick: u16,
        decision_edge: bool,
        shot_available: bool,
        waypoint: Vec3,
        model_exponent: i16,
    ) -> Option<Shot> {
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
            return None;
        }
        let result = step_enemy_model(
            &self.state,
            observer,
            reference_tick,
            shot_available && decision_edge,
            waypoint,
            model_exponent,
        );
        let candidate = result.state;
        self.state.phase = candidate.phase;
        let instant = self.state.active == 3
            && candidate.speed == candidate.speed_limit
            && candidate.speed != self.state.speed;
        self.motion.step(&mut self.state, &candidate, instant);
        self.state.visual_scale =
            crate::rotation60::visual_range(self.state.pos, observer, model_exponent);
        result.shot
    }
}
