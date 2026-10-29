//! Verify representative native EGA line pixels through the GPU renderer.
use macroquad::prelude::*;
use netwars_client::{
    draw::{Color as SceneColor, RenderBuffer, Viewport},
    line::{classic_direct_line_spans, classic_line_spans},
    spatial::draw_classic_spans,
    spatial_gui::draw_scene_buffer,
};

fn config() -> Conf {
    Conf {
        window_title: "NetWars line raster verification".to_owned(),
        window_width: 640,
        window_height: 350,
        high_dpi: false,
        ..Default::default()
    }
}

#[macroquad::main(config)]
async fn main() {
    let mut buffer = RenderBuffer::new();
    let viewport = Viewport::new(screen_width(), screen_height());
    for line in [(0, 0, 12, 3), (0, 10, -3, 22)] {
        let spans = classic_line_spans(line.0, line.1, line.2, line.3);
        draw_classic_spans(&spans, SceneColor::WHITE, &viewport, &mut buffer);
    }
    let wrapped = classic_direct_line_spans(-321, 0, -318, 0);
    draw_classic_spans(&wrapped, SceneColor::WHITE, &viewport, &mut buffer);
    clear_background(BLACK);
    draw_scene_buffer(&buffer, None);
    let image = get_screen_data();
    assert_eq!((image.width(), image.height()), (640, 350));
    let expected = [
        (0, 0),
        (1, 0),
        (2, 1),
        (3, 1),
        (4, 1),
        (5, 1),
        (6, 2),
        (7, 2),
        (8, 2),
        (9, 2),
        (10, 3),
        (11, 3),
        (12, 3),
        (0, 10),
        (0, 11),
        (-1, 12),
        (-1, 13),
        (-1, 14),
        (-1, 15),
        (-2, 16),
        (-2, 17),
        (-2, 18),
        (-2, 19),
        (-3, 20),
        (-3, 21),
        (-3, 22),
        (-65, 102),
        (-64, 102),
        (-63, 102),
        (-62, 102),
    ];
    for y in 0..350 {
        for x in 0..640 {
            let pixel = image.get_image_data()[(349 - y) * 640 + x];
            let covered = expected.contains(&(x as i16 - 320, y as i16 - 175));
            assert_eq!(pixel[..3] == [255, 255, 255], covered, "pixel ({x}, {y})");
        }
    }
    println!("DOS shallow, steep and direct wrapped line pixels matched through the GPU renderer");
}
