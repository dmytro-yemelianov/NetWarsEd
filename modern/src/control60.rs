//! 60 Hz keyboard and mouse controller used by the experimental preview.
use crate::time60::{AxisRate60, Throttle60};
use netwars_spatial::{step_mouse_dead_pilot, CollisionState, Flight, Input};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ControlRates60 {
    pitch: AxisRate60,
    roll: AxisRate60,
    yaw: AxisRate60,
    throttle: Throttle60,
}

impl ControlRates60 {
    /// More than the throttle changes in one 60 Hz step, 8 units per DOS interval.
    pub const THROTTLE_STEP: i32 = 3;

    pub fn from_flight(state: &Flight) -> Option<Self> {
        Some(Self {
            pitch: AxisRate60::from_dos_rate(state.pitch_rate),
            roll: AxisRate60::default(),
            yaw: AxisRate60::from_dos_rate(state.yaw_rate),
            throttle: Throttle60::from_dos_throttle(state.throttle)?,
        })
    }

    /// Returns pitch, roll, and yaw rates in Q16 original angle units per DOS interval.
    pub fn step_3axis(&mut self, input: Input, roll_ccw: bool, roll_cw: bool) -> (i64, i64, i64) {
        self.throttle.step(input.accelerate, input.decelerate);
        (
            self.pitch.step(input.pitch_up, input.pitch_down),
            self.roll.step(roll_ccw, roll_cw),
            self.yaw.step(input.yaw_left, input.yaw_right),
        )
    }

    /// Returns pitch and yaw rates in Q16 original angle units per DOS interval.
    pub fn step(&mut self, input: Input) -> (i64, i64) {
        let (pitch, _roll, yaw) = self.step_3axis(input, false, false);
        (pitch, yaw)
    }

    /// Throttle in Q16 original units.
    pub fn throttle(&self) -> i64 {
        self.throttle.value()
    }

    /// Take exactly this throttle, if it is less than one step away.
    pub fn settle_throttle(&mut self, throttle: i32) -> bool {
        let near = (self.throttle.value() / 65536 - i64::from(throttle)).abs()
            < i64::from(Self::THROTTLE_STEP);
        match Throttle60::from_dos_throttle(throttle) {
            Some(exact) if near => {
                self.throttle = exact;
                true
            }
            _ => false,
        }
    }

    /// Roll in Q16 original units.
    pub fn roll(&self) -> i64 {
        self.roll.value()
    }

    /// Use the original mouse-to-rate IR; keyboard rates resume from these values.
    pub fn step_mouse(&mut self, input: Input, x: i16, y: i16) -> (i64, i64) {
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
        (self.pitch.value(), self.yaw.value())
    }

    /// Mouse control combined with discrete roll control.
    pub fn step_mouse_3axis(
        &mut self,
        input: Input,
        x: i16,
        y: i16,
        roll_ccw: bool,
        roll_cw: bool,
    ) -> (i64, i64, i64) {
        let (pitch, yaw) = self.step_mouse(input, x, y);
        let roll = self.roll.step(roll_ccw, roll_cw);
        (pitch, roll, yaw)
    }

    pub fn step_forced(&mut self, input: Input, pitch: i16, yaw: i16) -> (i64, i64) {
        self.throttle.step(input.accelerate, input.decelerate);
        self.set_rates(pitch, yaw)
    }

    pub fn set_rates(&mut self, pitch: i16, yaw: i16) -> (i64, i64) {
        self.pitch.set_mouse_rate(pitch);
        self.yaw.set_mouse_rate(yaw);
        (self.pitch.value(), self.yaw.value())
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
