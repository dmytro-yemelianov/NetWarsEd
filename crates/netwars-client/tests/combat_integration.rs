use netwars_client::draw::{DrawCommand, RenderBuffer, Viewport};
use netwars_client::engine::{GameEngine, TICK_DURATION_SECS};
use netwars_ir::combat::{Event, Projectile, ShipHandle, ShipInput, MAX_SHIPS};

#[test]
fn sparse_nonzero_player_and_bot_slots_are_spawned_exactly_once() {
    let engine = GameEngine::new(2, &[3, 3, 2, MAX_SHIPS]);
    assert!(!engine.state.ships[0].alive);
    assert!(!engine.state.ships[1].alive);
    assert!(engine.state.ships[2].alive);
    assert!(engine.state.ships[3].alive);
    assert_eq!(engine.state.ships[2].hp, 4);
    assert_eq!(engine.state.ships[3].generation, 1);
    assert!(engine.bots[3].is_some());
    assert_eq!(engine.bots.iter().filter(|b| b.is_some()).count(), 1);
}

#[test]
fn generated_combat_drives_damage_score_hud_and_restart() {
    let mut engine = GameEngine::new(0, &[1]);
    engine.state.ships[1].pos.x = 500 * 65536;
    engine.state.ships[1].pos.y = 0;
    engine.state.ships[1].hp = 1;
    engine.state.projectiles[0] = Projectile {
        alive: true,
        generation: 1,
        ttl: 10,
        pos: engine.state.ships[1].pos,
        owner: ShipHandle {
            slot: Default::default(),
            generation: engine.state.ships[0].generation,
        },
        ..Projectile::default()
    };
    engine
        .update(TICK_DURATION_SECS, ShipInput::default())
        .unwrap();
    assert!(!engine.state.ships[1].alive);
    assert_eq!(engine.state.scores[0], 1);
    assert!(engine
        .recent_events
        .iter()
        .any(|e| matches!(e, Event::ScoreChanged { score: 1, .. })));
    // The destroyed bot fired in the same tick. Its last shot must still run.
    assert!(!engine.round_finished());
    while !engine.round_finished() && engine.tick_count < 200 {
        engine
            .update(TICK_DURATION_SECS, ShipInput::default())
            .unwrap();
    }
    assert!(engine.round_finished());

    let before = engine.state;
    let mut buffer = RenderBuffer::new();
    engine.render_scene(&Viewport::new(1024.0, 768.0), &mut buffer);
    assert_eq!(
        engine.state, before,
        "presentation must not mutate authoritative state"
    );
    assert!(buffer.commands.iter().any(
        |cmd| matches!(cmd, DrawCommand::Text { text, .. } if text.contains("PLAYER 1 WINS"))
    ));
    engine.restart().unwrap();
    assert!(engine.state.ships[0].alive && engine.state.ships[1].alive);
    assert_eq!(engine.state.scores, [0; MAX_SHIPS]);
    assert_eq!(engine.state.tick, 0);
    assert!(engine.recent_events.is_empty());
    assert!(!engine.round_finished());
}

#[test]
fn round_waits_for_last_projectile_to_expire() {
    let mut engine = GameEngine::new(0, &[1]);
    engine.state.ships[1].alive = false;
    engine.state.projectiles[0] = Projectile {
        alive: true,
        ttl: 2,
        pos: netwars_ir::Vec2 {
            x: -5000 * 65536,
            y: 0,
        },
        ..Projectile::default()
    };
    assert!(!engine.round_finished());
    engine
        .update(TICK_DURATION_SECS, ShipInput::default())
        .unwrap();
    assert!(!engine.round_finished());
    engine
        .update(TICK_DURATION_SECS, ShipInput::default())
        .unwrap();
    assert!(engine.round_finished());
}

#[test]
fn restart_does_not_apply_the_previous_rounds_frame_time() {
    let mut engine = GameEngine::new(2, &[0, 1, 3]);
    engine.state.ships[2].alive = false;
    engine.state.scores[0] = 7;
    assert_eq!(engine.frame(10.0, ShipInput::default(), true).unwrap(), 0);
    assert_eq!(engine.state.tick, 0);
    assert_eq!(engine.state.ships[2].hp, 4);
    assert_eq!(engine.state.scores, [0; MAX_SHIPS]);
    engine.state.ships[0].alive = false;
    engine.state.ships[1].alive = false;
    engine.state.ships[3].alive = false;
    let finished = engine.state;
    assert_eq!(engine.frame(10.0, ShipInput::default(), false).unwrap(), 0);
    assert_eq!(engine.state, finished);
}

#[test]
fn restart_preserves_a_sparse_layout_with_unsorted_bot_slots() {
    let mut engine = GameEngine::new(2, &[3, 0]);
    let initial = engine.state;
    engine
        .update(TICK_DURATION_SECS, ShipInput::default())
        .unwrap();
    engine.restart().unwrap();
    assert_eq!(engine.state, initial);
}
