//! Experimental high-frequency orientation used by the practice preview.
use crate::{control60::ControlRates60, rotation_integrator60::RotationIntegrator60};
use netwars_spatial::{Basis, Flight, Input};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Orientation60 {
    pub basis: Basis,
    controls: ControlRates60,
    rotation: RotationIntegrator60,
}

impl Orientation60 {
    pub fn new(basis: Basis) -> Self {
        Self {
            basis,
            ..Self::default()
        }
    }

    pub fn from_flight(state: &Flight) -> Option<Self> {
        Some(Self {
            basis: state.basis,
            controls: ControlRates60::from_flight(state)?,
            ..Self::default()
        })
    }

    pub fn step(&mut self, input: Input) -> (i64, i64) {
        let (pitch, _roll, yaw) = self.step_with_roll(input, false, false);
        (pitch, yaw)
    }

    pub fn step_with_roll(
        &mut self,
        input: Input,
        roll_ccw: bool,
        roll_cw: bool,
    ) -> (i64, i64, i64) {
        let (pitch, roll, yaw) = self.controls.step_3axis(input, roll_ccw, roll_cw);
        self.basis = self.rotation.step_3axis(self.basis, [pitch, roll, yaw]);
        (pitch, roll, yaw)
    }

    pub fn step_mouse(&mut self, input: Input, x: i16, y: i16) -> (i64, i64) {
        let (pitch, _roll, yaw) = self.step_mouse_with_roll(input, x, y, false, false);
        (pitch, yaw)
    }

    pub fn step_mouse_with_roll(
        &mut self,
        input: Input,
        x: i16,
        y: i16,
        roll_ccw: bool,
        roll_cw: bool,
    ) -> (i64, i64, i64) {
        let (pitch, roll, yaw) = self
            .controls
            .step_mouse_3axis(input, x, y, roll_ccw, roll_cw);
        self.basis = self.rotation.step_3axis(self.basis, [pitch, roll, yaw]);
        (pitch, roll, yaw)
    }

    pub fn step_forced(
        &mut self,
        input: Input,
        mouse: Option<(i16, i16)>,
        pitch: i16,
        roll: i16,
        yaw: i16,
    ) -> (i64, i64) {
        let (pitch, yaw) = if let Some((x, y)) = mouse {
            let (mouse_pitch, mouse_yaw) = self.controls.step_mouse(input, x, y);
            self.controls.set_rates(
                ((mouse_pitch / crate::time60::AXIS_RATE_UNIT) as i16).wrapping_add(pitch),
                ((mouse_yaw / crate::time60::AXIS_RATE_UNIT) as i16).wrapping_add(yaw),
            )
        } else {
            self.controls.step_forced(input, pitch, yaw)
        };
        self.basis = self.rotation.step_3axis(
            self.basis,
            [pitch, i64::from(roll) * crate::time60::AXIS_RATE_UNIT, yaw],
        );
        (pitch, yaw)
    }

    /// The basis to draw with. It also has the fraction of an angle unit that the
    /// simulated basis does not show yet.
    pub fn view_basis(&self) -> Basis {
        self.rotation.view(self.basis)
    }

    /// See `ControlRates60::settle_throttle`.
    pub fn settle_throttle(&mut self, throttle: i32) -> bool {
        self.controls.settle_throttle(throttle)
    }

    pub fn throttle(&self) -> i64 {
        self.controls.throttle()
    }

    pub fn roll(&self) -> i64 {
        self.controls.roll()
    }
}
