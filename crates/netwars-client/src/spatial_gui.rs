//! Interactive flight reconstruction. Archived planar recordings use the old viewer.
use crate::{
    audio::MissionSounds,
    classic_menu::ClassicMenu,
    classic_models::{local_models, ClassicModels},
    draw::{classic_bitmap_pixels, DrawCommand, RenderBuffer, TextStyle, Viewport},
    mission_flow::{self, FlowInput},
    postgame::{PostGame, PostGameScreen},
    postgame_controls::{self, AppliedAction, PostGameInput},
    scores::{default_score_path, ScoreBoard, ScoreStore},
    spatial::{BattleStatus, BiosPhase, EncounterMode, FlightScene, PilotInput, WeaponControls},
    spatial_controls::{Button, ControlFrame, SteeringMode},
};
use macroquad::prelude::*;
use netwars_spatial::Input;

fn title_menu_key() -> i16 {
    for (key, code) in [
        (KeyCode::Enter, 13),
        (KeyCode::Escape, 27),
        (KeyCode::Space, 32),
        (KeyCode::Up, 0x4800),
        (KeyCode::Down, 0x5000),
        (KeyCode::Left, 0x4b00),
        (KeyCode::Right, 0x4d00),
        (KeyCode::F1, 0x3b00),
        (KeyCode::G, b'G' as i16),
        (KeyCode::C, b'C' as i16),
        (KeyCode::S, b'S' as i16),
        (KeyCode::R, b'R' as i16),
    ] {
        if is_key_pressed(key) {
            return code;
        }
    }
    0
}

/// Draw the same scene command buffer used by the interactive flight client.
#[doc(hidden)]
pub fn draw_scene_buffer(buffer: &RenderBuffer, classic_models: Option<&ClassicModels>) {
    for command in &buffer.commands {
        match command {
            DrawCommand::Line(l) => draw_line(
                l.start.x,
                l.start.y,
                l.end.x,
                l.end.y,
                l.thickness,
                Color::new(l.color.r, l.color.g, l.color.b, l.color.a),
            ),
            DrawCommand::Polygon { points, color } => {
                if points.len() < 3 {
                    continue;
                }
                let color = Color::new(color.r, color.g, color.b, color.a);
                for triangle in points[1..].windows(2) {
                    draw_triangle(
                        vec2(points[0].x, points[0].y),
                        vec2(triangle[0].x, triangle[0].y),
                        vec2(triangle[1].x, triangle[1].y),
                        color,
                    );
                }
            }
            DrawCommand::Circle {
                center,
                radius,
                color,
                filled,
            } => {
                let c = Color::new(color.r, color.g, color.b, color.a);
                if *filled {
                    draw_circle(center.x, center.y, *radius, c);
                } else {
                    draw_circle_lines(center.x, center.y, *radius, 1.0, c);
                }
            }
            DrawCommand::Text {
                text,
                pos,
                size,
                color,
                style,
            } => {
                let color = Color::new(color.r, color.g, color.b, color.a);
                match (style, classic_models) {
                    (
                        TextStyle::ClassicBitmap {
                            pixel_width,
                            pixel_height,
                        },
                        Some(models),
                    ) => {
                        for (x, y) in classic_bitmap_pixels(models.bitmap_font(), text.as_bytes()) {
                            draw_rectangle(
                                pos.x + x as f32 * pixel_width,
                                pos.y + y as f32 * pixel_height,
                                *pixel_width,
                                *pixel_height,
                                color,
                            );
                        }
                    }
                    (TextStyle::ClassicBitmap { pixel_height, .. }, None) => {
                        draw_text(text, pos.x, pos.y + 8.0 * pixel_height, *size, color);
                    }
                    _ => {
                        draw_text(text, pos.x, pos.y, *size, color);
                    }
                }
            }
        }
    }
}

pub async fn run(demo: bool, practice: bool, mission: bool) {
    let mut scene = if practice {
        FlightScene::practice()
    } else if mission {
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs() as i64);
        FlightScene::mission_with_timestamp(seconds)
    } else {
        FlightScene::default()
    };
    let mut buffer = RenderBuffer::new();
    let mut score_store = if mission {
        match ScoreStore::open(default_score_path()) {
            Ok((store, saved)) => {
                if let Some(saved) = saved {
                    scene.high_scores = saved.scores;
                    scene.high_score_names = saved.names;
                }
                Some(store)
            }
            Err(error) => {
                eprintln!("High scores unavailable; preserving existing file: {error}");
                None
            }
        }
    } else {
        None
    };
    let classic_models = local_models();
    let mut paused = false;
    let mut sounds = if mission {
        match MissionSounds::load().await {
            Ok(sounds) => Some(sounds),
            Err(error) => {
                eprintln!("Mission audio unavailable: {error}");
                None
            }
        }
    } else {
        None
    };
    let mut muted = false;
    let mut steering = SteeringMode::default();
    let mut classic_menu = ClassicMenu::default();
    let mut help = !mission;
    let mut weapons = WeaponControls::default();
    let mut intro = false;
    let mut bios_phase = BiosPhase::default();
    let mut postgame = (scene.mode() == EncounterMode::Mission).then(PostGame::opening);
    let mut menu_screen = PostGameScreen::Title;
    prevent_quit();
    loop {
        let frame_dt = f64::from(get_frame_time());
        let _ = bios_phase.advance(frame_dt);
        if !paused {
            if let Some(sounds) = &mut sounds {
                sounds.advance(frame_dt);
            }
        }
        let status_at_frame_start = scene.battle_status();
        if is_quit_requested() {
            break;
        }
        if scene.mode() == EncounterMode::Mission && (scene.game_over || postgame.is_some()) {
            if postgame.is_none() {
                if let Some(sounds) = &mut sounds {
                    sounds.stop();
                }
                postgame = Some(PostGame::after_game(scene.high_score_slot, menu_screen));
            }
            let post = postgame.as_mut().expect("postgame initialized");
            let edit_key = if is_key_pressed(KeyCode::Backspace) {
                Some(8)
            } else if is_key_pressed(KeyCode::Delete) {
                Some(0x5300)
            } else if is_key_pressed(KeyCode::Enter) {
                Some(13)
            } else if is_key_pressed(KeyCode::Escape) {
                Some(27)
            } else {
                None
            };
            let mut characters = Vec::new();
            if post.screen == PostGameScreen::Initials {
                while let Some(character) = get_char_pressed() {
                    characters.push(character);
                }
            }
            let (x, y) = mouse_position();
            let cursor_y = y * 350.0 / screen_height();
            let input = PostGameInput {
                title_key: title_menu_key(),
                edit_key,
                characters: &characters,
                up: is_key_pressed(KeyCode::Up),
                down: is_key_pressed(KeyCode::Down),
                escape: is_key_pressed(KeyCode::Escape),
                enter: is_key_pressed(KeyCode::Enter),
                quit: is_key_pressed(KeyCode::Q),
                cursor: ((x * 640.0 / screen_width()) as i16, cursor_y as i16),
                cursor_y,
                click: is_mouse_button_pressed(MouseButton::Left),
            };
            let result = postgame_controls::dispatch(post, &mut classic_menu, &input);
            postgame_controls::sync_settings(
                &mut scene,
                &mut steering,
                &mut muted,
                &classic_menu,
                &result,
            );
            if result.sound_changed {
                if let Some(sounds) = &mut sounds {
                    sounds.set_muted(muted);
                }
            }
            if result.quit {
                break;
            }
            if result.toggle_help {
                help = !help;
            }
            match postgame_controls::apply(&mut scene, &mut intro, &mut weapons, result.action) {
                AppliedAction::SaveScores => {
                    if let Some(store) = &mut score_store {
                        let board = ScoreBoard {
                            scores: scene.high_scores,
                            names: scene.high_score_names,
                        };
                        if let Err(error) = store.save(&board) {
                            eprintln!("Could not save high scores: {error}");
                        }
                    }
                }
                AppliedAction::StartLevel => {
                    menu_screen = post.menu_screen();
                    postgame = None;
                    next_frame().await;
                    continue;
                }
                AppliedAction::None => {}
            }
            let post = postgame.as_mut().expect("active postgame");
            post.advance_menu(frame_dt);
            post.selector_frame();
            buffer.clear();
            scene.render_postgame(
                post,
                &Viewport::new(screen_width(), screen_height()),
                &mut buffer,
            );
            if matches!(post.screen, PostGameScreen::Title | PostGameScreen::Scores) {
                scene.render_classic_menu(
                    &classic_menu,
                    &Viewport::new(screen_width(), screen_height()),
                    &mut buffer,
                );
            }
            clear_background(BLACK);
            draw_scene_buffer(&buffer, classic_models.as_deref());
            if help && matches!(post.screen, PostGameScreen::Title | PostGameScreen::Scores) {
                draw_text(
                    "ENTER: SELECT LEVEL   F3: STEERING   LMB: FIRE   RMB: MISSILE",
                    20.0,
                    screen_height() - 44.0,
                    16.0,
                    WHITE,
                );
            }
            next_frame().await;
            continue;
        }
        if is_key_pressed(KeyCode::Q) {
            break;
        }
        let mut skip = false;
        if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::F2) {
            paused = !paused;
            if paused {
                if let Some(sounds) = &mut sounds {
                    sounds.stop();
                }
            } else {
                let _ = scene.sync_timer_phase(bios_phase.phase());
            }
            skip = true;
        }
        if is_key_pressed(KeyCode::M) {
            muted = !muted;
            classic_menu.sound_enabled = !muted;
            classic_menu.selected[2] = [muted, !muted, false];
            if let Some(sounds) = &mut sounds {
                sounds.set_muted(muted);
            }
        }
        if is_key_pressed(KeyCode::F1) {
            help = !help;
        }
        if scene.mode() == EncounterMode::Mission && is_key_pressed(KeyCode::F3) {
            steering = steering.next_mode();
            classic_menu.mouse_enabled = steering != SteeringMode::Keyboard;
            classic_menu.mouse_reversed = steering == SteeringMode::ReversedMouse;
            classic_menu.selected[1] = [
                steering == SteeringMode::Keyboard,
                steering == SteeringMode::Mouse,
                steering == SteeringMode::ReversedMouse,
            ];
        }
        let restart = is_key_pressed(KeyCode::R);
        if restart {
            if let Some(sounds) = &mut sounds {
                sounds.stop();
            }
        }
        let flow = mission_flow::advance(
            &mut scene,
            &mut intro,
            FlowInput {
                paused,
                skip,
                restart,
                accept: is_key_pressed(KeyCode::Enter)
                    || is_mouse_button_pressed(MouseButton::Left),
            },
        );
        skip = flow.skip;
        let intro_frame = flow.intro_frame;
        let intro_accepted = flow.intro_accepted;
        let frame = ControlFrame {
            up: is_key_down(KeyCode::Up),
            down: is_key_down(KeyCode::Down),
            left: is_key_down(KeyCode::Left),
            right: is_key_down(KeyCode::Right),
            shift: is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift),
            control: is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl),
            space: Button {
                held: is_key_down(KeyCode::Space),
                pressed: is_key_pressed(KeyCode::Space),
            },
            enter: Button {
                held: is_key_down(KeyCode::Enter),
                pressed: is_key_pressed(KeyCode::Enter),
            },
            left_mouse: Button {
                held: is_mouse_button_down(MouseButton::Left),
                pressed: is_mouse_button_pressed(MouseButton::Left),
            },
            right_mouse: Button {
                held: is_mouse_button_down(MouseButton::Right),
                pressed: is_mouse_button_pressed(MouseButton::Right),
            },
            cursor: mouse_position(),
            viewport: (screen_width(), screen_height()),
        };
        scene.set_mouse_aim(frame.mouse_aim(steering));
        frame.sample_weapons(
            &mut weapons,
            paused
                || skip
                || intro
                || intro_accepted
                || scene.shields <= 0
                || !scene.is_simulating(),
        );
        if !paused
            && !skip
            && !intro
            && scene.is_simulating()
            && (is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd))
        {
            scene.zoom_radar(true);
        }
        if !paused
            && !skip
            && !intro
            && scene.is_simulating()
            && (is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract))
        {
            scene.zoom_radar(false);
        }
        if !paused && !skip && !intro && scene.is_simulating() {
            let mut controls = |ticks| {
                if demo {
                    // Fixed input script per simulation update, independent of render rate.
                    let tick = ticks % 1000;
                    PilotInput {
                        flight: Input {
                            accelerate: tick < 20,
                            pitch_down: (35..70).contains(&tick),
                            pitch_up: (150..185).contains(&tick),
                            yaw_right: (220..245).contains(&tick),
                            fire: tick % 100 < 35,
                            ..Input::default()
                        },
                        missile: tick == 2 || tick == 8,
                    }
                } else {
                    frame.pilot_input(&mut weapons)
                }
            };
            if intro_accepted {
                let _ = scene.start_after_intro(bios_phase.phase(), controls(scene.ticks));
            } else {
                let _ = scene.frame_with_controls(frame_dt, controls);
            }
        }
        let events = scene.take_speaker_events();
        if !paused {
            if let (Some(sounds), Some(cue)) = (&mut sounds, events.last()) {
                sounds.play(*cue);
            }
        }
        let just_won = scene.mode() == EncounterMode::Mission
            && status_at_frame_start == BattleStatus::Playing
            && scene.battle_status() == BattleStatus::Victory;
        if !paused
            && !skip
            && scene.mode() == EncounterMode::Mission
            && scene.battle_status() == BattleStatus::Victory
            && !just_won
        {
            scene.interstage_frame();
        }
        buffer.clear();
        let viewport = Viewport::new(screen_width(), screen_height());
        if intro {
            scene.render_stage_intro(&viewport, &mut buffer);
        } else if just_won {
            scene.render_completed_mission_frame(&viewport, &mut buffer);
        } else {
            scene.render(&viewport, &mut buffer);
        }
        clear_background(BLACK);
        draw_scene_buffer(&buffer, classic_models.as_deref());
        if !intro
            && !intro_frame
            && (scene.mode() != EncounterMode::Mission
                || scene.battle_status() != BattleStatus::Victory)
        {
            if scene.mode() != EncounterMode::Mission || help {
                draw_text(
                    "LMB/SPACE FIRE   RMB/ENTER MISSILE   ARROWS STEER   F1 HELP",
                    20.0,
                    screen_height() - 22.0,
                    16.0,
                    GRAY,
                );
            }
            if help {
                for (i, text) in [
                    "UP: NOSE DOWN / DOWN: NOSE UP (flight controls)",
                    "SHIFT: FASTER / CTRL: SLOWER, THEN REVERSE",
                    "HOLD LMB: FIRE / CLICK RMB: LOCKED MISSILE",
                    "F3: KEYBOARD / MOUSE / REVERSED MOUSE",
                    "+/-: RADAR RANGE   ESC/F2: PAUSE   M: MUTE   R: RESET   Q: QUIT",
                    if scene.mode() == EncounterMode::Practice {
                        "TRAINING TARGETS / R RESTARTS WITH FULL AMMO"
                    } else {
                        "ENEMIES FIGHT BACK / R RESTARTS WITH FULL SHIELDS AND AMMO"
                    },
                ]
                .iter()
                .enumerate()
                {
                    draw_text(text, 20.0, 106.0 + i as f32 * 22.0, 16.0, GRAY);
                }
            }
        }
        if paused {
            draw_text("PAUSED", screen_width() * 0.5 - 65.0, 70.0, 30.0, YELLOW);
        }
        match scene.battle_status() {
            BattleStatus::Playing => {}
            BattleStatus::Victory if scene.mode() != EncounterMode::Mission => {
                let message = if scene.mode() == EncounterMode::Mission {
                    format!("SECTOR CLEAR / BONUS {} / ENTER NEXT", scene.stage_bonus)
                } else {
                    "SECTOR CLEAR / R RESTART".to_owned()
                };
                draw_text(
                    &message,
                    screen_width() * 0.5 - 260.0,
                    screen_height() * 0.5,
                    24.0,
                    GREEN,
                );
            }
            BattleStatus::Victory => {}
            BattleStatus::Defeat if scene.mode() == EncounterMode::Mission => {}
            BattleStatus::Defeat => {
                let text = if scene.new_high_score {
                    format!("NEW HIGH SCORE {} / R RESTART", scene.score)
                } else {
                    "GAME OVER / R RESTART".to_owned()
                };
                draw_text(
                    &text,
                    screen_width() * 0.5 - 210.0,
                    screen_height() * 0.5,
                    25.0,
                    RED,
                );
            }
        }
        if demo {
            draw_text("DEMO", screen_width() - 95.0, 50.0, 22.0, ORANGE);
        }
        next_frame().await;
    }
    if let Some(sounds) = &mut sounds {
        sounds.stop();
    }
}
