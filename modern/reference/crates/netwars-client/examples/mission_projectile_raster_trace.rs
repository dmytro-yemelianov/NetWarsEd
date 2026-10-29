//! Trace the actual mission queue and projectile raster output per frame.
#[path = "../tests/support/mission_trace.rs"]
#[allow(dead_code)]
mod mission_trace;
#[allow(dead_code)]
#[path = "../../netwars-spatial/tests/support/missile_wire.rs"]
mod wire;
use netwars_client::spatial::{classic_projectile_spans, BattleStatus};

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
        let mut queue = vec![faces.len().to_string()];
        let mut raster = Vec::<String>::new();
        let mut count = 0;
        for face in faces {
            queue.extend([
                face.depth.to_string(),
                face.color.to_string(),
                face.kind.to_string(),
            ]);
            for &(x, y) in &face.points {
                queue.extend([x.to_string(), y.to_string()]);
            }
            if face.kind <= 1 {
                count += 1;
                let (x, y) = face.points[0];
                let (outer, inner) = face.points[1];
                let spans = classic_projectile_spans(face.kind, x, y, outer, inner);
                raster.extend([
                    face.kind.to_string(),
                    face.color.to_string(),
                    x.to_string(),
                    y.to_string(),
                    outer.to_string(),
                    inner.to_string(),
                    spans.len().to_string(),
                ]);
                for (left, right, y) in spans {
                    raster.extend([left.to_string(), right.to_string(), y.to_string()]);
                }
            }
        }
        println!(
            "{}\t{}\t{} {}",
            controls.iter().collect::<String>(),
            queue.join(" "),
            count,
            raster.join(" ")
        );
    }
}
