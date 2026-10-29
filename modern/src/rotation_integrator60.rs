//! Shared fractional pitch/yaw integration for 60 Hz moving bodies.
use crate::{
    rotation60::rotate_basis_3axis,
    time60::{normalise_basis, FractionalStepper, AXIS_RATE_UNIT},
};
use netwars_spatial::Basis;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RotationIntegrator60 {
    integrators: [FractionalStepper; 3],
    angles_q16: [i64; 3],
    applied_angles: [i64; 3],
    steps: u8,
}

impl RotationIntegrator60 {
    pub(crate) fn step(&mut self, basis: Basis, rates: [i64; 2]) -> Basis {
        self.step_3axis(basis, [rates[0], 0, rates[1]])
    }

    pub(crate) fn step_3axis(&mut self, basis: Basis, rates: [i64; 3]) -> Basis {
        let mut delta = [0i16; 3];
        for axis in 0..3 {
            self.angles_q16[axis] =
                self.integrators[axis].advance(self.angles_q16[axis], rates[axis]);
            let whole = self.angles_q16[axis] / AXIS_RATE_UNIT;
            delta[axis] =
                i16::try_from(whole - self.applied_angles[axis]).expect("bounded angular rate");
            self.applied_angles[axis] = whole;
        }
        let mut basis = rotate_basis_3axis(basis, delta[0], delta[1], delta[2]);
        self.steps += 1;
        if u128::from(self.steps) == crate::clock60::SIMULATION_HZ {
            basis = normalise_basis(basis);
            self.steps = 0;
        }
        basis
    }
}
