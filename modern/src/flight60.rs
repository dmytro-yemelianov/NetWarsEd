//! Experimental 60 Hz flight and firing used by the practice preview.
//!
//! Acceleration derives from the original Lean-generated velocity correction
//! with rotation, movement and weapons suppressed, then integrates its delta
//! over a 60 Hz interval. Gun projectiles are returned to the caller.
use crate::{
    motion60::Motion60,
    orientation60::Orientation60,
    time60::{FractionalStepper, GunCadence60, AXIS_RATE_UNIT},
};
use netwars_spatial::{step_pilot, step_powered_pilot, CollisionState, Flight, Input, Shot, Vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flight60 {
    pub state: Flight,
    pub orientation: Orientation60,
    pub roll_rate: i16,
    velocity_integrator: Motion60,
    position_integrator: Motion60,
    gun: GunCadence60,
    boost_cost: FractionalStepper,
}

impl Flight60 {
    pub fn from_flight(state: Flight) -> Option<Self> {
        if state.fire_gate != 0 {
            return None;
        }
        Some(Self {
            orientation: Orientation60::from_flight(&state)?,
            state,
            ..Self::default()
        })
    }

    pub fn step(&mut self, input: Input) -> Option<Shot> {
        self.step_with_mouse(input, None)
    }

    pub fn step_with_mouse(&mut self, input: Input, mouse: Option<(i16, i16)>) -> Option<Shot> {
        self.step_with_collision(input, mouse, None)
    }

    pub fn step_with_collision(
        &mut self,
        input: Input,
        mouse: Option<(i16, i16)>,
        collision: Option<CollisionState>,
    ) -> Option<Shot> {
        self.step_with_boost(input, mouse, collision, None)
    }

    pub fn step_with_boost(
        &mut self,
        input: Input,
        mouse: Option<(i16, i16)>,
        collision: Option<CollisionState>,
        boost: Option<&mut i16>,
    ) -> Option<Shot> {
        self.step_with_roll(input, mouse, collision, boost, false, false)
    }

    pub fn step_with_roll(
        &mut self,
        input: Input,
        mouse: Option<(i16, i16)>,
        collision: Option<CollisionState>,
        boost: Option<&mut i16>,
        roll_ccw: bool,
        roll_cw: bool,
    ) -> Option<Shot> {
        let locked = collision.is_some_and(|state| state.control_lock != 0);
        let (pitch, roll, yaw) = match (collision, mouse) {
            (Some(c), _) if c.control_lock > 0 => {
                let (pitch, yaw) = self
                    .orientation
                    .step_forced(input, mouse, c.pitch, c.roll, c.yaw);
                (pitch, i64::from(c.roll) * AXIS_RATE_UNIT, yaw)
            }
            (_, Some((x, y))) => self
                .orientation
                .step_mouse_with_roll(input, x, y, roll_ccw, roll_cw),
            _ => self.orientation.step_with_roll(input, roll_ccw, roll_cw),
        };
        self.state.basis = self.orientation.basis;
        self.state.pitch_rate = (pitch / AXIS_RATE_UNIT) as i16;
        self.roll_rate = (roll / AXIS_RATE_UNIT) as i16;
        self.state.yaw_rate = (yaw / AXIS_RATE_UNIT) as i16;
        self.state.throttle = (self.orientation.throttle() / AXIS_RATE_UNIT) as i32;
        let surrogate = Flight {
            pitch_rate: 0,
            yaw_rate: 0,
            ..self.state
        };
        let fire = self.gun.step(input.fire);
        let action = Input {
            fire,
            ..Input::default()
        };
        let output = match boost {
            Some(boost) if !locked => {
                let powered =
                    step_powered_pilot(&surrogate, CollisionState::default(), action, *boost);
                let cost = i64::from(*boost) - i64::from(powered.boost);
                let consumed = self.boost_cost.advance(0, -cost);
                *boost = (i64::from(*boost) + consumed).max(0) as i16;
                if *boost == 0 {
                    self.boost_cost.reset();
                }
                powered.output
            }
            _ => step_pilot(&surrogate, CollisionState::default(), action),
        };
        let corrected = output.state;
        let acceleration = Vec3 {
            x: corrected.vel.x.wrapping_sub(self.state.vel.x),
            y: corrected.vel.y.wrapping_sub(self.state.vel.y),
            z: corrected.vel.z.wrapping_sub(self.state.vel.z),
        };
        if !locked {
            self.state.vel = self.velocity_integrator.step(self.state.vel, acceleration);
        }
        self.state.pos = self
            .position_integrator
            .step(self.state.pos, self.state.vel);
        output.shot
    }

    /// The ship as the camera shows it: same state, evenly turning view.
    pub fn view_state(&self) -> Flight {
        Flight {
            basis: self.orientation.view_basis(),
            ..self.state
        }
    }

    /// Take exactly this throttle, once the ship is within one step of it.
    pub fn settle_throttle(&mut self, throttle: i32) {
        if self.orientation.settle_throttle(throttle) {
            self.state.throttle = throttle;
        }
    }

    pub fn apply_impact(&mut self, state: Flight) {
        self.state = state;
        self.velocity_integrator.reset();
    }

    /// The original dead pilot may still tumble, but does not move or fire.
    pub fn step_dead(
        &mut self,
        mut input: Input,
        mouse: Option<(i16, i16)>,
        collision: CollisionState,
    ) {
        input.accelerate = false;
        input.decelerate = false;
        input.fire = false;
        let (pitch, yaw) = if collision.control_lock > 0 {
            self.orientation.step_forced(
                input,
                mouse,
                collision.pitch,
                collision.roll,
                collision.yaw,
            )
        } else if let Some((x, y)) = mouse {
            self.orientation.step_mouse(input, x, y)
        } else {
            self.orientation.step(input)
        };
        self.state.basis = self.orientation.basis;
        self.state.pitch_rate = (pitch / AXIS_RATE_UNIT) as i16;
        self.roll_rate = (self.orientation.roll() / AXIS_RATE_UNIT) as i16;
        self.state.yaw_rate = (yaw / AXIS_RATE_UNIT) as i16;
    }
}
