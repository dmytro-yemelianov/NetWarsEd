mod audio;
mod gpu;
mod profile;

use gpu::Gpu;
use netwars_client::{
    classic_models::{local_models, ClassicModels},
    spatial::DISPLAY_STEP,
};
use netwars_modern::{
    batch::Batch,
    controls::{Controls, Insets},
    game::Game,
    input::Input,
    touch,
    view::ViewRect,
};
use std::{sync::Arc, time::Instant};
#[cfg(not(target_os = "ios"))]
use winit::dpi::LogicalSize;
#[cfg(target_os = "ios")]
use winit::window::WindowAttributes;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Window, WindowId},
};

struct App {
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    game: Game,
    input: Input,
    batch: Batch,
    audio: Option<audio::Audio>,
    models: Option<Arc<ClassicModels>>,
    previous: Instant,
    smoke: bool,
    audio_smoke: bool,
    frames: u32,
    occluded: bool,
    zero_sized: bool,
    capture_dir: Option<std::path::PathBuf>,
    failure: Option<String>,
    profile: Option<profile::Profile>,
    practice60: bool,
    smooth_visual: bool,
    cursor_hidden: bool,
    /// The mouse acts as a finger, to try the touch controls on a computer.
    mouse_touch: bool,
    controls_file: Option<std::path::PathBuf>,
}

/// The drawable size. On iOS the inner size leaves out the safe area, but the
/// surface and the touch positions cover the whole window.
fn surface_size(window: &Window) -> PhysicalSize<u32> {
    if cfg!(target_os = "ios") {
        window.outer_size()
    } else {
        window.inner_size()
    }
}

/// Space next to the window edges that the camera, the rounded corners and the
/// home indicator need.
fn safe_insets(window: &Window) -> Insets {
    let (Ok(inner), Ok(outer)) = (window.inner_position(), window.outer_position()) else {
        return Insets::default();
    };
    if !cfg!(target_os = "ios") {
        return Insets::default();
    }
    let left = (inner.x - outer.x) as f32;
    let top = (inner.y - outer.y) as f32;
    let width = window.outer_size().width as f32 - window.inner_size().width as f32;
    let height = window.outer_size().height as f32 - window.inner_size().height as f32;
    Insets {
        left,
        right: width - left,
        bottom: height - top,
    }
}

#[cfg(target_os = "ios")]
fn ios_attributes(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::ios::{ScreenEdge, ValidOrientations, WindowAttributesExtIOS};
    attributes
        .with_valid_orientations(ValidOrientations::Landscape)
        .with_prefers_status_bar_hidden(true)
        // Swipes near the edge belong to the stick first, then to the system.
        .with_preferred_screen_edges_deferring_system_gestures(ScreenEdge::ALL)
}

impl App {
    fn new(smoke: bool, audio_smoke: bool, practice60: bool, legacy18: bool) -> Self {
        let input = Input::default();
        Self {
            window: None,
            gpu: None,
            game: if practice60 {
                Game::new_practice60()
            } else if legacy18 {
                Game::new_legacy18(!smoke)
            } else {
                Game::new(!smoke)
            },
            input,
            batch: Batch::default(),
            audio: None,
            models: local_models(),
            previous: Instant::now(),
            smoke,
            audio_smoke,
            frames: 0,
            occluded: false,
            zero_sized: false,
            capture_dir: std::env::var_os("NETWARS_MODERN_CAPTURE").map(std::path::PathBuf::from),
            failure: None,
            profile: (smoke && std::env::var_os("NETWARS_MODERN_PROFILE").is_some())
                .then(profile::Profile::default),
            practice60,
            smooth_visual: !legacy18 && !practice60,
            cursor_hidden: false,
            mouse_touch: false,
            controls_file: None,
        }
    }

    /// Use the saved control profiles, and save later changes there.
    fn enable_touch(&mut self, mouse: bool) {
        self.mouse_touch = mouse;
        self.input.touch.set_active(true);
        if self.smoke {
            return;
        }
        let path = std::env::var_os("NETWARS_MODERN_CONTROLS_FILE").map_or_else(
            || netwars_client::scores::default_score_path().with_file_name("modern-controls.txt"),
            std::path::PathBuf::from,
        );
        self.input.touch.set_controls(Controls::load(&path));
        self.controls_file = Some(path);
    }

    fn touch_event(&mut self, window: &Window, phase: TouchPhase, id: u64, cursor: (f32, f32)) {
        let size = surface_size(window);
        let view = ViewRect::fit(size.width as f32, size.height as f32);
        let point = view.logical_unclamped(cursor);
        match phase {
            TouchPhase::Started => {
                touch::set_screen(&mut self.input, self.game.touch_screen());
                touch::began(&mut self.input, id, point, cursor);
            }
            TouchPhase::Moved => touch::moved(&mut self.input, id, point),
            TouchPhase::Ended | TouchPhase::Cancelled => touch::ended(&mut self.input, id),
        }
        if let (Some(controls), Some(path)) = (self.input.touch.take_saved(), &self.controls_file) {
            if let Err(error) = controls.save(path) {
                eprintln!("Could not save the control profiles: {error}");
                self.game.set_banner("CONTROLS NOT SAVED");
            }
        }
    }

    fn smoke_input(&mut self) {
        let offset = if self.profile.is_some() { 120 } else { 0 };
        match self.frames.checked_sub(offset) {
            Some(0 | 2 | 4) => {
                self.input
                    .key(KeyCode::Enter, ElementState::Pressed, false, None, false)
            }
            Some(1 | 3 | 5) => {
                self.input
                    .key(KeyCode::Enter, ElementState::Released, false, None, false)
            }
            _ => {}
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            // Back in the foreground: do not count the time away.
            self.previous = Instant::now();
            return;
        }
        let attributes = Window::default_attributes().with_title(if self.practice60 {
            "NetWars Modern — 60 Hz Practice Range"
        } else {
            "NetWars Modern"
        });
        // Without a requested size the window fills the iOS screen.
        #[cfg(target_os = "ios")]
        let attributes = ios_attributes(attributes);
        #[cfg(not(target_os = "ios"))]
        let attributes = attributes.with_inner_size(LogicalSize::new(
            netwars_modern::properties::DEFAULT_WINDOW_WIDTH,
            netwars_modern::properties::DEFAULT_WINDOW_HEIGHT,
        ));
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                self.failure = Some(format!("Could not create window: {error}"));
                event_loop.exit();
                return;
            }
        };
        match futures_executor::block_on(Gpu::new(
            window.clone(),
            surface_size(&window),
            self.smooth_visual,
        )) {
            Ok(gpu) => {
                self.gpu = Some(gpu);
                self.window = Some(window);
                self.previous = Instant::now();
                if !self.smoke || self.audio_smoke {
                    match audio::Audio::new() {
                        Ok(audio) => self.audio = Some(audio),
                        Err(error) if self.audio_smoke => {
                            self.failure = Some(format!("Modern audio unavailable: {error}"));
                            event_loop.exit();
                        }
                        Err(error) => eprintln!("Modern audio unavailable: {error}"),
                    }
                }
            }
            Err(error) => {
                self.failure = Some(format!("Could not initialize GPU: {error}"));
                event_loop.exit();
            }
        }
    }

    /// iOS calls this before the app leaves the screen, also for a phone call.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.input.focus_lost();
        self.game.pause();
        if let Some(audio) = &mut self.audio {
            audio.stop();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.clone() else {
            return;
        };
        if window.id() != id {
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                let was_zero_sized = self.zero_sized;
                self.zero_sized = size.width == 0 || size.height == 0;
                if self.zero_sized {
                    if let Some(audio) = &mut self.audio {
                        audio.stop();
                    }
                } else if was_zero_sized {
                    self.previous = Instant::now();
                }
                if let Some(gpu) = &mut self.gpu {
                    gpu.resize(size.width, size.height);
                }
                event_loop.set_control_flow(if self.occluded || self.zero_sized {
                    ControlFlow::Wait
                } else {
                    ControlFlow::Poll
                });
                if !self.zero_sized && !self.occluded {
                    window.request_redraw();
                }
            }
            WindowEvent::Focused(false) => {
                self.input.focus_lost();
                if self.cursor_hidden {
                    window.set_cursor_visible(true);
                    self.cursor_hidden = false;
                }
            }
            WindowEvent::Occluded(value) => {
                self.occluded = value;
                self.previous = Instant::now();
                if self.occluded {
                    if let Some(audio) = &mut self.audio {
                        audio.stop();
                    }
                }
                event_loop.set_control_flow(if self.occluded || self.zero_sized {
                    ControlFlow::Wait
                } else {
                    ControlFlow::Poll
                });
                if !self.occluded && !self.zero_sized {
                    window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let cursor = (position.x as f32, position.y as f32);
                if self.mouse_touch {
                    self.touch_event(&window, TouchPhase::Moved, 0, cursor);
                } else {
                    self.input.touch.set_active(cfg!(target_os = "ios"));
                }
                self.input.cursor = cursor;
            }
            WindowEvent::Touch(event) => {
                let cursor = (event.location.x as f32, event.location.y as f32);
                self.touch_event(&window, event.phase, event.id, cursor);
            }
            WindowEvent::MouseInput { state, button, .. } if self.mouse_touch => {
                if button == MouseButton::Left {
                    let phase = match state {
                        ElementState::Pressed => TouchPhase::Started,
                        ElementState::Released => TouchPhase::Ended,
                    };
                    self.touch_event(&window, phase, 0, self.input.cursor);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let size = surface_size(&window);
                let (width, height) = (size.width as f32, size.height as f32);
                let view = if self.game.is_wide() {
                    ViewRect::frame(width, height)
                } else {
                    ViewRect::fit(width, height)
                };
                if state == ElementState::Released || view.contains(self.input.cursor) {
                    self.input.mouse(button, state);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    if event.state == ElementState::Pressed
                        && (key == KeyCode::F11
                            || (key == KeyCode::Enter
                                && (self.input.is_held(KeyCode::AltLeft)
                                    || self.input.is_held(KeyCode::AltRight))))
                    {
                        let is_fullscreen = window.fullscreen().is_some();
                        window.set_fullscreen(if is_fullscreen {
                            None
                        } else {
                            Some(Fullscreen::Borderless(None))
                        });
                        self.game.set_banner(if is_fullscreen {
                            "DISPLAY: WINDOWED"
                        } else {
                            "DISPLAY: FULLSCREEN"
                        });
                        return;
                    }
                    self.input.key(
                        key,
                        event.state,
                        event.repeat,
                        event.text.as_deref(),
                        self.game.needs_text(),
                    );
                }
            }
            WindowEvent::RedrawRequested => {
                let smoke_frames = if self.profile.is_some() { 480 } else { 100 };
                if self.smoke && self.frames >= smoke_frames {
                    return;
                }
                if self.occluded {
                    return;
                }
                let size = surface_size(&window);
                if size.width == 0 || size.height == 0 {
                    return;
                }
                // Follow a rotation or a resized iPad window even without an event.
                if let Some(gpu) = &mut self.gpu {
                    if gpu.size() != size {
                        gpu.resize(size.width, size.height);
                    }
                }
                let now = Instant::now();
                let interval = now.duration_since(self.previous).as_secs_f64();
                let dt = if self.smoke && self.profile.is_none() {
                    DISPLAY_STEP
                } else {
                    interval
                };
                self.previous = now;
                if self.smoke {
                    self.smoke_input();
                }
                let extent = (size.width as f32, size.height as f32);
                self.input
                    .touch
                    .set_window(extent, safe_insets(&window), self.game.is_wide());
                let is_mission = self.game.postgame.is_none() && !self.game.intro;
                let should_hide = self.game.should_hide_cursor();
                if self.cursor_hidden != should_hide {
                    window.set_cursor_visible(!should_hide);
                    self.cursor_hidden = should_hide;
                }
                let scene_start = self.profile.as_ref().map(|_| Instant::now());
                let commands = self.game.frame(dt, &self.input, extent);
                let scene_elapsed =
                    scene_start.map_or(std::time::Duration::ZERO, |start| start.elapsed());
                let batch_start = self.profile.as_ref().map(|_| Instant::now());
                self.batch.build(commands, self.models.as_deref());
                self.batch.build_overlay(self.game.overlay());
                let batch_elapsed =
                    batch_start.map_or(std::time::Duration::ZERO, |start| start.elapsed());
                if let Some(audio) = &mut self.audio {
                    audio.advance(
                        dt,
                        self.game.audio_paused(),
                        self.game.audio_muted() || self.audio_smoke,
                        self.game.audio_volume(),
                        self.game.cue,
                        self.game.scene.shields,
                    );
                }
                self.input.end_frame();
                touch::set_screen(&mut self.input, self.game.touch_screen());
                let submit_start = self.profile.as_ref().map(|_| Instant::now());
                if let Some(gpu) = &mut self.gpu {
                    match gpu.render(&self.batch.vertices, self.game.sky, self.game.is_wide()) {
                        Ok(()) => {}
                        Err(wgpu::SurfaceError::Lost) => {
                            if let Err(error) = gpu.recover_surface() {
                                self.failure =
                                    Some(format!("Could not recover GPU surface: {error}"));
                                event_loop.exit();
                            }
                            return;
                        }
                        Err(wgpu::SurfaceError::Outdated) => {
                            gpu.resize(size.width, size.height);
                            return;
                        }
                        Err(wgpu::SurfaceError::Timeout) => return,
                        Err(error) => {
                            self.failure = Some(format!("GPU frame failed: {error}"));
                            event_loop.exit();
                            return;
                        }
                    }
                    if self.smoke && matches!(self.frames, 0 | 3 | 99) {
                        if let Some(dir) = &self.capture_dir {
                            if let Err(error) = std::fs::create_dir_all(dir).and_then(|()| {
                                gpu.capture(
                                    self.batch.vertices.len(),
                                    &dir.join(format!("frame-{:03}.ppm", self.frames)),
                                    640,
                                    350,
                                )
                                .and_then(|()| {
                                    if self.frames == 99 {
                                        gpu.capture(
                                            self.batch.vertices.len(),
                                            &dir.join("letterbox-800x600.ppm"),
                                            800,
                                            600,
                                        )
                                        .and_then(|()| {
                                            gpu.capture(
                                                self.batch.vertices.len(),
                                                &dir.join("letterbox-1200x600.ppm"),
                                                1200,
                                                600,
                                            )
                                        })
                                    } else {
                                        Ok(())
                                    }
                                })
                                .map_err(std::io::Error::other)
                            }) {
                                self.failure = Some(format!("GPU smoke capture failed: {error}"));
                                event_loop.exit();
                                return;
                            }
                        }
                    }
                }
                if let Some(profile) = &mut self.profile {
                    profile.record(
                        is_mission,
                        interval,
                        scene_elapsed,
                        batch_elapsed,
                        submit_start.map_or(std::time::Duration::ZERO, |start| start.elapsed()),
                        self.game.scene.ticks,
                    );
                }
                self.frames += 1;
                // iOS apps have no quit of their own; "Exit this mode" does nothing there.
                if self.game.quit && !cfg!(target_os = "ios") {
                    event_loop.exit();
                }
                if self.smoke && self.frames >= smoke_frames {
                    assert!(self.game.postgame.is_none() && !self.game.intro);
                    assert!(
                        self.game.scene.ticks > 40,
                        "smoke scenario did not advance the simulation"
                    );
                    assert!(self.batch.vertices.len() > 100, "empty GPU frame");
                    if self.audio_smoke {
                        assert!(self.audio.is_some(), "audio backend did not initialize");
                    }
                    println!(
                        "modern GPU smoke: {} frames, simulation tick {}, {} batched vertices",
                        self.frames,
                        self.game.scene.ticks,
                        self.batch.vertices.len()
                    );
                    if let Some(profile) = &self.profile {
                        profile.report();
                    }
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if !self.occluded && !self.zero_sized {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!(
            "NetWars Modern - 60 Hz Desktop Port of NetWars (1990)\n\n\
Usage:\n  \
  netwars-modern [OPTIONS]\n\n\
Game Modes:\n  \
  --mission60       Start directly into 60 Hz mission mode (default)\n  \
  --practice60      Start interactive 60 Hz target practice flight range\n  \
  --legacy18        Compatibility 18.2 Hz DOS flight mode for comparison\n\n\
Visual & Testing Flags:\n  \
  --classic-visual  Disable geometry interpolation and run discrete visual steps\n  \
  --touch           Use the mouse as a finger on the touch controls\n  \
  --smoke           Headless test: run 100 frames and exit 0 if healthy\n  \
  --audio-smoke     Verify audio backend during smoke test\n\n\
Controls:\n  \
  W / S             Throttle accelerate / decelerate (or Shift / Ctrl)\n  \
  A / D or Arrows   Pitch & yaw steering\n  \
  Q / E             Roll CCW / roll CW\n  \
  Mouse             Pitch and yaw steering (F3 toggles normal/reversed/disabled)\n  \
  Space / LMB       Primary pulse lasers\n  \
  Enter / RMB       Secondary guided missile (requires target lock)\n  \
  Alt / Comma (,)   Salvo 3-way spread fire (practice mode)\n  \
  + / -             Radar zoom in / out\n  \
  [ / ]             Master audio volume down / up (10% increments)\n  \
  M                 Mute / unmute audio\n  \
  F4                Tactical ship scanner & procedural hull viewer\n  \
  F11 / Alt+Enter   Toggle borderless fullscreen\n  \
  Escape / F2       Pause / unpause simulation (or dismiss modal)\n  \
  R                 Restart / reset current stage\n  \
  F1                Toggle tactical manual modal\n  \
  Cmd/Super+Q       Emergency quit game"
        );
        return Ok(());
    }
    if let Some(argument) = args.iter().find(|arg| {
        *arg != "--smoke"
            && *arg != "--audio-smoke"
            && *arg != "--practice60"
            && *arg != "--mission60"
            && *arg != "--legacy18"
            && *arg != "--classic-visual"
            && *arg != "--touch"
    }) {
        return Err(format!("unknown argument {argument:?}; use --help").into());
    }
    let smoke = args.iter().any(|arg| arg == "--smoke");
    let audio_smoke = args.iter().any(|arg| arg == "--audio-smoke");
    let practice60 = args.iter().any(|arg| arg == "--practice60");
    let mission60 = args.iter().any(|arg| arg == "--mission60");
    let legacy18 = args.iter().any(|arg| arg == "--legacy18");
    if (practice60 && (mission60 || legacy18)) || (mission60 && legacy18) {
        return Err("--practice60, --mission60 and --legacy18 are mutually exclusive".into());
    }
    if audio_smoke && !smoke {
        return Err("--audio-smoke requires --smoke".into());
    }
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(smoke, audio_smoke, practice60, legacy18);
    if args.iter().any(|arg| arg == "--classic-visual") {
        app.game.set_smooth_geometry(false);
        app.smooth_visual = false;
    }
    let mouse = args.iter().any(|arg| arg == "--touch");
    if mouse || cfg!(target_os = "ios") {
        app.enable_touch(mouse);
    }
    event_loop.run_app(&mut app)?;
    if let Some(error) = app.failure {
        return Err(error.into());
    }
    let expected_frames = if app.profile.is_some() { 480 } else { 100 };
    if smoke && app.frames < expected_frames {
        return Err(format!("smoke run ended before {expected_frames} frames").into());
    }
    Ok(())
}
