//! Numeric selector queues using a locally supplied verified original image.
use netwars_client::{postgame::PostGame, spatial::FlightScene};

fn main() {
    let frames = std::env::args().nth(1).unwrap().parse::<usize>().unwrap();
    let scene = FlightScene::mission();
    let mut post = PostGame::new(None);
    post.key(13);
    for _ in 0..frames {
        post.selector_frame();
        let queue = scene.trace_level_selector_queue(&post);
        let mut out = vec![queue.len().to_string()];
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
        println!("{}", out.join(" "));
    }
}
