//! Keyboard and controller input mapping for human players.

use netwars_ir::combat::{ShipInput, HUMAN_TURN_STEP, MAX_THRUST};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputState {
    pub turn_left: bool,
    pub turn_right: bool,
    pub thrust_forward: bool,
    pub brake: bool,
    pub fire: bool,
}

impl InputState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Converts raw boolean button states into a valid bounded ShipInput.
    pub fn to_ship_input(&self) -> ShipInput {
        let turn = if self.turn_left && !self.turn_right {
            HUMAN_TURN_STEP // Counter-clockwise turn (+heading)
        } else if self.turn_right && !self.turn_left {
            -HUMAN_TURN_STEP // Clockwise turn (-heading)
        } else {
            0
        };

        let thrust = if self.thrust_forward { MAX_THRUST } else { 0 };

        ShipInput {
            turn,
            thrust,
            fire: self.fire,
            brake: self.brake,
        }
    }
}
