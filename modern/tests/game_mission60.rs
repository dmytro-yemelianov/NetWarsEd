//! Full interactive session driven by an adaptive test pilot.
#[path = "support/autopilot60.rs"]
mod autopilot60;
use netwars_client::spatial::BattleStatus;
use netwars_modern::{game::Game, input::Input};
use winit::{
    event::{ElementState, MouseButton},
    keyboard::KeyCode,
};

fn set_key(input: &mut Input, key: KeyCode, pressed: bool) {
    input.key(
        key,
        if pressed {
            ElementState::Pressed
        } else {
            ElementState::Released
        },
        false,
        None,
        false,
    );
}

fn frame(game: &mut Game, input: &mut Input) {
    game.frame(1.0 / 60.0, input, (640.0, 350.0));
    input.end_frame();
}

#[test]
fn adaptive_pilot_wins_through_interactive_ui_and_starts_next_level() {
    let mut game = Game::new(false);
    let mut input = Input::default();
    input.cursor = (320.0, 175.0);
    for _ in 0..3 {
        set_key(&mut input, KeyCode::Enter, true);
        frame(&mut game, &mut input);
        set_key(&mut input, KeyCode::Enter, false);
        if game.scene.ticks > 0 {
            break;
        }
        if !game.intro {
            frame(&mut game, &mut input);
        }
    }
    assert_eq!(game.scene.ticks, 1);
    let keys = [
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
        KeyCode::ShiftLeft,
        KeyCode::ControlLeft,
        KeyCode::Space,
    ];
    let mut old = [false; 8];
    for _ in 0..6000 {
        let (flight, missile) = autopilot60::controls(game.mission60_state().unwrap());
        let values = [
            flight.pitch_up,
            flight.pitch_down,
            flight.yaw_left,
            flight.yaw_right,
            flight.accelerate,
            flight.decelerate,
            flight.fire,
            missile,
        ];
        for (index, key) in keys.into_iter().enumerate() {
            if values[index] != old[index] {
                set_key(&mut input, key, values[index]);
            }
        }
        if values[7] != old[7] {
            input.mouse(
                MouseButton::Right,
                if values[7] {
                    ElementState::Pressed
                } else {
                    ElementState::Released
                },
            );
        }
        old = values;
        frame(&mut game, &mut input);
        if game.scene.battle_status() != BattleStatus::Playing {
            break;
        }
    }
    assert_eq!(game.scene.battle_status(), BattleStatus::Victory);
    assert_eq!(game.scene.mission.unwrap().remaining, 0);
    let score = game.scene.score;
    set_key(&mut input, KeyCode::Enter, true);
    frame(&mut game, &mut input);
    assert_eq!(game.scene.stage, 1);
    assert!(game.intro);
    assert_eq!(game.scene.score, score);
    set_key(&mut input, KeyCode::Enter, false);
    frame(&mut game, &mut input);
    set_key(&mut input, KeyCode::Enter, true);
    frame(&mut game, &mut input);
    assert!(!game.intro);
    assert_eq!(game.mission60_state().unwrap().stage, 1);
    assert!(game.scene.ticks >= 1);
}
