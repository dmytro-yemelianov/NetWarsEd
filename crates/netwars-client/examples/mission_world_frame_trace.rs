//! Capture controlled mission frames using the interactive GPU renderer.
#[allow(dead_code)]
#[path = "../tests/support/mission_trace.rs"]
mod mission_trace;
#[allow(dead_code)]
#[path = "../../netwars-spatial/tests/support/missile_wire.rs"]
mod wire;

use macroquad::prelude::*;
use netwars_client::{
    classic_models::local_models,
    draw::{RenderBuffer, Viewport},
    spatial::BattleStatus,
    spatial_gui::draw_scene_buffer,
};
use std::path::Path;

fn config() -> Conf {
    Conf {
        window_title: "NetWars world comparison".to_owned(),
        window_width: 640,
        window_height: 350,
        high_dpi: false,
        ..Default::default()
    }
}

#[macroquad::main(config)]
async fn main() {
    let mut args = std::env::args().skip(1);
    let scenario = args.next().expect("scenario required");
    let output = args.next().expect("output directory required");
    let output = Path::new(&output);
    std::fs::create_dir_all(output).unwrap();
    let samples: Vec<usize> = args.map(|value| value.parse().unwrap()).collect();
    let mut scene = mission_trace::scene(&scenario);
    // A panic inside the macOS drawing callback would show a crash report.
    let Some(models) = local_models() else {
        eprintln!("verified original image required");
        std::process::exit(1);
    };
    for tick in 1..=*samples.iter().max().expect("sample ticks required") {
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
        println!("{}", controls.iter().collect::<String>());
        if samples.contains(&tick) {
            let mut buffer = RenderBuffer::new();
            let viewport = Viewport::new(screen_width(), screen_height());
            if std::env::var_os("NETWARS_FRAME_TEXT").is_some() {
                scene.render_completed_mission_frame(&viewport, &mut buffer);
            } else if std::env::var_os("NETWARS_FRAME_INSTRUMENTS").is_some() {
                scene.render_mission_world_and_instruments(&viewport, &mut buffer);
            } else {
                scene.render_mission_world(&viewport, &mut buffer);
            }
            clear_background(BLACK);
            draw_scene_buffer(&buffer, Some(&models));
            let image = get_screen_data();
            assert_eq!((image.width(), image.height()), (640, 350));
            let mut pixels = Vec::with_capacity(640 * 350 * 3);
            for y in 0..350 {
                for x in 0..640 {
                    let rgba = image.get_image_data()[(349 - y) * 640 + x];
                    pixels.extend_from_slice(&rgba[..3]);
                }
            }
            std::fs::write(output.join(format!("{scenario}-{tick}.rgb")), pixels).unwrap();
            next_frame().await;
        }
    }
}
