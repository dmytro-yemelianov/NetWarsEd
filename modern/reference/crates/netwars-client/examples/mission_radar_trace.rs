//! Numeric mission radar calls for comparison with the local DOS image.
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
    let vary_zoom = std::env::args().nth(3).as_deref() == Some("zoom");
    let mut scene = mission_trace::scene(&scenario);
    for tick in 1..=steps {
        if scene.battle_status() != BattleStatus::Playing {
            break;
        }
        let input = mission_trace::step(&mut scene, &scenario, tick);
        if vary_zoom {
            scene.radar_level = -6 + ((tick / 64) % 9) as i16;
        }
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
        let trace = scene.trace_mission_radar();
        let mut out = vec![trace.len().to_string()];
        for item in trace {
            out.extend(item.map(|n| n.to_string()));
        }
        println!(
            "{}\t{}\t{}",
            controls.iter().collect::<String>(),
            scene.radar_level,
            out.join(" ")
        );
    }
}
