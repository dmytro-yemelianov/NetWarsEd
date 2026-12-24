//! Run a local AI match through the same generated core as the GUI.
use netwars_client::bot::BotController;
use netwars_client::engine::{GameEngine, TICK_DURATION_SECS};
use netwars_ir::combat::Event;

fn main() {
    let mut engine = GameEngine::new(0, &[1, 2, 3]);
    let player = BotController::new(0);
    let mut hits = 0;
    while engine.tick_count < 30_000 && !engine.round_finished() {
        let input = player.update(&engine.state);
        engine.update(TICK_DURATION_SECS, input).unwrap();
        hits += engine
            .recent_events
            .iter()
            .filter(|e| matches!(e, Event::Hit { .. }))
            .count();
    }
    println!(
        "ticks={} hits={} finished={} scores={:?}",
        engine.tick_count,
        hits,
        engine.round_finished(),
        engine.state.scores
    );
    for (i, ship) in engine.state.ships.iter().enumerate() {
        println!(
            "player={} alive={} hp={} pos=({}, {})",
            i + 1,
            ship.alive,
            ship.hp,
            ship.pos.x / 65536,
            ship.pos.y / 65536
        );
    }
}
