//! GPU check of star pixel size and independent edge clipping.
use macroquad::prelude::*;
use netwars_client::{
    draw::{RenderBuffer, Viewport},
    spatial::draw_classic_star,
    spatial_gui::draw_scene_buffer,
};

fn config() -> Conf {
    Conf {
        window_title: "NetWars star GPU verification".to_owned(),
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
    for (x, y, index) in [
        (0, 0, 0),
        (2, 2, 1),
        (-321, -1, 0),
        (319, -2, 0),
        (-321, 10, 1),
    ] {
        draw_classic_star(x, y, index, &vp, &mut buffer);
    }
    clear_background(BLACK);
    draw_scene_buffer(&buffer, None);
    let image = get_screen_data();
    assert_eq!((image.width(), image.height()), (640, 350));
    let expected = [(320, 175), (321, 175), (322, 177), (0, 174), (639, 173)];
    for y in 0..350 {
        for x in 0..640 {
            let pixel = image.get_image_data()[(349 - y) * 640 + x];
            assert_eq!(
                &pixel[..3],
                if expected.contains(&(x, y)) {
                    &[255, 255, 255]
                } else {
                    &[0, 0, 0]
                },
                "pixel ({x}, {y})"
            );
        }
    }
    println!("five expected star pixels; edge pixels clipped independently");
}
