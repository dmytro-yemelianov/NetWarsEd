//! Numeric mission bitmap text calls for comparison with the local DOS image.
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
        let mut trace: Vec<(i16, i16, i16, i16, String)> = scene
            .trace_mission_status()
            .into_iter()
            .map(|(x, y, text)| (x, y, 12, 0, text))
            .collect();
        trace.extend(
            scene
                .trace_mission_death_texts()
                .into_iter()
                .map(|c| (c.x, c.y, c.color, c.centered, c.text)),
        );
        if let Some(text) = scene.trace_mission_notice() {
            trace.push((0, -80, 10, 1, text.to_owned()));
        }
        let mut out = vec![trace.len().to_string()];
        for (x, y, color, center, text) in trace {
            out.extend([x, y, color, center, text.len() as i16].map(|n| n.to_string()));
            out.extend(text.bytes().map(|n| n.to_string()));
        }
        println!("{}\t{}", controls.iter().collect::<String>(), out.join(" "));
    }
}
