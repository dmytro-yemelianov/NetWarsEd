//! Numeric mission status text calls for comparison with the local DOS image.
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
        let trace = scene.trace_mission_status();
        let mut out = vec![trace.len().to_string()];
        for (x, y, text) in trace {
            out.extend([
                x.to_string(),
                y.to_string(),
                "12".to_owned(),
                "0".to_owned(),
                text.len().to_string(),
            ]);
            out.extend(text.bytes().map(|b| b.to_string()));
        }
        println!("{}\t{}", controls.iter().collect::<String>(), out.join(" "));
    }
}
