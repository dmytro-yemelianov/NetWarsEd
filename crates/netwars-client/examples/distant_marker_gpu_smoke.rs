//! GPU check for exact logical distant-marker pixels at native resolution.
use macroquad::prelude::*;
use netwars_client::{
    draw::{Color as SceneColor, RenderBuffer, Viewport},
    spatial::{draw_classic_marker, draw_distant_marker},
    spatial_gui::draw_scene_buffer,
};

fn config() -> Conf {
    Conf {
        window_title: "NetWars marker GPU verification".to_owned(),
        window_width: 640,
        window_height: 350,
        high_dpi: false,
        ..Default::default()
    }
}

#[macroquad::main(config)]
async fn main() {
    let mut buffer = RenderBuffer::new();
    let vp = Viewport::new(screen_width(), screen_height());
    draw_distant_marker(0, 0, &vp, &mut buffer);
    draw_distant_marker(-320, 0, &vp, &mut buffer);
    draw_classic_marker(10, 0, SceneColor::rgb(1.0, 0.0, 0.0), &vp, &mut buffer);
    clear_background(BLACK);
    draw_scene_buffer(&buffer, None);
    let image = get_screen_data();
    assert_eq!((image.width(), image.height()), (640, 350));
    for y in 0..350 {
        for x in 0..640 {
            let expected =
                [(320, 174), (319, 175), (320, 175), (321, 175), (320, 176)].contains(&(x, y));
            let radar =
                [(330, 174), (329, 175), (330, 175), (331, 175), (330, 176)].contains(&(x, y));
            let pixel = image.get_image_data()[(349 - y) * 640 + x];
            assert_eq!(
                &pixel[..3],
                if expected {
                    &[255, 255, 255]
                } else if radar {
                    &[255, 0, 0]
                } else {
                    &[0, 0, 0]
                },
                "pixel ({x}, {y})"
            );
        }
    }
    if let Some(path) = std::env::args().nth(1) {
        image.export_png(&path);
    }
    println!("white and colored five-pixel markers matched; clipped edge marker absent");
}
