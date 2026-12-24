//! Replay the recorded mission through frame sampling and weapon input edges.
#[path = "../tests/support/mission_trace.rs"]
#[allow(dead_code)]
mod mission_trace;
#[path = "../../netwars-spatial/tests/support/missile_wire.rs"]
#[allow(dead_code)]
mod wire;

use netwars_client::{
    classic_menu::ClassicMenu,
    mission_flow::{self, FlowInput},
    postgame::{PostGame, PostGameScreen},
    postgame_controls::{self, AppliedAction, PostGameInput},
    spatial::{BattleStatus, BiosPhase, FlightScene, PilotInput, WeaponControls, DISPLAY_STEP},
    spatial_controls::{Button, ControlFrame},
};

fn emit(scene: &FlightScene, input: PilotInput, transition: bool) {
    let mut snapshot = mission_trace::snapshot(scene);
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
    snapshot.push(i64::from(transition));
    println!("{}", wire::join(&snapshot));
}

fn main() {
    let steps = std::env::args().nth(1).unwrap().parse::<usize>().unwrap();
    let scenario = std::env::args().nth(2).unwrap();
    assert!(matches!(scenario.as_str(), "complete" | "loss"));
    let mut scene = FlightScene::mission();
    let mut clock = BiosPhase::default();
    let mut weapons = WeaponControls::default();
    let mut intro = false;
    let durations = [5, 3, 11, 1, 29, 4, 50, 2, 7, 0, 16];
    let mut frame = 0usize;
    // Use the same keyboard menu and transition dispatch as the live GUI.
    let mut post = PostGame::opening();
    let mut menu = ClassicMenu::default();
    let result = postgame_controls::dispatch(
        &mut post,
        &mut menu,
        &PostGameInput {
            title_key: 13,
            cursor: (320, 175),
            ..PostGameInput::default()
        },
    );
    assert_eq!(
        postgame_controls::apply(&mut scene, &mut intro, &mut weapons, result.action),
        AppliedAction::None
    );
    assert_eq!(post.screen, PostGameScreen::SelectLevel);
    let result = postgame_controls::dispatch(
        &mut post,
        &mut menu,
        &PostGameInput {
            enter: true,
            ..PostGameInput::default()
        },
    );
    assert_eq!(
        postgame_controls::apply(&mut scene, &mut intro, &mut weapons, result.action),
        AppliedAction::StartLevel
    );
    let accepted = mission_flow::advance(
        &mut scene,
        &mut intro,
        FlowInput {
            accept: true,
            ..FlowInput::default()
        },
    );
    assert!(accepted.intro_accepted && !intro);
    // The first intro is acknowledged once at a nonzero timer phase.
    clock.advance(DISPLAY_STEP * 11.0 / 16.0).unwrap();
    let mut immediate = true;
    let mut old_fire = false;
    let mut old_missile = false;
    let mut after_transition = None;
    for tick in 1..=steps {
        if scene.battle_status() == BattleStatus::Victory {
            let transition = mission_flow::advance(
                &mut scene,
                &mut intro,
                FlowInput {
                    accept: true,
                    ..FlowInput::default()
                },
            );
            assert!(transition.skip && intro);
            weapons.suspend();
            weapons.sample(false, false, false, false);
            old_fire = false;
            old_missile = false;
            for index in 0..9 {
                let frame = mission_flow::advance(
                    &mut scene,
                    &mut intro,
                    FlowInput {
                        accept: index == 8,
                        ..FlowInput::default()
                    },
                );
                assert!(frame.intro_frame);
                clock.advance(DISPLAY_STEP * 5.0 / 16.0).unwrap();
            }
            assert!(!intro);
            emit(&scene, PilotInput::default(), true);
            immediate = true;
            after_transition = Some(0usize);
            continue;
        }
        let acknowledge = scene.battle_status() == BattleStatus::Defeat;
        if acknowledge {
            mission_flow::advance(
                &mut scene,
                &mut intro,
                FlowInput {
                    accept: true,
                    ..FlowInput::default()
                },
            );
        }
        let desired = if scenario == "complete" {
            mission_trace::recorded_control(tick)
        } else {
            PilotInput::default()
        };
        let applied = loop {
            let dt = DISPLAY_STEP * f64::from(durations[frame % durations.len()]) / 16.0;
            frame += 1;
            if !immediate {
                clock.advance(dt).unwrap();
            }
            let frame = ControlFrame {
                up: desired.flight.pitch_up,
                down: desired.flight.pitch_down,
                left: desired.flight.yaw_left,
                right: desired.flight.yaw_right,
                shift: desired.flight.accelerate,
                control: desired.flight.decelerate,
                left_mouse: Button {
                    held: desired.flight.fire,
                    pressed: desired.flight.fire && !old_fire,
                },
                right_mouse: Button {
                    held: desired.missile,
                    pressed: desired.missile && !old_missile,
                },
                ..ControlFrame::default()
            };
            frame.sample_weapons(&mut weapons, scene.shields <= 0);
            old_fire = desired.flight.fire;
            old_missile = desired.missile;
            let mut applied = None;
            let mut input = |_| {
                let actual = frame.pilot_input(&mut weapons);
                applied = Some(actual);
                actual
            };
            if immediate {
                let input = input(scene.ticks);
                scene.start_after_intro(clock.phase(), input).unwrap();
                immediate = false;
            } else {
                scene.frame_with_controls(dt, input).unwrap();
            }
            if let Some(applied) = applied {
                break applied;
            }
        };
        // The original observes the raw Enter key even though the host's
        // weapon layer correctly suppresses missile requests while dead.
        let native_input = PilotInput {
            missile: applied.missile || acknowledge,
            ..applied
        };
        emit(&scene, native_input, false);
        if scene.game_over {
            break;
        }
        if let Some(ref mut count) = after_transition {
            *count += 1;
            if *count == 64 {
                break;
            }
        }
    }
}
