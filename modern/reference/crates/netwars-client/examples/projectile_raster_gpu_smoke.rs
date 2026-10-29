//! Verify DOS projectile scanline pixels through the real GPU renderer.
use macroquad::prelude::*;
use netwars_client::{
    draw::{Color as SceneColor, RenderBuffer, Viewport},
    spatial::{classic_projectile_spans, draw_classic_spans},
    spatial_gui::draw_scene_buffer,
};

fn config() -> Conf {
    Conf {
        window_title: "NetWars projectile GPU verification".to_owned(),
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
    for (kind, x, y, outer, inner) in [
        (0, -20, 0, 2, 0),
        (1, 20, 0, 2, 1),
        (0, -319, -174, 1, 0),
        (0, 0, 0, 129, 0),
    ] {
        let spans = classic_projectile_spans(kind, x, y, outer, inner);
        draw_classic_spans(&spans, SceneColor::WHITE, &vp, &mut buffer);
    }
    clear_background(BLACK);
    draw_scene_buffer(&buffer, None);
    let image = get_screen_data();
    assert_eq!((image.width(), image.height()), (640, 350));
    for y in 0..350_i32 {
        for x in 0..640_i32 {
            let dy = (y - 175).abs();
            let filled_dx = (x - 300).abs();
            let ring_dx = (x - 340).abs();
            let width = match dy {
                0 => 3,
                1 => 2,
                2 => 1,
                _ => -1,
            };
            let filled = filled_dx <= width;
            let ring = ring_dx <= width && (dy != 0 || ring_dx >= 2);
            let marker = [(1, 0), (0, 1), (1, 1), (2, 1), (1, 2)].contains(&(x, y));
            let pixel = image.get_image_data()[(349 - y as usize) * 640 + x as usize];
            assert_eq!(
                &pixel[..3],
                if filled || ring || marker {
                    &[255, 255, 255]
                } else {
                    &[0, 0, 0]
                },
                "pixel ({x}, {y})"
            );
        }
    }
    println!("DOS filled projectile, impact ring, edge marker and oversized rejection matched");
}
