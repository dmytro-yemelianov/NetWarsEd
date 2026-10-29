//! Experimental 60 Hz pickup lifecycle and original resource rewards.
use crate::{
    rotation_integrator60::RotationIntegrator60,
    time60::{FractionalStepper, AXIS_RATE_UNIT},
};
use netwars_spatial::{step_pickup, Enemy, PickupResources, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pickup60 {
    pub state: Enemy,
    rotation: RotationIntegrator60,
    explosion_age: FractionalStepper,
}

impl Default for Pickup60 {
    fn default() -> Self {
        Self::new(Enemy::default())
    }
}

impl Pickup60 {
    pub fn explosion_age_q16(&self) -> u32 {
        if self.state.active < 0 {
            crate::explosion_age::visual_age_q16(self.state.visual_scale, &self.explosion_age)
        } else {
            0
        }
    }
    pub fn new(state: Enemy) -> Self {
        Self {
            state,
            rotation: RotationIntegrator60::default(),
            explosion_age: FractionalStepper::default(),
        }
    }

    pub fn step(&mut self, player: Vec3, immunity: i16, resources: &mut PickupResources) -> bool {
        if self.state.active == 0 {
            return false;
        }
        if self.state.active < 0 {
            let increment = self.explosion_age.advance(0, 1) as i16;
            self.state.visual_scale = self.state.visual_scale.wrapping_add(increment);
            if self.state.visual_scale > 64 {
                self.state.active = 0;
                self.state.visual_scale = 0;
            }
            return false;
        }
        let result = step_pickup(&self.state, player, immunity, true, *resources);
        self.state.basis = self
            .rotation
            .step(self.state.basis, [0, 32 * AXIS_RATE_UNIT]);
        self.state.active = result.state.active;
        self.state.visual_scale = crate::rotation60::visual_range(self.state.pos, player, 0);
        *resources = result.resources;
        result.collected
    }
}
