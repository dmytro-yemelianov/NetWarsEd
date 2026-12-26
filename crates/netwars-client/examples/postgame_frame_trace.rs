//! Capture title and level-selector frames with the interactive GPU renderer.
use macroquad::prelude::*;
use netwars_client::{
    classic_menu::ClassicMenu,
    classic_models::local_models,
    draw::{RenderBuffer, Viewport},
    postgame::PostGame,
    spatial::FlightScene,
    spatial_gui::draw_scene_buffer,
};
use std::path::Path;

fn config() -> Conf {
    Conf {
        window_title: "NetWars postgame comparison".to_owned(),
        window_width: 640,
        window_height: 350,
        high_dpi: false,
        ..Default::default()
    }
}

#[macroquad::main(config)]
async fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("screen required");
    let output = args.next().expect("output directory required");
    let samples: Vec<usize> = args.map(|value| value.parse().unwrap()).collect();
    let mut scene = FlightScene::mission();
    scene.set_wireframe(std::env::var_os("NETWARS_WIREFRAME").is_some());
    let mut post = match mode.as_str() {
        "title" => PostGame::opening(),
        "selector" | "selector-levels" => {
            let mut post = PostGame::opening();
            post.key(13);
            post
        }
        "scores" => {
            for (i, name) in scene.high_score_names.iter_mut().enumerate() {
                name[..3].fill(b'A' + i as u8);
            }
            PostGame::new(None)
        }
        value if value.starts_with("initials-") => {
            let mut parts = value.split('-');
            assert_eq!(parts.next(), Some("initials"));
            let slot = parts.next().unwrap().parse().unwrap();
            let initials = parts.next().unwrap();
            let mut post = PostGame::new(Some(slot));
            if initials != "empty" {
                post.initials = initials.as_bytes().to_vec();
            }
            post
        }
        _ => panic!("unknown screen"),
    };
    // A panic inside the macOS drawing callback would show a crash report.
    let Some(models) = local_models() else {
        eprintln!("verified original image required");
        std::process::exit(1);
    };
    for number in 1..=*samples.iter().max().expect("sample frames required") {
        if mode == "selector-levels" && number > 1 {
            post.key(0x5000);
        }
        post.selector_frame();
        if samples.contains(&number) {
            let mut buffer = RenderBuffer::new();
            scene.render_postgame(&post, &Viewport::new(640.0, 350.0), &mut buffer);
            if let Ok(menu_state) = std::env::var("NETWARS_FRAME_MENU") {
                let mut menu = ClassicMenu::default();
                if std::env::var_os("NETWARS_WIREFRAME").is_some() {
                    menu.wireframe = true;
                    menu.selected[3] = [true, false, false];
                }
                if menu_state != "closed" {
                    let (group, item) = menu_state.split_once('-').unwrap();
                    menu.open = true;
                    menu.group = group.parse().unwrap();
                    menu.item = item.parse().unwrap();
                }
                scene.render_classic_menu(&menu, &Viewport::new(640.0, 350.0), &mut buffer);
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
                Path::new(&output).join(format!("{mode}-{number}.rgb")),
                pixels,
            )
            .unwrap();
            next_frame().await;
        }
    }
}
