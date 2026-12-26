//! Numeric trace for comparing the reconstructed mission with DOS instructions.
#[path = "../tests/support/mission_trace.rs"]
mod mission_trace;
#[allow(dead_code)]
#[path = "../../netwars-spatial/tests/support/missile_wire.rs"]
mod wire;

fn main() {
    let steps = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(256);
    let scenario = std::env::args().nth(2).unwrap_or_else(|| "idle".to_owned());
    let campaign = mission_trace::campaign_start(&scenario).is_some();
    assert!(
        matches!(
            scenario.as_str(),
            "idle"
                | "maneuver"
                | "mouse"
                | "mouse_spin"
                | "mouse_reverse"
                | "duel"
                | "complete"
                | "complete_auto"
                | "loss"
                | "no_linked"
                | "mouse_loss"
        ) || mission_trace::selected_level(&scenario).is_some()
            || campaign,
        "unknown scenario"
    );
    let mut scene = mission_trace::scene(&scenario);
    if let Some(timestamp) = std::env::args().nth(3) {
        scene.collision.rng =
            netwars_spatial::seed_rng(timestamp.parse::<i64>().expect("timestamp"));
    }
    let mut after_transition = None;
    for tick in 1..=steps {
        let transition = (campaign || matches!(scenario.as_str(), "complete" | "complete_auto"))
            && scene.battle_status() == netwars_client::spatial::BattleStatus::Victory;
        let input = mission_trace::step(&mut scene, &scenario, tick);
        let mut snapshot = mission_trace::snapshot(&scene);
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
        if scenario == "loss" && scene.game_over {
            break;
        }
        if transition && !campaign {
            after_transition = Some(0usize);
        } else if let Some(ref mut count) = after_transition {
            *count += 1;
            if *count == 64 {
                break;
            }
        }
    }
}
