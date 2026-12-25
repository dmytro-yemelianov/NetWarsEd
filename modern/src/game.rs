use crate::{
    clock60::FixedClock60,
    flight60::Flight60,
    input::Input,
    mission60::Mission60,
    practice60::Practice60,
    touch::{MissileState, TouchScreen},
    view::ViewRect,
};
use netwars_client::{
    classic_menu::ClassicMenu,
    draw::{Color, Point2D, RenderBuffer, Viewport},
    mission_flow::{self, FlowInput, FlowResult},
    postgame::{PostGame, PostGameScreen},
    postgame_controls::{self, AppliedAction, PostGameInput},
    scores::{default_score_path, ScoreBoard, ScoreStore},
    spatial::{
        BattleStatus, BiosPhase, FlightScene, SpeakerCue, ViewRays, VisualFrame, WeaponControls,
    },
    spatial_controls::{ControlFrame, SteeringMode},
};
use winit::keyboard::KeyCode;

mod active;
mod animation;
mod postgame;
mod practice;
mod session;
use animation::Animation;
use session::{PracticeSession, Session};

pub struct Game {
    pub scene: FlightScene,
    pub postgame: Option<PostGame>,
    pub intro: bool,
    menu: ClassicMenu,
    menu_screen: PostGameScreen,
    weapons: WeaponControls,
    steering: SteeringMode,
    clock: BiosPhase,
    score_store: Option<ScoreStore>,
    muted: bool,
    volume: u32,
    banner: Option<(String, f64)>,
    paused: bool,
    help: bool,
    pub quit: bool,
    pub cue: Option<SpeakerCue>,
    /// View for the backdrop behind the current frame, if it has one.
    pub sky: Option<ViewRays>,
    pub showcase: bool,
    pub showcase_kind: crate::ship_models::ShipKind,
    pub showcase_seed: u32,
    pub elapsed_time: f64,
    buffer: RenderBuffer,
    overlay: RenderBuffer,
    previous_visual: Option<VisualFrame>,
    session: Session,
    animation: Animation,
    touch: bool,
    /// Whether the picture fills the window instead of keeping the DOS shape.
    wide: bool,
    /// How far the instruments move outwards in a wide view.
    spread: f32,
    missile: MissileState,
}

/// The practice scene without its full-size status text; `hud60` draws that here.
fn practice_scene() -> FlightScene {
    let mut scene = FlightScene::practice();
    scene.set_compact_text(true);
    scene
}

/// Distance in world units, the scale of the radar range.
fn target_distance(from: netwars_spatial::Vec3, to: netwars_spatial::Vec3) -> f64 {
    let axis = |a: i64, b: i64| netwars_client::spatial::units(a.wrapping_sub(b));
    let flat = axis(to.x, from.x).hypot(axis(to.y, from.y));
    flat.hypot(axis(to.z, from.z))
}

impl Game {
    pub fn new(persist_scores: bool) -> Self {
        let mut game = Self::new_legacy18(persist_scores);
        game.session = Session::Mission(Box::default());
        game.scene.set_smooth_geometry(true);
        game.wide = true;
        game
    }

    pub fn set_smooth_geometry(&mut self, enabled: bool) {
        self.scene.set_smooth_geometry(enabled);
        self.wide = enabled;
    }

    /// Independent compatibility path used for DOS verification.
    pub fn new_legacy18(persist_scores: bool) -> Self {
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs() as i64);
        let mut scene = FlightScene::mission_with_timestamp(seconds);
        let score_store = if persist_scores {
            let path = std::env::var_os("NETWARS_MODERN_SCORE_FILE")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| default_score_path().with_file_name("modern-scores.dat"));
            match ScoreStore::open(path) {
                Ok((store, saved)) => {
                    if let Some(saved) = saved {
                        scene.high_scores = saved.scores;
                        scene.high_score_names = saved.names;
                    }
                    Some(store)
                }
                Err(error) => {
                    eprintln!("Modern score file unavailable: {error}");
                    None
                }
            }
        } else {
            None
        };
        Self {
            scene,
            postgame: Some(PostGame::opening()),
            intro: false,
            menu: ClassicMenu::default(),
            menu_screen: PostGameScreen::Title,
            weapons: WeaponControls::default(),
            steering: SteeringMode::Keyboard,
            clock: BiosPhase::default(),
            score_store,
            muted: false,
            volume: 100,
            banner: None,
            paused: false,
            help: false,
            quit: false,
            cue: None,
            sky: None,
            showcase: false,
            showcase_kind: crate::ship_models::ShipKind::Fighter,
            showcase_seed: 0x42,
            elapsed_time: 0.0,
            buffer: RenderBuffer::new(),
            overlay: RenderBuffer::new(),
            previous_visual: None,
            session: Session::Legacy,
            animation: Animation::default(),
            touch: false,
            wide: false,
            spread: 0.0,
            missile: MissileState::default(),
        }
    }

    /// Interactive 60 Hz practice flight range.
    pub fn new_practice60() -> Self {
        let mut game = Self::new_legacy18(false);
        game.scene = practice_scene();
        let world = Practice60::from_targets(game.scene.targets);
        game.session = Session::Practice(Box::new(PracticeSession {
            world,
            clock: FixedClock60::default(),
            ticks: 0,
        }));
        game.postgame = None;
        game.wide = true;
        game
    }

    pub fn new_mission60(persist_scores: bool) -> Self {
        Self::new(persist_scores)
    }

    pub fn mission60_state(&self) -> Option<&Mission60> {
        self.session
            .mission()
            .and_then(|session| session.world.as_ref())
    }

    pub fn is_wide(&self) -> bool {
        self.wide
    }

    pub fn needs_text(&self) -> bool {
        self.postgame
            .as_ref()
            .is_some_and(|post| post.screen == PostGameScreen::Initials)
    }

    pub fn should_hide_cursor(&self) -> bool {
        self.steering != SteeringMode::Keyboard
            && self.postgame.is_none()
            && !self.intro
            && !self.paused
            && self.scene.is_simulating()
    }

    pub fn audio_paused(&self) -> bool {
        self.paused || self.postgame.is_some() || self.scene.game_over
    }

    pub fn audio_muted(&self) -> bool {
        self.muted
    }

    pub fn audio_volume(&self) -> u32 {
        self.volume
    }

    pub fn set_audio_volume(&mut self, volume: u32) {
        self.volume = volume.min(100);
    }

    pub fn set_banner(&mut self, text: impl Into<String>) {
        self.banner = Some((text.into(), 1.8));
    }

    pub fn banner(&self) -> Option<&str> {
        self.banner.as_ref().map(|(s, _)| s.as_str())
    }

    pub(crate) fn update_banner(&mut self, dt: f64) {
        if let Some((_, remaining)) = &mut self.banner {
            *remaining -= dt;
            if *remaining <= 0.0 {
                self.banner = None;
            }
        }
    }

    /// What a touch means for the frame that was just shown.
    pub fn touch_screen(&self) -> TouchScreen {
        if let Some(post) = &self.postgame {
            match post.screen {
                PostGameScreen::Initials => TouchScreen::Initials,
                PostGameScreen::Title | PostGameScreen::Scores => TouchScreen::Title,
                PostGameScreen::SelectLevel => TouchScreen::Tap,
            }
        } else if self.scene.game_over || self.intro {
            TouchScreen::Tap
        } else if self.paused {
            TouchScreen::Paused
        } else if self.scene.battle_status() == BattleStatus::Playing {
            TouchScreen::Playing
        } else {
            TouchScreen::Tap
        }
    }

    /// Pause a running mission, for example when the app leaves the screen.
    pub fn pause(&mut self) {
        if self.touch_screen() == TouchScreen::Playing {
            self.paused = true;
            self.session.reset_mission_clock();
            self.animation.reset_clock();
        }
    }

    /// The stick drives the original mouse steering.
    fn start_touch(&mut self) {
        self.steering = SteeringMode::Mouse;
        self.menu.mouse_enabled = true;
        self.menu.mouse_reversed = false;
        self.menu.selected[1] = [false, true, false];
    }

    pub fn frame(&mut self, dt: f64, input: &Input, window: (f32, f32)) -> &RenderBuffer {
        if input.touch.is_active() && !self.touch {
            self.start_touch();
        }
        self.touch = input.touch.is_active();
        // The touch controls take the sides, so there the instruments stay together.
        self.spread = if self.wide && !self.touch {
            ViewRect::margins(window.0, window.1).0
        } else {
            0.0
        };
        self.scene.set_instrument_spread(self.spread);
        self.scene_frame(dt, input, window);
        self.overlay.clear();
        if self.touch {
            let screen = input.touch.screen(self.touch_screen());
            crate::touch::reword_hints(&mut self.buffer);
            crate::touch::render(&mut self.overlay, &input.touch, screen, self.missile);
            if screen == TouchScreen::Title {
                crate::touch::render_menu(&mut self.overlay, &input.touch, &self.menu);
            }
        }
        &self.buffer
    }

    /// Touch controls of the last frame, to draw on top of it.
    pub fn overlay(&self) -> &RenderBuffer {
        &self.overlay
    }

    fn scene_frame(&mut self, dt: f64, input: &Input, window: (f32, f32)) -> &RenderBuffer {
        let dt = if dt.is_finite() && dt >= 0.0 { dt } else { 0.0 };
        self.elapsed_time += dt;
        self.sky = None;
        if self.session.is_practice() {
            return self.practice60_frame(dt, input, window);
        }
        let _ = self.clock.advance(dt);
        let animation_steps = if self.session.is_mission() && !self.paused {
            self.animation.advance(dt)
        } else {
            0
        };
        let viewport = Viewport::new(
            crate::properties::LOGICAL_WIDTH,
            crate::properties::LOGICAL_HEIGHT,
        );
        self.buffer.clear();
        self.cue = None;
        let view = ViewRect::fit(window.0, window.1);
        // Beside the view, thumbs may start the game but not choose a level or
        // skip a result while they still press the fire button.
        let anywhere = self.touch && (self.intro || self.touch_screen() == TouchScreen::Title);
        let click = input.click() && (anywhere || view.contains(input.cursor));
        if self.scene.game_over || self.postgame.is_some() {
            return self.postgame_frame(dt, input, &view, &viewport, click, animation_steps);
        }
        self.active_frame(dt, input, window, &viewport, click, animation_steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mission_trace;
    use winit::event::{ElementState, MouseButton};

    fn key(input: &mut Input, code: KeyCode, pressed: bool) {
        input.key(
            code,
            if pressed {
                ElementState::Pressed
            } else {
                ElementState::Released
            },
            false,
            None,
            false,
        );
    }
    fn draw(game: &mut Game, input: &mut Input) {
        game.frame(netwars_client::spatial::DISPLAY_STEP, input, (640.0, 350.0));
        input.end_frame();
    }

    #[test]
    fn experimental_practice_runs_real_sixty_hz_updates() {
        let mut game = Game::new_practice60();
        let mut input = Input::default();
        input.cursor = (320.0, 175.0);
        key(&mut input, KeyCode::ShiftLeft, true);
        for _ in 0..120 {
            game.frame(0.008_333_334, &input, (640.0, 350.0));
            input.end_frame();
        }
        assert_eq!(game.scene.ticks, 60);
        assert!(game.scene.state.pos.z > 0);
        key(&mut input, KeyCode::Escape, true);
        game.frame(1.0 / 60.0, &input, (640.0, 350.0));
        input.end_frame();
        for _ in 0..120 {
            game.frame(1.0 / 120.0, &input, (640.0, 350.0));
        }
        assert_eq!(game.scene.ticks, 60, "paused simulation must not advance");
    }

    #[test]
    fn experimental_practice_accepts_mouse_weapon_edges() {
        let mut game = Game::new_practice60();
        let session = game.session.practice_mut().unwrap();
        session.world.targets = [netwars_spatial::Target::default(); 8];
        session.world.targets[0] = netwars_spatial::Target {
            pos: netwars_spatial::Vec3 {
                z: 100_000 * 65_536,
                ..Default::default()
            },
            active: 1,
            hp: 16,
            ..Default::default()
        };
        let mut input = Input::default();
        input.cursor = (320.0, 175.0);
        input.mouse(MouseButton::Left, ElementState::Pressed);
        input.mouse(MouseButton::Right, ElementState::Pressed);
        game.frame(1.0 / 60.0, &input, (640.0, 350.0));
        let world = &game.session.practice().unwrap().world;
        assert_eq!(world.active_bullets(), 1);
        assert_eq!(world.missile_ammo, 15);
        assert_eq!(game.scene.ticks, 1);
    }

    #[test]
    fn experimental_practice_supports_mouse_and_reversed_mouse_steering() {
        let mut game = Game::new_practice60();
        let mut input = Input::default();
        input.cursor = (320.0, 300.0);
        key(&mut input, KeyCode::F3, true);
        game.frame(1.0 / 60.0, &input, (640.0, 350.0));
        assert!(game.scene.state.pitch_rate > 0);
        key(&mut input, KeyCode::F3, false);
        input.end_frame();
        key(&mut input, KeyCode::F3, true);
        game.frame(1.0 / 60.0, &input, (640.0, 350.0));
        assert!(game.scene.state.pitch_rate < 0);
    }

    fn start_mission60(game: &mut Game, input: &mut Input) {
        for _ in 0..3 {
            key(input, KeyCode::Enter, true);
            draw(game, input);
            key(input, KeyCode::Enter, false);
            if game.scene.ticks > 0 {
                break;
            }
            if !game.intro {
                draw(game, input);
            }
        }
        assert_eq!(game.scene.ticks, 1);
        assert!(game.session.mission().unwrap().world.is_some());
    }

    #[test]
    fn interactive_mission_uses_sixty_hz_and_keeps_menu_flow() {
        let mut game = Game::new_mission60(false);
        let mut input = Input::default();
        input.cursor = (320.0, 175.0);
        start_mission60(&mut game, &mut input);
        key(&mut input, KeyCode::ShiftLeft, true);
        for _ in 0..120 {
            game.frame(0.008_333_334, &input, (640.0, 350.0));
            input.end_frame();
        }
        assert_eq!(game.scene.ticks, 61);
        assert_ne!(game.scene.state.pos, netwars_spatial::Vec3::default());
        assert!(game.postgame.is_none());
    }

    #[test]
    fn text_is_clear_on_flight_screens() {
        let check = |game: &Game, screen: &str| {
            // Practice target labels follow their targets, even off screen.
            let mut hud = game.buffer.clone();
            hud.commands.retain(|command| {
                !matches!(command, netwars_client::draw::DrawCommand::Text { text, .. }
                    if text.starts_with('T') && text.contains(" / "))
            });
            let margin = ViewRect::margins(640.0, 350.0).0;
            crate::hud60::tests::assert_wide_text_is_clear(&hud, margin, screen);
        };
        let mut input = Input::default();
        input.cursor = (320.0, 175.0);
        let mut mission = Game::new_mission60(false);
        start_mission60(&mut mission, &mut input);
        for _ in 0..600 {
            mission.frame(1.0 / 60.0, &input, (640.0, 350.0));
            check(&mission, "mission");
        }
        let mut practice = Game::new_practice60();
        for (game, name) in [(&mut mission, "mission"), (&mut practice, "practice")] {
            key(&mut input, KeyCode::BracketLeft, true);
            draw(game, &mut input);
            key(&mut input, KeyCode::BracketLeft, false);
            check(game, name);
            key(&mut input, KeyCode::Escape, true);
            draw(game, &mut input);
            key(&mut input, KeyCode::Escape, false);
            check(game, "pause");
            assert!(game.buffer.commands.iter().any(|command| matches!(
                command,
                netwars_client::draw::DrawCommand::Text { text, .. } if text == "PAUSED"
            )));
        }
    }

    #[test]
    fn instruments_move_to_the_edges_unless_touch_controls_are_there() {
        let score_x = |touch: bool, window: (f32, f32)| {
            let mut input = Input::default();
            let mut game = Game::new_mission60(false);
            start_mission60(&mut game, &mut input);
            input.touch.set_active(touch);
            game.frame(1.0 / 60.0, &input, window);
            game.buffer
                .commands
                .iter()
                .find_map(|command| match command {
                    netwars_client::draw::DrawCommand::Text { text, pos, .. }
                        if text.starts_with("SCORE") =>
                    {
                        Some(pos.x)
                    }
                    _ => None,
                })
                .unwrap()
        };
        let classic = score_x(false, (800.0, 600.0));
        let window = (874.0, 402.0);
        let margin = ViewRect::margins(window.0, window.1).0;
        assert!(margin > 100.0);
        assert!((score_x(false, window) - classic - margin).abs() < 0.01);
        assert_eq!(score_x(true, window), classic);
    }

    #[test]
    fn target_distance_is_in_world_units() {
        let at = |x: i64, y: i64, z: i64| netwars_spatial::Vec3 {
            x: x * 65_536,
            y: y * 65_536,
            z: z * 65_536,
        };
        assert_eq!(target_distance(at(1, 0, 0), at(301, 400, 1200)), 1300.0);
    }

    #[test]
    fn sky_appears_in_flight_and_turns_with_the_view() {
        let mut game = Game::new_mission60(false);
        let mut input = Input::default();
        input.cursor = (320.0, 175.0);
        draw(&mut game, &mut input);
        assert!(game.sky.is_none(), "the title screen has no sky");
        start_mission60(&mut game, &mut input);
        let start = game.sky.expect("sky in flight");
        key(&mut input, KeyCode::ArrowUp, true);
        for _ in 0..60 {
            game.frame(1.0 / 60.0, &input, (640.0, 350.0));
            input.end_frame();
        }
        assert_ne!(game.sky.unwrap().center, start.center);
    }

    #[test]
    fn mission_simulation_is_independent_of_render_frame_rate() {
        let run = |frames: usize, dt: f64| {
            let mut game = Game::new(false);
            let mut input = Input::default();
            input.cursor = (320.0, 175.0);
            start_mission60(&mut game, &mut input);
            key(&mut input, KeyCode::ShiftLeft, true);
            key(&mut input, KeyCode::ArrowUp, true);
            for _ in 0..frames {
                game.frame(dt, &input, (640.0, 350.0));
                input.end_frame();
            }
            (game.scene.ticks, game.scene.state)
        };
        let slow = run(30, 0.033_333_334);
        let fast = run(120, 0.008_333_334);
        assert_eq!(slow.0, 61);
        assert_eq!(fast.0, 61);
        assert_eq!(slow.1, fast.1);
    }

    #[test]
    fn title_intro_and_interstage_rotation_follow_elapsed_time() {
        let animate = |frames: usize, dt: f64| {
            let mut game = Game::new(false);
            let mut input = Input::default();
            for _ in 0..frames {
                game.frame(dt, &input, (640.0, 350.0));
            }
            let title = game.postgame.as_ref().unwrap().selector_bases();

            key(&mut input, KeyCode::Enter, true);
            game.frame(0.0, &input, (640.0, 350.0));
            input.end_frame();
            key(&mut input, KeyCode::Enter, false);
            key(&mut input, KeyCode::Enter, true);
            game.frame(0.0, &input, (640.0, 350.0));
            input.end_frame();
            key(&mut input, KeyCode::Enter, false);
            assert!(game.intro);
            for _ in 0..frames {
                game.frame(dt, &input, (640.0, 350.0));
            }
            let intro = game.scene.intro_bases();

            game.intro = false;
            let mut mission = Mission60::new(0);
            mission.spawn.mission.remaining = 0;
            game.scene.present_mission_snapshot(mission.presentation());
            game.session.mission_mut().unwrap().world = Some(mission);
            for _ in 0..frames {
                game.frame(dt, &input, (640.0, 350.0));
            }
            (title, intro, game.scene.interstage_basis())
        };
        let slow = animate(30, 0.033_333_334);
        let fast = animate(120, 0.008_333_334);
        assert_eq!(slow, fast);
        assert_ne!(slow.0 .0, netwars_spatial::Basis::default());
        assert_ne!(slow.1 .0, netwars_spatial::Basis::default());
        assert_ne!(slow.2, netwars_spatial::Basis::default());

        // One second should remain close to the original 18 BIOS-timed turns,
        // not merely produce the same (possibly excessive) speed at both FPS.
        let mut original = netwars_spatial::Basis::default();
        for _ in 0..18 {
            original = netwars_spatial::step_interstage_model(original);
        }
        let axis_alignment = |a: netwars_spatial::Axis3, b: netwars_spatial::Axis3| {
            let a = [f64::from(a.x), f64::from(a.y), f64::from(a.z)];
            let b = [f64::from(b.x), f64::from(b.y), f64::from(b.z)];
            let dot = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum::<f64>();
            let length = |v: [f64; 3]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
            dot / (length(a) * length(b))
        };
        assert!(axis_alignment(slow.0 .0.forward, original.forward) > 0.99);
        assert!(axis_alignment(slow.0 .0.right, original.right) > 0.99);
    }

    #[test]
    fn interactive_mission_death_reaches_postgame() {
        let mut game = Game::new_mission60(false);
        let mut input = Input::default();
        input.cursor = (320.0, 175.0);
        start_mission60(&mut game, &mut input);
        let mission = game.session.mission_mut().unwrap().world.as_mut().unwrap();
        mission.combat.shields = 0;
        game.scene.present_mission_snapshot(mission.presentation());
        for _ in 0..220 {
            game.frame(1.0 / 60.0, &input, (640.0, 350.0));
            input.end_frame();
        }
        assert_eq!(game.scene.battle_status(), BattleStatus::Defeat);
        key(&mut input, KeyCode::Enter, true);
        game.frame(1.0 / 60.0, &input, (640.0, 350.0));
        input.end_frame();
        key(&mut input, KeyCode::Enter, false);
        for _ in 0..10 {
            game.frame(1.0 / 60.0, &input, (640.0, 350.0));
            input.end_frame();
        }
        assert!(game.scene.game_over);
        assert!(game.postgame.is_some());
    }

    #[test]
    fn interactive_mission_records_a_qualifying_high_score() {
        let mut game = Game::new_mission60(false);
        let mut input = Input::default();
        input.cursor = (320.0, 175.0);
        start_mission60(&mut game, &mut input);
        let mission = game.session.mission_mut().unwrap().world.as_mut().unwrap();
        mission.score = 1001;
        mission.combat.shields = 0;
        game.scene.present_mission_snapshot(mission.presentation());
        for _ in 0..220 {
            game.frame(1.0 / 60.0, &input, (640.0, 350.0));
            input.end_frame();
        }
        assert!(game.scene.game_over);
        assert!(game.scene.new_high_score);
        assert_eq!(game.scene.high_score_slot, Some(0));
        assert_eq!(game.scene.high_scores[0], 1001);
        assert!(game.postgame.is_some());
    }

    fn check_dos_observation(game: &Game, tick: usize) -> usize {
        let prefix = format!("complete {tick}\t");
        let fixture =
            include_str!("../../crates/netwars-client/tests/fixtures/dos-mission-trace-v206.txt");
        let Some(fields) = fixture.lines().find_map(|line| line.strip_prefix(&prefix)) else {
            return 0;
        };
        let snapshot = mission_trace::snapshot(&game.scene);
        let mut count = 0;
        for field in fields.split_whitespace() {
            let (index, value) = field.split_once(':').unwrap();
            let index: usize = index.parse().unwrap();
            assert_eq!(
                snapshot[index],
                value.parse::<i64>().unwrap(),
                "tick {tick}, field {index}"
            );
            count += 1;
        }
        count
    }

    #[test]
    fn modern_menu_and_recorded_mission_reach_original_victory() {
        let mut game = Game::new_legacy18(false);
        game.scene = FlightScene::mission();
        let mut input = Input::default();
        input.cursor = (320.0, 175.0);
        for _ in 0..3 {
            key(&mut input, KeyCode::Enter, true);
            draw(&mut game, &mut input);
            key(&mut input, KeyCode::Enter, false);
            if game.intro {
                continue;
            }
            if game.scene.ticks == 1 {
                break;
            }
            draw(&mut game, &mut input);
        }
        assert_eq!(game.scene.ticks, 1);
        let mut compared = check_dos_observation(&game, 1);
        let mut old = [false; 8];
        let keys = [
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
            KeyCode::ShiftLeft,
            KeyCode::ControlLeft,
        ];
        for tick in 2..=648 {
            let desired = mission_trace::recorded_control(tick);
            let bits = [
                desired.flight.pitch_up,
                desired.flight.pitch_down,
                desired.flight.yaw_left,
                desired.flight.yaw_right,
                desired.flight.accelerate,
                desired.flight.decelerate,
                desired.flight.fire,
                desired.missile,
            ];
            for i in 0..6 {
                if bits[i] != old[i] {
                    key(&mut input, keys[i], bits[i]);
                }
            }
            for (i, button) in [(6, MouseButton::Left), (7, MouseButton::Right)] {
                if bits[i] != old[i] {
                    input.mouse(
                        button,
                        if bits[i] {
                            ElementState::Pressed
                        } else {
                            ElementState::Released
                        },
                    );
                }
            }
            old = bits;
            draw(&mut game, &mut input);
            compared += check_dos_observation(&game, tick);
        }
        assert!(compared > 1000);
        assert_eq!(game.scene.battle_status(), BattleStatus::Victory);
        assert_eq!(
            (
                game.scene.score,
                game.scene.stage_bonus,
                game.scene.linked_remaining
            ),
            (4800, 4000, 4)
        );
        key(&mut input, KeyCode::Enter, true);
        draw(&mut game, &mut input);
        assert_eq!(game.scene.stage, 1);
        assert!(game.intro);
    }

    #[test]
    fn letterbox_clicks_do_not_activate_the_game_and_content_clicks_do() {
        let mut game = Game::new_legacy18(false);
        let mut input = Input::default();
        input.cursor = (400.0, 20.0);
        input.mouse(MouseButton::Left, ElementState::Pressed);
        game.frame(0.0, &input, (800.0, 600.0));
        assert_eq!(
            game.postgame.as_ref().unwrap().screen,
            PostGameScreen::Title
        );
        input.mouse(MouseButton::Left, ElementState::Released);
        input.end_frame();
        input.cursor = (400.0, 300.0);
        input.mouse(MouseButton::Left, ElementState::Pressed);
        game.frame(0.0, &input, (800.0, 600.0));
        assert_eq!(
            game.postgame.as_ref().unwrap().screen,
            PostGameScreen::SelectLevel
        );
    }

    #[test]
    fn title_help_toggle_is_visible() {
        let mut game = Game::new_legacy18(false);
        let mut input = Input::default();
        key(&mut input, KeyCode::F1, true);
        let commands = &game.frame(0.0, &input, (640.0, 350.0)).commands;
        assert!(
            commands.iter().any(|command| matches!(command,
            netwars_client::draw::DrawCommand::Text { text, .. } if text.contains("F3: STEERING")))
        );
    }

    #[test]
    fn delayed_frame_drops_old_updates_but_retains_timer_phase() {
        let mut game = Game::new_legacy18(false);
        game.scene = FlightScene::mission();
        game.postgame = None;
        let input = Input::default();
        game.frame(
            netwars_client::spatial::DISPLAY_STEP * 6.5,
            &input,
            (640.0, 350.0),
        );
        assert_eq!(game.scene.ticks, 1);
        assert!((game.scene.visual_fraction() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn rendering_moves_between_dos_ticks_without_mutating_the_simulation() {
        let mut game = Game::new_legacy18(false);
        game.scene = FlightScene::mission();
        game.postgame = None;
        let mut input = Input::default();
        key(&mut input, KeyCode::ArrowRight, true);
        key(&mut input, KeyCode::ShiftLeft, true);
        let dt = netwars_client::spatial::DISPLAY_STEP / 6.0;
        for _ in 0..200 {
            game.frame(dt, &input, (640.0, 350.0));
            input.end_frame();
            if game.scene.ticks >= 12 && game.scene.visual_fraction() < 1e-8 {
                break;
            }
        }
        assert!(game.scene.ticks >= 12);
        let tick = game.scene.ticks;
        let state = game.scene.state;
        let visual_state = game.scene.visual_frame();
        let mut previous = game.buffer.commands.clone();
        let mut changed = 0;
        for _ in 0..5 {
            let commands = game.frame(dt, &input, (640.0, 350.0)).commands.clone();
            input.end_frame();
            assert_eq!(
                game.scene.ticks, tick,
                "rendering must not add simulation updates"
            );
            assert_eq!(
                game.scene.state, state,
                "interpolation must not alter physics"
            );
            assert_eq!(
                game.scene.visual_frame(),
                visual_state,
                "rendering must not mutate the stored visual state"
            );
            changed += usize::from(commands != previous);
            previous = commands;
        }
        assert!(
            changed >= 2,
            "successive displayed frames should show movement"
        );
    }

    #[test]
    fn cursor_visibility_tracks_steering_mode_and_game_state() {
        let mut game = Game::new(false);
        // Initially in title menu with keyboard steering: cursor not hidden.
        assert!(!game.should_hide_cursor());

        // Switch to mouse steering in menu: still in postgame, cursor not hidden.
        game.steering = SteeringMode::Mouse;
        assert!(!game.should_hide_cursor());

        // Start active simulation: cursor should now be hidden for mouse steering.
        game.postgame = None;
        game.intro = false;
        assert!(game.should_hide_cursor());

        // If paused, cursor should become visible.
        game.paused = true;
        assert!(!game.should_hide_cursor());
        game.paused = false;
        assert!(game.should_hide_cursor());

        // If switched back to keyboard, cursor should become visible.
        game.steering = SteeringMode::Keyboard;
        assert!(!game.should_hide_cursor());
    }

    #[test]
    fn volume_stepping_keys_adjust_game_audio_volume() {
        let mut game = Game::new_practice60();
        assert_eq!(game.audio_volume(), 100);

        let mut input = Input::default();
        key(&mut input, KeyCode::BracketLeft, true);
        game.frame(0.016, &input, (640.0, 350.0));
        assert_eq!(game.audio_volume(), 90);

        input.end_frame();
        key(&mut input, KeyCode::BracketLeft, false);
        key(&mut input, KeyCode::BracketRight, true);
        game.frame(0.016, &input, (640.0, 350.0));
        assert_eq!(game.audio_volume(), 100);

        // Clamps at 100.
        input.end_frame();
        key(&mut input, KeyCode::BracketRight, false);
        key(&mut input, KeyCode::BracketRight, true);
        game.frame(0.016, &input, (640.0, 350.0));
        assert_eq!(game.audio_volume(), 100);

        // Steps all the way down to 0 without underflow.
        for _ in 0..15 {
            input.end_frame();
            key(&mut input, KeyCode::BracketLeft, false);
            key(&mut input, KeyCode::BracketLeft, true);
            game.frame(0.016, &input, (640.0, 350.0));
        }
        assert_eq!(game.audio_volume(), 0);
    }

    #[test]
    fn transient_banner_expires_with_elapsed_time() {
        let mut game = Game::new_practice60();
        assert_eq!(game.banner(), None);

        game.set_banner("TEST BANNER");
        assert_eq!(game.banner(), Some("TEST BANNER"));

        game.update_banner(1.0);
        assert_eq!(game.banner(), Some("TEST BANNER"));

        game.update_banner(1.0);
        assert_eq!(game.banner(), None);
    }

    fn flying_games() -> [(Game, Input); 2] {
        let mut mission = (Game::new_mission60(false), Input::default());
        mission.1.cursor = (320.0, 175.0);
        start_mission60(&mut mission.0, &mut mission.1);
        mission.1.end_frame();
        [mission, (Game::new_practice60(), Input::default())]
    }

    fn tap(game: &mut Game, input: &mut Input, code: KeyCode) {
        key(input, code, true);
        draw(game, input);
        key(input, code, false);
    }

    #[test]
    fn f4_toggles_the_ship_viewer() {
        for (mut game, mut input) in flying_games() {
            tap(&mut game, &mut input, KeyCode::F4);
            assert!(game.showcase);
            tap(&mut game, &mut input, KeyCode::F4);
            assert!(!game.showcase);
        }
    }

    #[test]
    fn escape_closes_the_ship_viewer_without_pausing() {
        for (mut game, mut input) in flying_games() {
            tap(&mut game, &mut input, KeyCode::F4);
            tap(&mut game, &mut input, KeyCode::Escape);
            assert!(!game.showcase);
            assert!(!game.paused);
        }
    }

    #[test]
    fn braking_while_rolling_does_not_quit() {
        for (mut game, mut input) in flying_games() {
            key(&mut input, KeyCode::ControlLeft, true);
            tap(&mut game, &mut input, KeyCode::KeyQ);
            assert!(!game.quit);
            key(&mut input, KeyCode::ControlLeft, false);
            key(&mut input, KeyCode::SuperLeft, true);
            tap(&mut game, &mut input, KeyCode::KeyQ);
            assert!(game.quit);
        }
    }
}
