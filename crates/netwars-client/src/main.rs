//! NetWars Interactive Vector Client.

#[cfg(feature = "gui")]
use macroquad::prelude::*;
use netwars_client::draw::{DrawCommand, RenderBuffer, Viewport};
use netwars_client::engine::GameEngine;
use netwars_client::input::InputState;

#[cfg(feature = "gui")]
fn window_conf() -> Conf {
    Conf {
        window_title: "NetWars (1993 Vector Reconstruction)".to_string(),
        window_width: 1024,
        window_height: 768,
        high_dpi: true,
        ..Default::default()
    }
}

#[cfg(feature = "gui")]
#[macroquad::main(window_conf)]
async fn main() {
    let mut engine = GameEngine::new(0, &[1, 2, 3]);
    let mut input = InputState::new();
    let mut buf = RenderBuffer::new();

    loop {
        // Keyboard mapping
        input.turn_left = is_key_down(KeyCode::Left) || is_key_down(KeyCode::A);
        input.turn_right = is_key_down(KeyCode::Right) || is_key_down(KeyCode::D);
        input.thrust_forward = is_key_down(KeyCode::Up) || is_key_down(KeyCode::W);
        input.thrust_reverse = is_key_down(KeyCode::Down) || is_key_down(KeyCode::S);
        input.fire = is_key_down(KeyCode::Space) || is_key_down(KeyCode::Enter);

        // Radar zoom controls (+ and -)
        if is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd) {
            engine.hud.zoom_in();
        }
        if is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract) {
            engine.hud.zoom_out();
        }

        // 100 Hz simulation step
        let dt = get_frame_time();
        let _ = engine.update(dt, input.to_ship_input());

        // Render scene to draw commands
        let vp = Viewport::new(screen_width(), screen_height());
        buf.clear();
        engine.render_scene(&vp, &mut buf);

        // Clear screen to deep space black
        clear_background(BLACK);

        // Execute abstract draw commands
        for cmd in &buf.commands {
            match cmd {
                DrawCommand::Line(line) => {
                    draw_line(
                        line.start.x,
                        line.start.y,
                        line.end.x,
                        line.end.y,
                        line.thickness,
                        Color::new(line.color.r, line.color.g, line.color.b, line.color.a),
                    );
                }
                DrawCommand::Circle { center, radius, color, filled } => {
                    let col = Color::new(color.r, color.g, color.b, color.a);
                    if *filled {
                        draw_circle(center.x, center.y, *radius, col);
                    } else {
                        draw_circle_lines(center.x, center.y, *radius, 1.5, col);
                    }
                }
                DrawCommand::Text { text, pos, size, color } => {
                    let col = Color::new(color.r, color.g, color.b, color.a);
                    draw_text(text, pos.x, pos.y, *size, col);
                }
            }
        }

        next_frame().await;
    }
}

#[cfg(not(feature = "gui"))]
fn main() {
    println!("NetWars client library. Run with --features gui to launch the interactive vector interface.");
}
