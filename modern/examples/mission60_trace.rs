//! Diagnostic 60 Hz mission playback; no claim of full DOS equivalence.
#[path = "../reference/crates/netwars-client/tests/support/mission_trace.rs"]
#[allow(dead_code)]
mod mission_trace;
#[path = "../reference/crates/netwars-spatial/tests/support/missile_wire.rs"]
#[allow(dead_code)]
mod wire;

use netwars_client::spatial::FlightScene;
use netwars_modern::{clock60::ReferencePulse60, flight60::Flight60, mission60::Mission60};

fn main() {
    let ticks: u64 = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "2200".into())
        .parse()
        .unwrap();
    let mut mission = Mission60::new(0);
    let mut original_start = FlightScene::mission();
    original_start.stage_intro_frame();
    mission.combat.player.flight =
        Flight60::from_flight(original_start.state).expect("initial flight state");
    let mut reference = ReferencePulse60::default();
    let mut fired = 0u64;
    let mut kills = 0u64;
    for _ in 0..ticks {
        let input = mission_trace::recorded_control(usize::from(reference.tick()) + 1);
        let edge = reference.step();
        if edge {
            original_start.tick_with_controls(input);
        }
        let event = mission.step(input.flight, input.missile && edge, None);
        fired += u64::from(event.player.fired);
        kills += u64::from(event.player.destroyed);
        if edge && input.missile {
            eprintln!(
                "request tick={} launched={} 60_basis={:?} dos_basis={:?} 60_enemy={:?} dos_enemy={:?} 60_contact={:?} dos_contact={:?}",
                reference.tick(),
                event.player.missile_launched,
                mission.combat.player.flight.state.basis,
                original_start.state.basis,
                mission.combat.actor_state(0),
                original_start.enemies[0],
                mission.combat.actor_state(0).map(|e| netwars_spatial::fighter_contact_model(&mission.combat.player.flight.state, &e, 1)),
                netwars_spatial::fighter_contact_model(&original_start.state, &original_start.enemies[0], 1)
            );
        }
        if edge && reference.tick() % 128 == 0 {
            eprintln!("tick={} 60_pos={:?} dos_pos={:?} 60_remaining={} dos_remaining={} 60_ammo={} dos_ammo={} 60_score={} dos_score={}",
                reference.tick(), mission.combat.player.flight.state.pos, original_start.state.pos,
                mission.spawn.mission.remaining, original_start.mission.unwrap().remaining,
                mission.combat.player.missile_ammo, original_start.missile_ammo, mission.score, original_start.score);
        }
        if mission.game_over {
            break;
        }
    }
    println!("updates={} original_time_ticks={} status={:?} shields={} remaining={} linked={} score={} fired={} kills={}",
        mission.ticks, reference.tick(), mission.status(), mission.combat.shields,
        mission.spawn.mission.remaining, mission.combat.linked_remaining, mission.score, fired, kills);
}
