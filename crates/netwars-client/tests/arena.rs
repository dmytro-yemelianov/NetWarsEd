use netwars_client::{
    bot::BotController,
    draw::{DrawCommand, RenderBuffer, Viewport},
    engine::{axis_offset, GameEngine, TICK_DURATION_SECS},
    input::InputState,
};
use netwars_ir::combat::*;
use netwars_recording::{snapshot, Checkpoint, Error};

#[test]
fn human_controls_turn_at_playable_rate_and_brake_separately() {
    let input = InputState {
        turn_left: true,
        thrust_forward: true,
        brake: true,
        ..InputState::default()
    }
    .to_ship_input();
    assert_eq!(input.turn, HUMAN_TURN_STEP);
    assert_eq!(input.thrust, MAX_THRUST);
    assert!(input.brake);
    let input = InputState {
        turn_left: true,
        turn_right: true,
        ..InputState::default()
    }
    .to_ship_input();
    assert_eq!(input.turn, 0);
}

#[test]
fn bot_radar_and_scene_use_nearest_arena_image() {
    let mut engine = GameEngine::new(0, &[1]);
    engine.state.ships[0].pos = Vec2 {
        x: ARENA_HALF - 200 * 65536,
        y: 0,
    };
    engine.state.ships[1].pos = Vec2 {
        x: -ARENA_HALF + 200 * 65536,
        y: 0,
    };
    engine.state.ships[1].heading = 32768;
    let bot = BotController::new(0);
    let action = bot.update(&engine.state);
    assert!(action.fire && action.brake);
    assert_eq!(action.turn, 0);
    assert!(!bot.update_for(Ruleset::LegacyV1, &engine.state).fire);
    assert_eq!(
        axis_offset(
            Ruleset::ArenaV2,
            engine.state.ships[1].pos.x,
            engine.state.ships[0].pos.x
        ),
        400.0
    );
    let mut across = RenderBuffer::new();
    engine.render_scene(&Viewport::new(1024.0, 768.0), &mut across);
    engine.state.ships[0].pos.x = -200 * 65536;
    engine.state.ships[1].pos.x = 200 * 65536;
    let mut centered = RenderBuffer::new();
    engine.render_scene(&Viewport::new(1024.0, 768.0), &mut centered);
    let blips = |b: &RenderBuffer| {
        b.commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Circle {
                    center,
                    color,
                    filled: true,
                    ..
                } if *color == netwars_client::draw::Color::RED => Some((center.x, center.y)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(blips(&across), blips(&centered));
    assert_eq!(blips(&across).len(), 1);
    assert_eq!(across.line_count(), centered.line_count());
}

#[test]
fn checkpoint_rules_are_preserved_and_cannot_change_during_capture() {
    let state = snapshot::decode_checkpoint(include_bytes!(
        "../../netwars-recording/tests/fixtures/modern_ir_v1.nws"
    ))
    .unwrap();
    let mut engine = GameEngine::new(0, &[1, 2, 3]);
    engine.restore_checkpoint(state).unwrap();
    assert_eq!(engine.ruleset(), Ruleset::LegacyV1);
    engine.restart().unwrap();
    assert_eq!(engine.ruleset(), Ruleset::LegacyV1);
    engine.start_recording().unwrap();
    let before = engine.checkpoint();
    assert!(engine
        .restore_checkpoint(Checkpoint {
            ruleset: Ruleset::ArenaV2,
            state: State::default()
        })
        .is_err());
    assert_eq!(engine.checkpoint(), before);
    let replay = engine.stop_recording().unwrap();
    assert_eq!(replay.ruleset(), Ruleset::LegacyV1);
    assert_eq!(replay.verify().unwrap(), before.state);
    let mut invalid = GameEngine::new(0, &[]).checkpoint();
    invalid.state.ships[0].vel.x = MAX_SPEED + 1;
    assert!(matches!(
        snapshot::encode_checkpoint(&invalid),
        Err(Error::InvalidState(_))
    ));
}

#[test]
fn bots_resolve_a_complete_match_with_bounded_flight_and_replay_parity() {
    let mut engine = GameEngine::new(0, &[1, 2, 3]);
    let bot = BotController::new(0);
    engine.start_recording().unwrap();
    for _ in 0..10_000 {
        if engine.round_finished() {
            break;
        }
        engine
            .update(TICK_DURATION_SECS, bot.update(&engine.state))
            .unwrap();
    }
    assert!(
        engine.round_finished(),
        "inertial pursuit must not orbit indefinitely"
    );
    let replay = engine.stop_recording().unwrap();
    assert_eq!(replay.verify().unwrap(), engine.state);
}
