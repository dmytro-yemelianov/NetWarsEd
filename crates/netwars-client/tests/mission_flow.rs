//! Controlled GUI transitions checked against retained original mission states.
#[path = "support/mission_trace.rs"]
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
    spatial::{BattleStatus, FlightScene, WeaponControls},
    spatial_controls::{Button, ControlFrame},
};

fn from_title() -> (FlightScene, bool, WeaponControls) {
    let mut scene = FlightScene::mission();
    let mut intro = false;
    let mut weapons = WeaponControls::default();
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
    (scene, intro, weapons)
}

fn assert_observations(scenario: &str, tick: usize, scene: &FlightScene) -> usize {
    let prefix = format!("{scenario} {tick}\t");
    let Some(line) = include_str!("fixtures/dos-mission-trace-v206.txt")
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
    else {
        return 0;
    };
    let actual = mission_trace::snapshot(scene);
    let mut count = 0;
    for field in line.split_whitespace() {
        let (index, expected) = field.split_once(':').unwrap();
        let index: usize = index.parse().unwrap();
        assert_eq!(
            actual[index],
            expected.parse::<i64>().unwrap(),
            "{scenario} tick {tick} field {index}"
        );
        count += 1;
    }
    count
}

#[test]
fn gui_title_intro_and_victory_replay_match_retained_dos_state() {
    let (mut scene, mut intro, mut weapons) = from_title();
    let accepted = mission_flow::advance(
        &mut scene,
        &mut intro,
        FlowInput {
            accept: true,
            ..FlowInput::default()
        },
    );
    assert!(accepted.intro_frame && accepted.intro_accepted && !intro);
    let acknowledgement = ControlFrame {
        left_mouse: Button {
            held: true,
            pressed: true,
        },
        ..ControlFrame::default()
    };
    acknowledgement.sample_weapons(&mut weapons, accepted.intro_accepted);
    assert!(!acknowledgement.pilot_input(&mut weapons).flight.fire);
    let held = ControlFrame {
        left_mouse: Button {
            held: true,
            pressed: false,
        },
        ..ControlFrame::default()
    };
    held.sample_weapons(&mut weapons, false);
    assert!(!held.pilot_input(&mut weapons).flight.fire);
    let mut old_fire = false;
    let mut old_missile = false;
    let mut observations = 0;
    for tick in 1..=648 {
        let desired = mission_trace::recorded_control(tick);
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
        old_fire = desired.flight.fire;
        old_missile = desired.missile;
        frame.sample_weapons(&mut weapons, tick == 1);
        let input = frame.pilot_input(&mut weapons);
        if tick == 1 {
            scene.start_after_intro(0.0, input).unwrap();
        } else {
            scene.tick_with_controls(input);
        }
        observations += assert_observations("complete", tick, &scene);
    }
    assert!(observations > 1000);
    assert_eq!(scene.battle_status(), BattleStatus::Victory);
    assert_eq!(
        (scene.score, scene.stage_bonus, scene.linked_remaining),
        (4800, 4000, 4)
    );
    let transition = mission_flow::advance(
        &mut scene,
        &mut intro,
        FlowInput {
            accept: true,
            ..FlowInput::default()
        },
    );
    assert!(transition.skip && intro);
    assert_eq!(scene.stage, 1);
    let stage_intro = mission_flow::advance(
        &mut scene,
        &mut intro,
        FlowInput {
            accept: true,
            ..FlowInput::default()
        },
    );
    assert!(stage_intro.intro_accepted && !intro);
}

#[test]
fn gui_death_acknowledgement_returns_to_postgame_after_original_countdown() {
    let (mut scene, mut intro, _) = from_title();
    let intro_result = mission_flow::advance(
        &mut scene,
        &mut intro,
        FlowInput {
            accept: true,
            ..FlowInput::default()
        },
    );
    assert!(intro_result.intro_accepted);
    scene.start_after_intro(0.0, Default::default()).unwrap();
    let mut observations = assert_observations("loss", 1, &scene);
    for tick in 2..=2290 {
        scene.tick_with_controls(Default::default());
        observations += assert_observations("loss", tick, &scene);
    }
    assert!(observations > 1000);
    assert_eq!(scene.battle_status(), BattleStatus::Defeat);
    assert!(!scene.game_over);
    mission_flow::advance(
        &mut scene,
        &mut intro,
        FlowInput {
            accept: true,
            ..FlowInput::default()
        },
    );
    scene.tick_with_controls(Default::default());
    assert!(scene.game_over);
    assert_observations("loss", 2291, &scene);
    let post = PostGame::after_game(scene.high_score_slot, PostGameScreen::Title);
    assert_eq!(post.screen, PostGameScreen::Title);
}
