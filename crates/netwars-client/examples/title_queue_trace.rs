//! Numeric title-screen queues using the locally verified original image.
use netwars_client::{postgame::PostGame, spatial::FlightScene};

fn main() {
    let frames = std::env::args().nth(1).unwrap().parse::<usize>().unwrap();
    let scene = FlightScene::mission();
    let mut post = PostGame::opening();
    if let Some(count) = std::env::args().nth(2) {
        post.key(13);
        for _ in 0..count.parse::<usize>().unwrap() {
            post.selector_frame();
        }
        post.key(27);
    }
    for _ in 0..frames {
        post.selector_frame();
        let queues = scene.trace_title_queues(&post);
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
