//! Numeric mission speaker selectors for comparison with the local DOS image.
#[allow(dead_code)]
#[path = "../tests/support/mission_trace.rs"]
mod mission_trace;
#[allow(dead_code)]
#[path = "../../netwars-spatial/tests/support/missile_wire.rs"]
mod wire;
use netwars_client::spatial::BattleStatus;

fn main() {
    let steps = std::env::args().nth(1).unwrap().parse::<usize>().unwrap();
    let scenario = std::env::args().nth(2).unwrap();
    let mut scene = mission_trace::scene(&scenario);
    for tick in 1..=steps {
        if scene.battle_status() != BattleStatus::Playing {
            break;
        }
        let input = mission_trace::step(&mut scene, &scenario, tick);
        let controls = [
            input.flight.pitch_up,
            input.flight.pitch_down,
            input.flight.yaw_left,
            input.flight.yaw_right,
            input.flight.accelerate,
            input.flight.decelerate,
            input.flight.fire,
            input.missile,
        ]
        .map(|x| if x { '1' } else { '0' });
        let trace = scene.take_speaker_events();
        let mut out = vec![trace.len().to_string()];
        for item in trace {
            use netwars_client::spatial::SpeakerCue::*;
            out.push(
                match item {
                    Explosion => 0,
                    Damage => 1,
                    Pickup => 2,
                    Alert => 3,
                    Shot => 4,
                }
                .to_string(),
            );
        }
        println!("{}\t{}", controls.iter().collect::<String>(), out.join(" "));
    }
}
