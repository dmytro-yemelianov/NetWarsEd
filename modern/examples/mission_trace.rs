//! Drive the legacy-timing session through controlled victory and defeat scenarios.
#[path = "../reference/crates/netwars-client/tests/support/mission_trace.rs"]
#[allow(dead_code)]
mod mission_trace;
#[path = "../reference/crates/netwars-spatial/tests/support/missile_wire.rs"]
#[allow(dead_code)]
mod wire;

use netwars_client::spatial::{BattleStatus, FlightScene, PilotInput, DISPLAY_STEP};
use netwars_modern::{game::Game, input::Input};
use winit::{
    event::{ElementState, MouseButton},
    keyboard::KeyCode,
};

fn key(input: &mut Input, code: KeyCode, held: bool) {
    input.key(
        code,
        if held {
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
    game.frame(DISPLAY_STEP, input, (640.0, 350.0));
    input.end_frame();
}
fn emit(game: &Game, input: PilotInput) {
    let mut snapshot = mission_trace::snapshot(&game.scene);
    snapshot.extend(
        [
            input.flight.pitch_up,
            input.flight.pitch_down,
            input.flight.yaw_left,
            input.flight.yaw_right,
            input.flight.accelerate,
            input.flight.decelerate,
            input.flight.fire,
            input.missile,
        ]
        .map(i64::from),
    );
    snapshot.push(0);
    println!("{}", wire::join(&snapshot));
}
fn main() {
    let steps: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let scenario = std::env::args().nth(2).unwrap();
    assert!(matches!(
        (scenario.as_str(), steps),
        ("modern_complete", 648) | ("modern_loss", 2291)
    ));
    let mut game = Game::new_legacy18(false);
    game.scene = FlightScene::mission();
    let mut input = Input::default();
    input.cursor = (320.0, 175.0);
    key(&mut input, KeyCode::Enter, true);
    frame(&mut game, &mut input); // title → selector
    key(&mut input, KeyCode::Enter, false);
    frame(&mut game, &mut input);
    key(&mut input, KeyCode::Enter, true);
    frame(&mut game, &mut input); // select level 0
    key(&mut input, KeyCode::Enter, false);
    key(&mut input, KeyCode::Enter, true);
    frame(&mut game, &mut input); // acknowledge intro and run first update
    key(&mut input, KeyCode::Enter, false);
    assert_eq!(game.scene.ticks, 1);
    emit(
        &game,
        if scenario == "modern_complete" {
            mission_trace::recorded_control(1)
        } else {
            PilotInput::default()
        },
    );
    let mut old = [false; 8];
    let keys = [
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
        KeyCode::ShiftLeft,
        KeyCode::ControlLeft,
    ];
    for tick in 2..=steps {
        let acknowledge =
            scenario == "modern_loss" && game.scene.battle_status() == BattleStatus::Defeat;
        if acknowledge {
            key(&mut input, KeyCode::Enter, true);
        }
        let desired = if scenario == "modern_complete" {
            mission_trace::recorded_control(tick)
        } else {
            PilotInput::default()
        };
        let values = [
            desired.flight.pitch_up,
            desired.flight.pitch_down,
            desired.flight.yaw_left,
            desired.flight.yaw_right,
            desired.flight.accelerate,
            desired.flight.decelerate,
            desired.flight.fire,
            desired.missile,
        ];
        for i in 0..6 {
            if values[i] != old[i] {
                key(&mut input, keys[i], values[i]);
            }
        }
        for (i, button) in [(6, MouseButton::Left), (7, MouseButton::Right)] {
            if values[i] != old[i] {
                input.mouse(
                    button,
                    if values[i] {
                        ElementState::Pressed
                    } else {
                        ElementState::Released
                    },
                );
            }
        }
        old = values;
        frame(&mut game, &mut input);
        // Native DOS sees the raw Enter acknowledgement; the host weapon
        // layer suppresses missile requests once the player's shields are zero.
        emit(
            &game,
            PilotInput {
                missile: desired.missile || acknowledge,
                ..desired
            },
        );
    }
    if scenario == "modern_complete" {
        assert_eq!(game.scene.battle_status(), BattleStatus::Victory);
        assert_eq!(game.scene.score, 4800);
    } else {
        assert!(game.scene.game_over);
    }
}
