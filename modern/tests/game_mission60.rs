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

fn step_pilot(game: &mut Game, input: &mut Input, keys: &[KeyCode; 7], old: &mut [bool; 8]) {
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
    for (index, key) in keys.iter().enumerate() {
        if values[index] != old[index] {
            set_key(input, *key, values[index]);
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
    *old = values;
    frame(game, input);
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
        step_pilot(&mut game, &mut input, &keys, &mut old);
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
    set_key(&mut input, KeyCode::Enter, false);

    let mut stage1_spawned = false;
    for _ in 0..300 {
        step_pilot(&mut game, &mut input, &keys, &mut old);
        if game
            .mission60_state()
            .unwrap()
            .combat
            .actor_state(0)
            .is_some()
        {
            stage1_spawned = true;
            break;
        }
    }
    assert!(stage1_spawned);
    assert_eq!(game.scene.battle_status(), BattleStatus::Playing);

    // Let the pilot engage and destroy the first stage 1 enemy
    let initial_score = game.scene.score;
    let mut enemy_destroyed = false;
    for _ in 0..4000 {
        step_pilot(&mut game, &mut input, &keys, &mut old);
        if game.scene.score > initial_score {
            enemy_destroyed = true;
            break;
        }
        if game.scene.battle_status() != BattleStatus::Playing {
            break;
        }
    }
    assert!(enemy_destroyed);
    assert!(game.scene.score > initial_score);
    assert_eq!(game.scene.battle_status(), BattleStatus::Playing);
}
