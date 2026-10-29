//! 60 Hz keyboard and mouse controller used by the experimental preview.
use crate::time60::{AxisRate60, Throttle60};
use netwars_spatial::{step_mouse_dead_pilot, CollisionState, Flight, Input};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ControlRates60 {
    pitch: AxisRate60,
    yaw: AxisRate60,
    roll: AxisRate60,
    throttle: Throttle60,
}

impl ControlRates60 {
    pub fn from_flight(state: &Flight) -> Option<Self> {
        Some(Self {
            pitch: AxisRate60::from_dos_rate(state.pitch_rate),
            yaw: AxisRate60::from_dos_rate(state.yaw_rate),
            roll: AxisRate60::default(),
            throttle: Throttle60::from_dos_throttle(state.throttle)?,
        })
    }

    /// Returns pitch, roll and yaw rates in Q16 original angle units per DOS interval.
    pub fn step(&mut self, input: Input) -> (i64, i64, i64) {
        self.throttle.step(input.accelerate, input.decelerate);
        (
            self.pitch.step(input.pitch_up, input.pitch_down),
            self.roll.step(input.roll_left, input.roll_right),
            self.yaw.step(input.yaw_left, input.yaw_right),
        )
    }

    /// Throttle in Q16 original units.
    pub fn throttle(&self) -> i64 {
        self.throttle.value()
    }

    /// Roll rate in Q16 original units.
    pub fn roll(&self) -> i64 {
        self.roll.value()
    }

    /// Use the original mouse-to-rate IR; keyboard rates resume from these values.
    pub fn step_mouse(&mut self, input: Input, x: i16, y: i16) -> (i64, i64, i64) {
        self.throttle.step(input.accelerate, input.decelerate);
        let result = step_mouse_dead_pilot(
            &Flight::default(),
            CollisionState::default(),
            Input::default(),
            x,
            y,
        );
        self.pitch.set_mouse_rate(result.state.pitch_rate);
        self.yaw.set_mouse_rate(result.state.yaw_rate);
        (self.pitch.value(), 0, self.yaw.value())
    }

    pub fn step_forced(&mut self, input: Input, pitch: i16, yaw: i16) -> (i64, i64, i64) {
        self.throttle.step(input.accelerate, input.decelerate);
        let (p, r, y) = self.set_rates(pitch, yaw);
        (p, r, y)
    }

    pub fn set_rates(&mut self, pitch: i16, yaw: i16) -> (i64, i64, i64) {
        self.pitch.set_mouse_rate(pitch);
        self.yaw.set_mouse_rate(yaw);
        self.roll.set_mouse_rate(0);
        (self.pitch.value(), self.roll.value(), self.yaw.value())
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
