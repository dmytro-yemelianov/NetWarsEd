//! Shared fractional pitch/yaw integration for 60 Hz moving bodies.
use crate::{
    rotation60::rotate_basis_3axis,
    time60::{normalise_basis, FractionalStepper, AXIS_RATE_UNIT},
};
use netwars_spatial::{Axis3, Basis};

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

    /// `basis` turned by the part of the angle that is still less than one original
    /// unit. The simulation turns in whole units, which are several pixels wide on
    /// the screen, so a slow turn would visibly jump. Only for drawing.
    pub(crate) fn view(&self, basis: Basis) -> Basis {
        type Vector = [f64; 3];
        fn vector(a: Axis3) -> Vector {
            [a.x, a.y, a.z].map(f64::from)
        }
        fn cross(a: Vector, b: Vector) -> Vector {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        }
        fn unit(a: Vector) -> Option<Vector> {
            let length = a.iter().map(|v| v * v).sum::<f64>().sqrt();
            (length > 0.0).then(|| a.map(|v| v / length))
        }
        fn axis(a: Vector) -> Axis3 {
            let [x, y, z] = a.map(|v| (v * 16_384.0).round() as i16);
            Axis3 { x, y, z }
        }
        /// Turn `a` towards `b`, as the generated rotation does.
        fn turn(a: &mut Vector, b: &mut Vector, angle: f64) {
            let (sin, cos) = angle.sin_cos();
            for (a, b) in a.iter_mut().zip(b) {
                (*a, *b) = (*a * cos + *b * sin, *b * cos - *a * sin);
            }
        }
        // Without the repair, the drift corrected once per second would show as a jump.
        let Some(mut forward) = unit(vector(basis.forward)) else {
            return basis;
        };
        let Some(mut right) = unit(cross(vector(basis.up), forward)) else {
            return basis;
        };
        let mut up = cross(forward, right);
        let [pitch, roll, yaw] = std::array::from_fn(|i| {
            let rest = self.angles_q16[i] - self.applied_angles[i] * AXIS_RATE_UNIT;
            rest as f64 / AXIS_RATE_UNIT as f64 * std::f64::consts::TAU / 2048.0
        });
        turn(&mut forward, &mut up, pitch);
        turn(&mut right, &mut up, roll);
        turn(&mut forward, &mut right, yaw);
        Basis {
            forward: axis(forward),
            right: axis(right),
            up: axis(up),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn components(basis: Basis) -> [f64; 9] {
        let [f, r, u] = [basis.forward, basis.right, basis.up];
        [f.x, f.y, f.z, r.x, r.y, r.z, u.x, u.y, u.z].map(f64::from)
    }

    /// Angle in original units between two views.
    fn turned(a: Basis, b: Basis) -> f64 {
        let sum: f64 = components(a)
            .iter()
            .zip(components(b))
            .map(|(a, b)| (a - b).powi(2))
            .sum();
        (sum / 2.0).sqrt() / 16_384.0 * 2048.0 / std::f64::consts::TAU
    }

    #[test]
    fn the_view_turns_evenly_at_every_rate() {
        for axis in 0..3 {
            for rate in [1i64, 2, 5, 11, 24] {
                let mut rates = [0; 3];
                rates[axis] = rate * AXIS_RATE_UNIT;
                let mut rotation = RotationIntegrator60::default();
                let mut basis = Basis::default();
                let mut previous = rotation.view(basis);
                let expected = rate as f64 * 59_659.0 / 196_608.0;
                for step in 0..200 {
                    basis = rotation.step_3axis(basis, rates);
                    let view = rotation.view(basis);
                    let moved = turned(previous, view);
                    assert!(
                        (moved - expected).abs() < 0.12,
                        "axis {axis} rate {rate} step {step}: {moved:.3}, expected {expected:.3}"
                    );
                    previous = view;
                }
            }
        }
    }

    #[test]
    fn the_view_stays_close_to_the_simulated_basis() {
        let mut rotation = RotationIntegrator60::default();
        let mut basis = Basis::default();
        let mut worst = 0f64;
        for step in 0..500i64 {
            let rate = |n: i64| ((step / 40 + n) % 7 - 3) * AXIS_RATE_UNIT;
            basis = rotation.step_3axis(basis, [rate(0), rate(2), rate(5)]);
            let ahead = turned(basis, rotation.view(basis));
            worst = worst.max(ahead);
        }
        // Less than one unit on each axis, and the drift of the integer rotation.
        assert!(worst < 3.0, "{worst}");
    }
}
