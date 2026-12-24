//! Numeric interstage queues using a locally supplied verified original image.
use netwars_client::spatial::FlightScene;
use netwars_spatial::{Enemy, Input};

fn main() {
    let count = std::env::args().nth(1).unwrap().parse::<i16>().unwrap();
    let frames = std::env::args().nth(2).unwrap().parse::<usize>().unwrap();
    let mut scene = FlightScene::mission();
    scene.linked_remaining = count;
    scene.mission.as_mut().unwrap().remaining = 1;
    scene.enemies[0] = Enemy {
        active: 2,
        phase: -1,
        visual_scale: 64,
        ..Enemy::default()
    };
    scene.tick(Input::default());
    for _ in 0..frames {
        scene.interstage_frame();
        let queues = scene.trace_interstage_queues();
        let mut out = vec![queues.len().to_string()];
        for queue in queues {
            out.push(queue.len().to_string());
            for face in queue {
                out.extend([
                    face.depth.to_string(),
                    face.color.to_string(),
                    face.kind.to_string(),
                ]);
                for (x, y) in face.points {
                    out.extend([x.to_string(), y.to_string()]);
                }
            }
        }
        println!("{}", out.join(" "));
    }
}
