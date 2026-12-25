use crate::{touch::Touch, view::ViewRect};
use netwars_client::spatial_controls::{Button, ControlFrame};
use std::collections::HashSet;
use winit::{
    event::{ElementState, MouseButton},
    keyboard::KeyCode,
};

#[derive(Default)]
pub struct Input {
    held: HashSet<KeyCode>,
    pressed: HashSet<KeyCode>,
    left: Button,
    right: Button,
    pub cursor: (f32, f32),
    pub characters: Vec<char>,
    pub touch: Touch,
}

impl Input {
    pub fn key(
        &mut self,
        key: KeyCode,
        state: ElementState,
        repeat: bool,
        text: Option<&str>,
        collect_text: bool,
    ) {
        match state {
            ElementState::Pressed => {
                if !repeat && self.held.insert(key) {
                    self.pressed.insert(key);
                }
                if collect_text && !repeat {
                    if let Some(text) = text {
                        self.characters.extend(text.chars());
                    }
                }
            }
            ElementState::Released => {
                self.held.remove(&key);
            }
        }
    }

    pub fn mouse(&mut self, button: MouseButton, state: ElementState) {
        let value = match button {
            MouseButton::Left => &mut self.left,
            MouseButton::Right => &mut self.right,
            _ => return,
        };
        match state {
            ElementState::Pressed => {
                if !value.held {
                    value.pressed = true;
                }
                value.held = true;
            }
            ElementState::Released => value.held = false,
        }
    }

    pub fn is_pressed(&self, key: KeyCode) -> bool {
        self.pressed.contains(&key)
    }
    pub fn is_held(&self, key: KeyCode) -> bool {
        self.held.contains(&key)
    }
    pub fn click(&self) -> bool {
        self.left.pressed
    }

    pub fn title_key(&self) -> i16 {
        for (key, value) in [
            (KeyCode::Enter, 13),
            (KeyCode::Escape, 27),
            (KeyCode::Space, 32),
            (KeyCode::ArrowUp, 0x4800),
            (KeyCode::ArrowDown, 0x5000),
            (KeyCode::ArrowLeft, 0x4b00),
            (KeyCode::ArrowRight, 0x4d00),
            (KeyCode::F1, 0x3b00),
            (KeyCode::KeyG, b'G' as i16),
            (KeyCode::KeyC, b'C' as i16),
            (KeyCode::KeyS, b'S' as i16),
            (KeyCode::KeyR, b'R' as i16),
        ] {
            if self.is_pressed(key) {
                return value;
            }
        }
        0
    }

    pub fn edit_key(&self) -> Option<i16> {
        [
            (KeyCode::Backspace, 8),
            (KeyCode::Delete, 0x5300),
            (KeyCode::Enter, 13),
            (KeyCode::Escape, 27),
        ]
        .into_iter()
        .find_map(|(key, code)| self.is_pressed(key).then_some(code))
    }

    /// `wide` when the picture fills the window, so that clicks count beside the view.
    pub fn frame(&self, viewport: (f32, f32), wide: bool) -> ControlFrame {
        let rect = ViewRect::fit(viewport.0, viewport.1);
        let point = rect.logical(self.cursor);
        let inside = if wide {
            ViewRect::frame(viewport.0, viewport.1).contains(self.cursor)
        } else {
            rect.contains(self.cursor)
        };
        let button = |key| Button {
            held: self.is_held(key),
            pressed: self.is_pressed(key),
        };
        ControlFrame {
            up: self.is_held(KeyCode::ArrowUp),
            down: self.is_held(KeyCode::ArrowDown),
            left: self.is_held(KeyCode::ArrowLeft) || self.is_held(KeyCode::KeyA),
            right: self.is_held(KeyCode::ArrowRight) || self.is_held(KeyCode::KeyD),
            shift: self.is_held(KeyCode::ShiftLeft)
                || self.is_held(KeyCode::ShiftRight)
                || self.is_held(KeyCode::KeyW),
            control: self.is_held(KeyCode::ControlLeft)
                || self.is_held(KeyCode::ControlRight)
                || self.is_held(KeyCode::KeyS),
            space: button(KeyCode::Space),
            enter: button(KeyCode::Enter),
            left_mouse: Button {
                held: self.left.held && inside,
                pressed: self.left.pressed && inside,
            },
            right_mouse: Button {
                held: self.right.held && inside,
                pressed: self.right.pressed && inside,
            },
            cursor: point,
            viewport: (
                crate::properties::LOGICAL_WIDTH,
                crate::properties::LOGICAL_HEIGHT,
            ),
        }
    }

    pub fn end_frame(&mut self) {
        self.pressed.clear();
        self.left.pressed = false;
        self.right.pressed = false;
        self.characters.clear();
    }

    pub fn focus_lost(&mut self) {
        self.touch.release();
        self.held.clear();
        self.pressed.clear();
        self.left = Button::default();
        self.right = Button::default();
        self.characters.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use netwars_client::spatial::WeaponControls;

    #[test]
    fn short_mouse_click_survives_until_a_simulation_update() {
        let mut input = Input {
            cursor: (320.0, 175.0),
            ..Input::default()
        };
        input.mouse(MouseButton::Left, ElementState::Pressed);
        input.mouse(MouseButton::Left, ElementState::Released);
        input.mouse(MouseButton::Right, ElementState::Pressed);
        input.mouse(MouseButton::Right, ElementState::Released);
        let frame = input.frame((640.0, 350.0), false);
        let mut weapons = WeaponControls::default();
        frame.sample_weapons(&mut weapons, false);
        assert_eq!(weapons.next_tick(), (true, true));
        assert_eq!(weapons.next_tick(), (false, false));
    }

    #[test]
    fn losing_focus_clears_held_input_and_pending_edges() {
        let mut input = Input::default();
        input.key(
            KeyCode::ShiftLeft,
            ElementState::Pressed,
            false,
            None,
            false,
        );
        input.mouse(MouseButton::Left, ElementState::Pressed);
        input.focus_lost();
        let frame = input.frame((640.0, 350.0), false);
        assert!(!frame.shift);
        assert!(!frame.left_mouse.held && !frame.left_mouse.pressed);
    }

    #[test]
    fn wasd_keys_map_to_steering_and_thrust() {
        let mut input = Input::default();
        input.key(KeyCode::KeyW, ElementState::Pressed, false, None, false);
        input.key(KeyCode::KeyS, ElementState::Pressed, false, None, false);
        input.key(KeyCode::KeyA, ElementState::Pressed, false, None, false);
        input.key(KeyCode::KeyD, ElementState::Pressed, false, None, false);
        let frame = input.frame((640.0, 350.0), false);
        assert!(frame.shift);
        assert!(frame.control);
        assert!(frame.left);
        assert!(frame.right);
    }
}
