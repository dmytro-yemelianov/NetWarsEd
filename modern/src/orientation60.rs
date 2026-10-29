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

    pub fn step(&mut self, input: Input) -> (i64, i64, i64) {
        let (pitch, roll, yaw) = self.controls.step(input);
        self.rotate_rates(pitch, roll, yaw);
        (pitch, roll, yaw)
    }

    pub fn step_mouse(&mut self, input: Input, x: i16, y: i16) -> (i64, i64, i64) {
        let (pitch, roll, yaw) = self.controls.step_mouse(input, x, y);
        self.rotate_rates(pitch, roll, yaw);
        (pitch, roll, yaw)
    }

    pub fn step_forced(
        &mut self,
        input: Input,
        mouse: Option<(i16, i16)>,
        pitch: i16,
        roll: i16,
        yaw: i16,
    ) -> (i64, i64, i64) {
        let (forced_pitch, _forced_roll, forced_yaw) = if let Some((x, y)) = mouse {
            let (mouse_pitch, _mouse_roll, mouse_yaw) = self.controls.step_mouse(input, x, y);
            (
                i64::from(
                    ((mouse_pitch / crate::time60::AXIS_RATE_UNIT) as i16).wrapping_add(pitch),
                ),
                0,
                i64::from(
                    ((mouse_yaw / crate::time60::AXIS_RATE_UNIT) as i16).wrapping_add(yaw),
                ),
            )
        } else {
            self.controls.step_forced(input, pitch, yaw)
        };
        self.basis = self.rotation.step_3axis(
            self.basis,
            [forced_pitch, i64::from(roll) * crate::time60::AXIS_RATE_UNIT, forced_yaw],
        );
        (forced_pitch, i64::from(roll) * crate::time60::AXIS_RATE_UNIT, forced_yaw)
    }

    fn rotate_rates(&mut self, pitch: i64, roll: i64, yaw: i64) {
        self.basis = self.rotation.step_3axis(self.basis, [pitch, roll, yaw]);
    }

    pub fn throttle(&self) -> i64 {
        self.controls.throttle()
    }

    pub fn roll(&self) -> i64 {
        self.controls.roll()
    }
}
