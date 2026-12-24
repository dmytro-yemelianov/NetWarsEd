//! Input dispatch for the same title and postgame screens used by the GUI.
use crate::{
    classic_menu::ClassicMenu,
    postgame::{PostGame, PostGameAction, PostGameScreen},
    spatial::{FlightScene, WeaponControls},
    spatial_controls::SteeringMode,
};

#[derive(Default)]
pub struct PostGameInput<'a> {
    pub title_key: i16,
    pub edit_key: Option<i16>,
    pub characters: &'a [char],
    pub up: bool,
    pub down: bool,
    pub escape: bool,
    pub enter: bool,
    pub quit: bool,
    pub cursor: (i16, i16),
    pub cursor_y: f32,
    pub click: bool,
}

/// Apply changed menu settings to the live scene and the GUI's input state.
pub fn sync_settings(
    scene: &mut FlightScene,
    steering: &mut SteeringMode,
    muted: &mut bool,
    menu: &ClassicMenu,
    result: &PostGameResult,
) {
    if result.graphics_changed {
        scene.set_wireframe(menu.wireframe);
    }
    if result.control_changed {
        *steering = if !menu.mouse_enabled {
            SteeringMode::Keyboard
        } else if menu.mouse_reversed {
            SteeringMode::ReversedMouse
        } else {
            SteeringMode::Mouse
        };
    }
    if result.sound_changed {
        *muted = !menu.sound_enabled;
    }
}

pub struct PostGameResult {
    pub action: PostGameAction,
    /// DOS key left by the title menu, before outer-screen handling.
    pub remaining_key: Option<i16>,
    pub quit: bool,
    pub toggle_help: bool,
    pub control_changed: bool,
    pub sound_changed: bool,
    pub graphics_changed: bool,
}

/// Dispatch one frame to the original menu and selector state machines.
pub fn dispatch(
    post: &mut PostGame,
    menu: &mut ClassicMenu,
    input: &PostGameInput<'_>,
) -> PostGameResult {
    let mut action = PostGameAction::None;
    let mut remaining_key = None;
    let mut quit = false;
    let mut toggle_help = false;
    let old_control = (menu.mouse_enabled, menu.mouse_reversed);
    let old_sound = menu.sound_enabled;
    let old_graphics = menu.wireframe;
    match post.screen {
        PostGameScreen::Initials => {
            if let Some(key) = input.edit_key {
                action = post.key(key);
            }
            for &character in input.characters {
                if input.edit_key.is_none() && character.is_ascii_graphic() {
                    action = post.key(character as i16);
                }
            }
        }
        PostGameScreen::Title | PostGameScreen::Scores => {
            if input.quit {
                quit = true;
            } else {
                let was_open = menu.open;
                let key = menu.step(input.title_key, input.cursor, input.click);
                remaining_key = Some(key);
                quit = key == 27;
                toggle_help = key == 0x3b00;
                if key == 13 || (input.click && !was_open && input.cursor.1 >= 11) {
                    action = post.key(13);
                }
            }
        }
        PostGameScreen::SelectLevel => {
            if input.quit {
                quit = true;
            } else {
                if input.up {
                    post.key(0x4800);
                }
                if input.down {
                    post.key(0x5000);
                }
                if input.escape {
                    post.key(27);
                }
                if input.click {
                    post.level = (((input.cursor_y - 48.0) / 32.0) as i16).clamp(0, 7);
                    action = post.key(13);
                } else if input.enter {
                    action = post.key(13);
                }
            }
        }
    }
    PostGameResult {
        action,
        remaining_key,
        quit,
        toggle_help,
        control_changed: (menu.mouse_enabled, menu.mouse_reversed) != old_control,
        sound_changed: menu.sound_enabled != old_sound,
        graphics_changed: menu.wireframe != old_graphics,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum AppliedAction {
    None,
    SaveScores,
    StartLevel,
}

/// Apply the selected level or committed initials to the scene.
pub fn apply(
    scene: &mut FlightScene,
    intro: &mut bool,
    weapons: &mut WeaponControls,
    action: PostGameAction,
) -> AppliedAction {
    match action {
        PostGameAction::InitialsCommitted { slot, name } if scene.commit_high_score(slot, name) => {
            AppliedAction::SaveScores
        }
        PostGameAction::StartLevel(level) => {
            scene.restart_at_level(level);
            *intro = true;
            weapons.suspend();
            AppliedAction::StartLevel
        }
        _ => AppliedAction::None,
    }
}
