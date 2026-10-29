//! Shared time-scaled movement for guided missiles and NPC bodies.
use crate::{
    motion60::Motion60,
    rotation_integrator60::RotationIntegrator60,
    time60::{FractionalStepper, AXIS_RATE_UNIT},
};
use netwars_spatial::{Missile, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BodyMotion60 {
    motion: Motion60,
    rotation: RotationIntegrator60,
    acceleration: FractionalStepper,
    speed_q16: i64,
}

impl BodyMotion60 {
    pub(crate) fn new(speed: i16) -> Self {
        Self {
            motion: Motion60::default(),
            rotation: RotationIntegrator60::default(),
            acceleration: FractionalStepper::default(),
            speed_q16: i64::from(speed) * AXIS_RATE_UNIT,
        }
    }

    pub(crate) fn step(&mut self, state: &mut Missile, candidate: &Missile, instant_speed: bool) {
        let speed_delta = i64::from(candidate.speed) - i64::from(state.speed);
        if instant_speed {
            self.speed_q16 = i64::from(candidate.speed) * AXIS_RATE_UNIT;
            self.acceleration.reset();
        } else {
            self.speed_q16 = self
                .acceleration
                .advance(self.speed_q16, speed_delta * AXIS_RATE_UNIT);
        }
        state.speed = (self.speed_q16 / AXIS_RATE_UNIT) as i16;
        state.pitch_rate = candidate.pitch_rate;
        state.roll_rate = candidate.roll_rate;
        state.yaw_rate = candidate.yaw_rate;
        state.basis = self.rotation.step_3axis(
            state.basis,
            [
                i64::from(candidate.pitch_rate) * AXIS_RATE_UNIT,
                i64::from(candidate.roll_rate) * AXIS_RATE_UNIT,
                i64::from(candidate.yaw_rate) * AXIS_RATE_UNIT,
            ],
        );
        self.drift(state);
    }

    pub(crate) fn drift(&mut self, state: &mut Missile) {
        let forward = state.basis.forward;
        let speed = i64::from(state.speed);
        state.pos = self.motion.step(
            state.pos,
            Vec3 {
                x: i64::from(forward.x) * speed,
                y: i64::from(forward.y) * speed,
                z: i64::from(forward.z) * speed,
            },
        );
    }
}
