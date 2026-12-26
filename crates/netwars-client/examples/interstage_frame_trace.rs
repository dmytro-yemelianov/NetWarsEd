//! Capture controlled interstage frames using the interactive GPU renderer.
use macroquad::prelude::*;
use netwars_client::{
    classic_models::local_models,
    draw::{RenderBuffer, Viewport},
    spatial::FlightScene,
    spatial_gui::draw_scene_buffer,
};
use netwars_spatial::{Enemy, Input};
use std::path::Path;

fn config() -> Conf {
    Conf {
        window_title: "NetWars interstage comparison".to_owned(),
        window_width: 640,
        window_height: 350,
        high_dpi: false,
        ..Default::default()
    }
}

#[macroquad::main(config)]
async fn main() {
    let mut args = std::env::args().skip(1);
    let count = args.next().unwrap().parse::<i16>().unwrap();
    let output = args.next().unwrap();
    let samples: Vec<usize> = args.map(|value| value.parse().unwrap()).collect();
    let mut scene = FlightScene::mission();
    scene.set_wireframe(std::env::var_os("NETWARS_WIREFRAME").is_some());
    let intro = std::env::var_os("NETWARS_FRAME_INTRO").is_some();
    scene.score = 800;
    scene.linked_remaining = count;
    if !intro {
        scene.mission.as_mut().unwrap().remaining = 1;
        scene.enemies[0] = Enemy {
            active: 2,
            phase: -1,
            visual_scale: 64,
            ..Enemy::default()
        };
        scene.tick(Input::default());
    }
    // A panic inside the macOS drawing callback would show a crash report.
    let Some(models) = local_models() else {
        eprintln!("verified original image required");
        std::process::exit(1);
    };
    for frame in 1..=*samples.iter().max().unwrap() {
        if intro {
            scene.stage_intro_frame();
        } else {
            scene.interstage_frame();
        }
        if samples.contains(&frame) {
            let mut buffer = RenderBuffer::new();
            if intro {
                scene.render_stage_intro(&Viewport::new(640.0, 350.0), &mut buffer);
            } else {
                scene.render(&Viewport::new(640.0, 350.0), &mut buffer);
            }
            clear_background(BLACK);
            draw_scene_buffer(&buffer, Some(&models));
            let image = get_screen_data();
            assert_eq!((image.width(), image.height()), (640, 350));
            let mut pixels = Vec::with_capacity(640 * 350 * 3);
            for y in 0..350 {
                for x in 0..640 {
                    pixels.extend_from_slice(&image.get_image_data()[(349 - y) * 640 + x][..3]);
                }
            }
            std::fs::write(
                Path::new(&output).join(format!("{count}-{frame}.rgb")),
                pixels,
            )
            .unwrap();
            next_frame().await;
        }
    }
}
