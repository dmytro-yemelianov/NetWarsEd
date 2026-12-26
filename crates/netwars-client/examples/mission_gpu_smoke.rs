//! Controlled GPU snapshots through the interactive mission's actual renderer.
#[allow(dead_code)]
#[path = "../tests/support/mission_trace.rs"]
mod mission_trace;
#[allow(dead_code)]
#[path = "../../netwars-spatial/tests/support/missile_wire.rs"]
mod wire;
use macroquad::prelude::*;
use netwars_client::{
    audio::MissionSounds,
    classic_menu::ClassicMenu,
    classic_models::{local_models, ClassicModels},
    draw::{classic_bitmap_pixels, RenderBuffer, Viewport},
    postgame::{PostGame, PostGameAction, PostGameScreen},
    spatial::{BattleStatus, FlightScene, SpeakerCue, DISPLAY_STEP},
    spatial_gui::draw_scene_buffer,
};
use netwars_spatial::Input;
use std::path::Path;

fn config() -> Conf {
    Conf {
        window_title: "NetWars mission GPU verification".to_owned(),
        window_width: 640,
        window_height: 350,
        high_dpi: false,
        ..Default::default()
    }
}

fn assert_bitmap_label(image: &Image, models: &ClassicModels, x: usize, y: usize, text: &str) {
    let width = text.len() * 8;
    let mut expected = vec![false; width * 8];
    for (px, py) in classic_bitmap_pixels(models.bitmap_font(), text.as_bytes()) {
        expected[py as usize * width + px as usize] = true;
    }
    for row in 0..8 {
        for col in 0..width {
            let pixel =
                image.get_image_data()[(image.height() - 1 - (y + row)) * image.width() + x + col];
            let want = if expected[row * width + col] {
                [255, 85, 85]
            } else {
                [0, 0, 0]
            };
            assert_eq!(&pixel[..3], &want, "{text:?} at ({col}, {row})");
        }
    }
}

fn assert_region(image: &Image, x: usize, y: usize, width: usize, height: usize, min: usize) {
    let pixels = image.get_image_data();
    let count = (y..y + height)
        .flat_map(|row| {
            (x..x + width).map(move |col| pixels[(image.height() - 1 - row) * image.width() + col])
        })
        .filter(|p| p[0] != 0 || p[1] != 0 || p[2] != 0)
        .count();
    assert!(
        count >= min,
        "region ({x}, {y}) has only {count} colored pixels"
    );
}

async fn capture(scene: &FlightScene, name: &str, kind: &str, output: &Path) -> usize {
    let mut buffer = RenderBuffer::new();
    let vp = Viewport::new(screen_width(), screen_height());
    match kind {
        "intro" => scene.render_stage_intro(&vp, &mut buffer),
        "final" => scene.render_completed_mission_frame(&vp, &mut buffer),
        _ => scene.render(&vp, &mut buffer),
    }
    clear_background(BLACK);
    // A panic inside the macOS drawing callback would show a crash report.
    let Some(models) = local_models() else {
        eprintln!("verified DOS image required for GPU verification");
        std::process::exit(1);
    };
    draw_scene_buffer(&buffer, Some(&models));
    let image = get_screen_data();
    assert_eq!(
        (image.width(), image.height()),
        (640, 350),
        "GPU comparison requires the requested logical resolution"
    );
    let colored = image
        .get_image_data()
        .iter()
        .filter(|p| p[0] != 0 || p[1] != 0 || p[2] != 0)
        .count();
    assert!(colored > 100, "{name} has only {colored} visible pixels");
    match name {
        "intro" => {
            assert_bitmap_label(&image, &models, 288, 25, "Level 1");
            assert_region(&image, 160, 65, 40, 220, 60);
        }
        "mission-start" => {
            assert_bitmap_label(&image, &models, 480, 15, "SCORE:      0");
            assert_region(&image, 470, 250, 165, 80, 100);
            assert_region(&image, 210, 90, 220, 160, 1000);
        }
        "battle" | "maneuver" => assert_region(&image, 470, 250, 165, 80, 100),
        "interstage" => {
            let score = format!("SCORE: {:6}", scene.score);
            assert_bitmap_label(&image, &models, 480, 15, &score);
            assert_bitmap_label(&image, &models, 248, 111, "Level 1 Completed");
            assert_bitmap_label(&image, &models, 264, 223, "Bonus 4 x 1000");
            assert_region(&image, 150, 140, 220, 65, 500);
        }
        "defeat" => {
            assert_bitmap_label(&image, &models, 280, 175, "Game Over");
            assert_bitmap_label(&image, &models, 232, 207, "Press ENTER to restart");
        }
        _ => {}
    }
    image.export_png(output.join(format!("{name}.png")).to_str().unwrap());
    println!(
        "{name}: {}x{}, {colored} colored pixels, {} commands",
        image.width(),
        image.height(),
        buffer.commands.len()
    );
    next_frame().await;
    colored
}

async fn capture_postgame(scene: &FlightScene, post: &PostGame, name: &str, output: &Path) {
    let mut buffer = RenderBuffer::new();
    scene.render_postgame(
        post,
        &Viewport::new(screen_width(), screen_height()),
        &mut buffer,
    );
    if matches!(post.screen, PostGameScreen::Title | PostGameScreen::Scores) {
        scene.render_classic_menu(
            &ClassicMenu::default(),
            &Viewport::new(screen_width(), screen_height()),
            &mut buffer,
        );
    }
    clear_background(BLACK);
    // A panic inside the macOS drawing callback would show a crash report.
    let Some(models) = local_models() else {
        eprintln!("verified DOS image required");
        std::process::exit(1);
    };
    draw_scene_buffer(&buffer, Some(&models));
    let image = get_screen_data();
    assert_eq!((image.width(), image.height()), (640, 350));
    match name {
        "title" => {
            assert_bitmap_label(&image, &models, 272, 25, "PROTECT PODS");
            assert_region(&image, 200, 40, 240, 45, 100);
        }
        "initials" => assert_bitmap_label(&image, &models, 256, 111, "Congratulations!"),
        "score-table" | "highscore-table" => {
            assert_bitmap_label(&image, &models, 256, 39, "High Score Table")
        }
        "level-select" => {
            assert_bitmap_label(&image, &models, 248, 39, "Select Start Level");
            assert_region(&image, 200, 140, 240, 75, 200);
        }
        _ => unreachable!(),
    }
    image.export_png(output.join(format!("{name}.png")).to_str().unwrap());
    println!("{name}: {} commands", buffer.commands.len());
    next_frame().await;
}

#[macroquad::main(config)]
async fn main() {
    let output = std::env::args().nth(1).expect("output directory required");
    let output = Path::new(&output);
    std::fs::create_dir_all(output).unwrap();
    // Load real backend buffers while muted so verification never emits sound.
    let mut sounds = MissionSounds::load().await.expect("mission audio load");
    sounds.set_muted(true);
    sounds.play(SpeakerCue::Explosion);
    sounds.advance(DISPLAY_STEP * 0.4);
    sounds.play(SpeakerCue::Shot);
    sounds.advance(DISPLAY_STEP * 1.2);
    sounds.stop();
    println!("mission audio buffers loaded and clock exercised while muted");
    let mut scene = mission_trace::scene("complete");
    let mut opening = PostGame::opening();
    opening.selector_frame();
    capture_postgame(&scene, &opening, "title", output).await;
    opening.advance_menu(DISPLAY_STEP * 201.0);
    assert_eq!(
        opening.screen,
        netwars_client::postgame::PostGameScreen::Scores
    );
    opening.key(13);
    opening.selector_frame();
    assert_eq!(opening.key(13), PostGameAction::StartLevel(0));
    capture(&scene, "intro", "intro", output).await;
    for tick in 1..=648 {
        mission_trace::step(&mut scene, "complete", tick);
        if tick == 1 {
            capture(&scene, "mission-start", "mission", output).await;
        }
        if tick == 64 {
            capture(&scene, "first-spawn", "mission", output).await;
        }
        if tick == 300 {
            capture(&scene, "battle", "mission", output).await;
        }
    }
    assert_eq!(scene.battle_status(), BattleStatus::Victory);
    capture(&scene, "victory-frame", "final", output).await;
    scene.interstage_frame();
    capture(&scene, "interstage", "mission", output).await;
    assert!(scene.continue_mission());
    assert_eq!(scene.stage, 1);
    scene.stage_intro_frame();
    capture(&scene, "next-intro", "intro", output).await;
    let mut maneuver = mission_trace::scene("maneuver");
    for tick in 1..=130 {
        mission_trace::step(&mut maneuver, "maneuver", tick);
    }
    capture(&maneuver, "maneuver", "mission", output).await;
    let mut loss = mission_trace::scene("loss");
    let mut ticks = 0;
    while loss.battle_status() == BattleStatus::Playing && ticks < 4000 {
        ticks += 1;
        mission_trace::step(&mut loss, "loss", ticks);
    }
    assert_eq!(loss.battle_status(), BattleStatus::Defeat);
    capture(&loss, "defeat", "mission", output).await;
    loss.acknowledge_death();
    loss.tick(Input::default());
    assert!(loss.game_over);
    let mut post = PostGame::new(loss.high_score_slot);
    capture_postgame(&loss, &post, "score-table", output).await;
    post.key(13);
    post.selector_frame();
    capture_postgame(&loss, &post, "level-select", output).await;
    assert_eq!(post.key(13), PostGameAction::StartLevel(0));
    loss.restart_at_level(post.level);
    assert_eq!(loss.stage, 0);
    let mut high = FlightScene::mission();
    high.shields = 0;
    high.score = 1001;
    high.death_countdown = Some(0);
    high.tick(Input::default());
    let mut post = PostGame::new(high.high_score_slot);
    for c in b"ABC" {
        post.key(i16::from(*c));
    }
    capture_postgame(&high, &post, "initials", output).await;
    if let PostGameAction::InitialsCommitted { slot, name } = post.key(13) {
        assert!(high.commit_high_score(slot, name));
    } else {
        panic!("initials not committed");
    }
    capture_postgame(&high, &post, "highscore-table", output).await;
    println!(
        "victory_tick=648, next_stage={}, loss_prompt_tick={ticks}",
        scene.stage
    );
}
