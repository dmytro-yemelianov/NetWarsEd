//! Device-frame translation shared by the interactive client and its tests.
use crate::spatial::{PilotInput, WeaponControls};
use netwars_spatial::Input;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SteeringMode {
    #[default]
    Keyboard,
    Mouse,
    ReversedMouse,
}

impl SteeringMode {
    pub fn next_mode(self) -> Self {
        match self {
            Self::Keyboard => Self::Mouse,
            Self::Mouse => Self::ReversedMouse,
            Self::ReversedMouse => Self::Keyboard,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Button {
    pub held: bool,
    pub pressed: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ControlFrame {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub roll_left: bool,
    pub roll_right: bool,
    pub w: bool,
    pub s: bool,
    pub shift: bool,
    pub control: bool,
    pub space: Button,
    pub enter: Button,
    pub left_mouse: Button,
    pub right_mouse: Button,
    pub cursor: (f32, f32),
    pub viewport: (f32, f32),
}

impl ControlFrame {
    pub fn mouse_aim(self, steering: SteeringMode) -> Option<(i16, i16)> {
        if steering == SteeringMode::Keyboard {
            return None;
        }
        let x = (self.cursor.0 * 640.0 / self.viewport.0) as i16;
        let y = ((self.cursor.1 * 350.0 / self.viewport.1) as i16).clamp(0, 350);
        Some((
            x,
            netwars_spatial::mouse_callback_y(y, steering == SteeringMode::ReversedMouse, false),
        ))
    }

    /// Discard actions during transitions and require each held weapon's release.
    pub fn sample_weapons(self, weapons: &mut WeaponControls, suspended: bool) {
        if suspended {
            weapons.suspend();
        }
        weapons.sample(
            self.space.held || self.left_mouse.held,
            !suspended && (self.space.pressed || self.left_mouse.pressed),
            self.enter.held || self.right_mouse.held,
            !suspended && (self.enter.pressed || self.right_mouse.pressed),
        );
    }

    pub fn pilot_input(self, weapons: &mut WeaponControls) -> PilotInput {
        let (fire, missile) = weapons.next_tick();
        PilotInput {
            flight: Input {
                pitch_up: self.up,
                pitch_down: self.down,
                yaw_left: self.left,
                yaw_right: self.right,
                roll_left: self.roll_left,
                roll_right: self.roll_right,
                accelerate: self.shift || self.w,
                decelerate: self.control || self.s,
                fire,
            },
            missile,
        }
    }
}
