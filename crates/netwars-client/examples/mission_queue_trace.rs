//! Emit the rendered mission queue without saving original geometry.
#[path = "../tests/support/mission_trace.rs"]
#[allow(dead_code)]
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
        let faces = scene.trace_mission_queue();
        let mut out = vec![faces.len().to_string()];
        for face in faces {
            out.extend([
                face.depth.to_string(),
                face.color.to_string(),
                face.kind.to_string(),
            ]);
            for (x, y) in face.points {
                out.extend([x.to_string(), y.to_string()]);
            }
        }
        println!("{}\t{}", controls.iter().collect::<String>(), out.join(" "));
    }
}
