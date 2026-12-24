//! Numeric intro queues using a locally supplied verified original image.
use netwars_client::spatial::FlightScene;

fn main() {
    let count = std::env::args().nth(1).unwrap().parse::<i16>().unwrap();
    let frames = std::env::args().nth(2).unwrap().parse::<usize>().unwrap();
    let mut scene = FlightScene::mission();
    scene.linked_remaining = count;
    for _ in 0..frames {
        scene.stage_intro_frame();
        let queues = scene.trace_stage_intro_queues();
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
