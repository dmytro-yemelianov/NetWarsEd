//! NetWars Interactive Vector Client.

#[cfg(feature = "gui")]
use macroquad::prelude::*;
use netwars_client::draw::{DrawCommand, RenderBuffer, Viewport};
use netwars_client::engine::GameEngine;
use netwars_client::input::InputState;

#[cfg(feature = "gui")]
fn window_conf() -> Conf {
    Conf {
        window_title: "NetWarsEd".to_string(),
        window_width: 1024,
        window_height: 768,
        high_dpi: true,
        ..Default::default()
    }
}

#[cfg(feature = "gui")]
#[macroquad::main(window_conf)]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(feature = "gui")]
fn save_recording(
    engine: &GameEngine,
    options: &netwars_client::session::Options,
) -> netwars_recording::Result<()> {
    if let (Some(path), Some(replay)) = (&options.record, engine.recording()) {
        netwars_recording::save_replay(path, replay)?;
    }
    Ok(())
}

#[cfg(feature = "gui")]
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.is_empty()
        || arguments == ["--flight"]
        || arguments == ["--flight-demo"]
        || arguments == ["--flight-practice"]
        || arguments == ["--flight-mission"]
        || arguments == ["--flight-preview"]
    {
        netwars_client::spatial_gui::run(
            arguments == ["--flight-demo"],
            arguments == ["--flight-practice"],
            arguments.is_empty() || arguments == ["--flight"] || arguments == ["--flight-mission"],
        )
        .await;
        return Ok(());
    }
    use netwars_client::{
        audio::SoundBank,
        effects::Effects,
        gui,
        menu::{Action, Intent, Menu, Screen},
        session::{Options, Playback},
    };
    use netwars_recording::{read_checkpoint, read_replay, save_checkpoint, Checkpoint};
    let options = Options::parse(arguments.into_iter().filter(|arg| arg != "--planar"))?;
    let replay = options.replay.as_ref().map(read_replay).transpose()?;
    let mut playback = replay.as_ref().map(Playback::new).transpose()?;
    let mut engine = GameEngine::new(0, &[1, 2, 3]);
    if let Some(path) = &options.load {
        engine.restore_checkpoint(read_checkpoint(path)?)?;
    }
    if options.record.is_some() {
        engine.start_recording()?;
    }
    if let Some(player) = &playback {
        engine.restore_checkpoint(Checkpoint {
            ruleset: player.ruleset(),
            state: *player.state(),
        })?;
    }
    let mut message = None;
    let sounds = match SoundBank::load().await {
        Ok(bank) => Some(bank),
        Err(error) => {
            message = Some(format!("Sound unavailable: {error}"));
            None
        }
    };
    let mut menu = Menu::new(playback.is_some() || options.load.is_some());
    let mut effects = Effects::default();
    let mut buf = RenderBuffer::new();
    let mut stopped = false;
    let mut quit_pending = false;
    let mut saved_round = false;
    let mut saved_full = false;
    let mut fire_suppressed = true;
    let mut previous_mouse = mouse_position();
    prevent_quit();

    loop {
        let dt = get_frame_time();
        let mut skip_simulation = false;
        let mut cues = Vec::new();
        let audio_before = (menu.muted, menu.volume);
        let playing_before = menu.is_playing();
        let complete = playback
            .as_ref()
            .map_or_else(|| engine.round_finished(), Playback::is_finished);
        let mut intent = Intent::None;
        if quit_pending {
            if is_key_pressed(KeyCode::Escape) {
                break;
            }
            if is_key_pressed(KeyCode::F9) {
                match save_recording(&engine, &options) {
                    Ok(()) => break,
                    Err(error) => {
                        message = Some(format!(
                            "Save failed: {error}. F9 retry / Esc discard and quit"
                        ))
                    }
                }
            }
        } else {
            if is_quit_requested() {
                intent = Intent::Quit;
            } else if is_key_pressed(KeyCode::Escape) {
                intent = menu.escape();
            } else if is_key_pressed(KeyCode::R) && menu.screen != Screen::Controls {
                intent = Intent::Restart;
            } else if let Some(action) = gui::menu_action(
                &mut menu,
                playback.is_some(),
                !stopped && !complete,
                previous_mouse,
            ) {
                intent = menu.choose(action);
            }
            if is_key_pressed(KeyCode::M) {
                menu.choose(Action::Sound);
            }
        }
        previous_mouse = mouse_position();
        match intent {
            Intent::Quit => match save_recording(&engine, &options) {
                Ok(()) => break,
                Err(error) => {
                    message = Some(format!(
                        "Save failed: {error}. F9 retry / Esc discard and quit"
                    ));
                    quit_pending = true;
                    menu.show(Screen::Paused);
                }
            },
            Intent::Resume => {
                if stopped {
                    message = Some("Start a new match to recover from the error".into());
                } else {
                    menu.show(if complete {
                        Screen::Finished
                    } else {
                        Screen::Playing
                    });
                }
                skip_simulation = true;
                fire_suppressed = true;
            }
            Intent::Restart => {
                let result = if let Some(player) = playback.as_mut() {
                    player
                        .frame(0.0, true)
                        .map(|_| {
                            engine.state = *player.state();
                            engine.recent_events.clear();
                        })
                        .map_err(netwars_client::engine::EngineError::from)
                } else {
                    engine.restart()
                };
                match result {
                    Ok(()) => {
                        effects.clear();
                        stopped = false;
                        saved_round = false;
                        message = None;
                        menu.show(Screen::Playing);
                    }
                    Err(error) => {
                        message = Some(format!("Restart failed: {error}"));
                        stopped = true;
                        menu.show(Screen::Paused);
                    }
                }
                if let Some(bank) = &sounds {
                    bank.stop();
                }
                skip_simulation = true;
                fire_suppressed = true;
            }
            Intent::None => {}
        }
        if audio_before != (menu.muted, menu.volume) || (playing_before && !menu.is_playing()) {
            if let Some(bank) = &sounds {
                bank.stop();
            }
        }
        if !quit_pending {
            if is_key_pressed(KeyCode::F5) {
                message = Some(
                    match save_checkpoint(&options.snapshot, &engine.checkpoint()) {
                        Ok(()) => "Checkpoint saved".into(),
                        Err(error) => format!("Checkpoint save failed: {error}"),
                    },
                );
            }
            if is_key_pressed(KeyCode::F6) && playback.is_none() {
                match read_checkpoint(&options.snapshot)
                    .map_err(netwars_client::engine::EngineError::from)
                    .and_then(|c| engine.restore_checkpoint(c))
                {
                    Ok(()) => {
                        effects.clear();
                        if let Some(bank) = &sounds {
                            bank.stop();
                        }
                        stopped = false;
                        saved_round = false;
                        menu.show(Screen::Paused);
                        message = Some("Checkpoint loaded — resume when ready".into());
                        skip_simulation = true;
                        fire_suppressed = true;
                    }
                    Err(error) => message = Some(format!("Checkpoint load failed: {error}")),
                }
            }
            if is_key_pressed(KeyCode::F9) && options.record.is_some() {
                message = Some(match save_recording(&engine, &options) {
                    Ok(()) => "Replay saved".into(),
                    Err(error) => format!("Replay save failed: {error}"),
                });
            }
        }
        if !is_key_down(KeyCode::Enter) && !is_key_down(KeyCode::Space) {
            fire_suppressed = false;
        }
        if menu.is_playing() && !stopped && !quit_pending && !skip_simulation {
            let input = InputState {
                turn_left: is_key_down(KeyCode::Left) || is_key_down(KeyCode::A),
                turn_right: is_key_down(KeyCode::Right) || is_key_down(KeyCode::D),
                thrust_forward: is_key_down(KeyCode::Up) || is_key_down(KeyCode::W),
                brake: is_key_down(KeyCode::Down) || is_key_down(KeyCode::S),
                fire: !fire_suppressed
                    && (is_key_down(KeyCode::Space) || is_key_down(KeyCode::Enter)),
            };
            if is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd) {
                engine.hud.zoom_in();
            }
            if is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract) {
                engine.hud.zoom_out();
            }
            let result = if let Some(player) = playback.as_mut() {
                player
                    .frame(dt, false)
                    .map(|events| {
                        engine.state = *player.state();
                        engine.recent_events = events;
                        if player.reset_in_frame() {
                            effects.clear();
                            if let Some(bank) = &sounds {
                                bank.stop();
                            }
                        }
                        cues.extend_from_slice(player.cues());
                    })
                    .map_err(netwars_client::engine::EngineError::from)
            } else {
                engine
                    .frame(dt, input.to_ship_input(), false)
                    .map(|_| cues.extend_from_slice(&engine.recent_cues))
            };
            if let Err(error) = result {
                eprintln!("{error}");
                message = Some(format!("Stopped: {error}"));
                stopped = true;
                menu.show(Screen::Paused);
                if let Some(bank) = &sounds {
                    bank.stop();
                }
            }
        }
        let animate = menu.is_playing() || menu.screen == Screen::Finished;
        let mix = effects.frame(
            if animate { dt } else { 0.0 },
            &cues,
            engine.ruleset(),
            &engine.state,
            engine.player_slot,
        );
        if let Some(bank) = &sounds {
            bank.play(mix, f32::from(menu.volume) / 100.0, menu.muted);
        }
        let complete = playback
            .as_ref()
            .map_or_else(|| engine.round_finished(), Playback::is_finished);
        if complete && menu.is_playing() {
            menu.show(Screen::Finished);
        }
        if engine.recording_full() && !saved_full {
            message = Some(match save_recording(&engine, &options) {
                Ok(()) => "Recording limit reached: replay saved, match continues".into(),
                Err(error) => format!("Recording limit reached; save failed: {error}. F9 retries"),
            });
            saved_full = true;
        }
        if playback.is_none() && options.record.is_some() && engine.round_finished() {
            if !saved_round {
                message = Some(match save_recording(&engine, &options) {
                    Ok(()) => "Round replay saved".into(),
                    Err(error) => format!("Replay save failed: {error}"),
                });
                saved_round = true;
            }
        } else {
            saved_round = false;
        }

        let vp = Viewport::new(screen_width(), screen_height());
        buf.clear();
        engine.render_scene(&vp, &mut buf);
        effects.render(
            engine.ruleset(),
            &engine.state,
            engine.player_slot,
            &vp,
            &mut buf,
        );
        clear_background(BLACK);
        draw_buffer(&buf);
        if let Some(player) = &playback {
            draw_text(
                format!("REPLAY / ACTION {}", player.cursor()),
                screen_width() - 280.0,
                22.0,
                16.0,
                SKYBLUE,
            );
        } else if options.record.is_some() {
            draw_text(
                if engine.recording_full() {
                    "RECORDING FULL / F9 SAVE"
                } else {
                    "RECORDING / F9 SAVE"
                },
                screen_width() - 245.0,
                22.0,
                16.0,
                ORANGE,
            );
        }
        draw_text(
            "W THRUST   S BRAKE   A/D TURN   SPACE FIRE   ESC MENU   M SOUND",
            20.0,
            96.0,
            14.0,
            GRAY,
        );
        if menu.muted || menu.volume == 0 {
            draw_text("SOUND OFF", screen_width() - 115.0, 48.0, 14.0, GRAY);
        }
        gui::render_menu(
            &menu,
            &engine.state,
            playback.is_some(),
            !stopped && !complete,
        );
        if let Some(text) = &message {
            let short: String = text
                .chars()
                .take(((screen_width() - 40.0) / 7.0).max(10.0) as usize)
                .collect();
            draw_text(
                &short,
                20.0,
                if menu.is_playing() {
                    118.0
                } else {
                    screen_height() - 8.0
                },
                14.0,
                if stopped || quit_pending { RED } else { YELLOW },
            );
        }
        if quit_pending {
            draw_text(
                "F9 RETRY SAVE / ESC DISCARD AND QUIT",
                20.0,
                140.0,
                18.0,
                ORANGE,
            );
        }
        next_frame().await;
    }
    if let Some(bank) = &sounds {
        bank.stop();
    }
    Ok(())
}

#[cfg(feature = "gui")]
fn draw_buffer(buf: &RenderBuffer) {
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
            DrawCommand::Polygon { points, color } => {
                if points.len() < 3 {
                    continue;
                }
                let col = Color::new(color.r, color.g, color.b, color.a);
                for triangle in points[1..].windows(2) {
                    draw_triangle(
                        vec2(points[0].x, points[0].y),
                        vec2(triangle[0].x, triangle[0].y),
                        vec2(triangle[1].x, triangle[1].y),
                        col,
                    );
                }
            }
            DrawCommand::Circle {
                center,
                radius,
                color,
                filled,
            } => {
                let col = Color::new(color.r, color.g, color.b, color.a);
                if *filled {
                    draw_circle(center.x, center.y, *radius, col);
                } else {
                    draw_circle_lines(center.x, center.y, *radius, 1.5, col);
                }
            }
            DrawCommand::Text {
                text,
                pos,
                size,
                color,
                style: _,
            } => {
                let col = Color::new(color.r, color.g, color.b, color.a);
                draw_text(text, pos.x, pos.y, *size, col);
            }
        }
    }
}

#[cfg(not(feature = "gui"))]
fn main() {
    println!("NetWars client library. Run with --features gui to launch the interactive vector interface.");
}
