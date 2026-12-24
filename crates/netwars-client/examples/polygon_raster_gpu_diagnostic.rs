//! Show the interactive renderer's coverage for a small synthetic triangle.
use macroquad::prelude::*;
use netwars_client::{
    draw::{Color as SceneColor, RenderBuffer, Viewport},
    polygon::classic_polygon_spans,
    spatial::draw_classic_spans,
    spatial_gui::draw_scene_buffer,
};

fn config() -> Conf {
    Conf {
        window_title: "NetWars polygon raster diagnostic".to_owned(),
        window_width: 640,
        window_height: 350,
        high_dpi: false,
        ..Default::default()
    }
}

#[macroquad::main(config)]
async fn main() {
    let mut buffer = RenderBuffer::new();
    let points = [(0, 0), (4, 0), (0, 4)];
    let spans = classic_polygon_spans(&points);
    draw_classic_spans(
        &spans,
        SceneColor::WHITE,
        &Viewport::new(screen_width(), screen_height()),
        &mut buffer,
    );
    clear_background(BLACK);
    draw_scene_buffer(&buffer, None);
    let image = get_screen_data();
    assert_eq!((image.width(), image.height()), (640, 350));
    for y in 0..350 {
        for x in 0..640 {
            let expected = (175..=179).contains(&y) && (320..=324 - (y - 175)).contains(&x);
            let pixel = image.get_image_data()[(349 - y) * 640 + x];
            assert_eq!(pixel[..3] == [255, 255, 255], expected, "pixel ({x}, {y})");
        }
    }
    println!("DOS polygon's 15 logical pixels matched through the GPU renderer");
}
