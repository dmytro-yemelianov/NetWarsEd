//! Postgame/menu input, state transitions, animation, and rendering.
use super::*;

impl Game {
    pub(super) fn postgame_frame(
        &mut self,
        dt: f64,
        input: &Input,
        view: &ViewRect,
        viewport: &Viewport,
        click: bool,
        animation_steps: u32,
    ) -> &RenderBuffer {
        self.previous_visual = None;
        if self.postgame.is_none() {
            self.postgame = Some(PostGame::after_game(
                self.scene.high_score_slot,
                self.menu_screen,
            ));
        }
        let post = self.postgame.as_mut().expect("initialized postgame");
        let mut cursor = view.logical(input.cursor);
        if self.touch && matches!(post.screen, PostGameScreen::Title | PostGameScreen::Scores) {
            cursor = crate::touch::menu_cursor(cursor, &self.menu);
        }
        let event = PostGameInput {
            title_key: input.title_key(),
            edit_key: input.edit_key(),
            characters: &input.characters,
            up: input.is_pressed(KeyCode::ArrowUp),
            down: input.is_pressed(KeyCode::ArrowDown),
            escape: input.is_pressed(KeyCode::Escape),
            enter: input.is_pressed(KeyCode::Enter),
            quit: input.is_pressed(KeyCode::KeyQ),
            cursor: (cursor.0 as i16, cursor.1 as i16),
            cursor_y: cursor.1,
            click,
        };
        let result = postgame_controls::dispatch(post, &mut self.menu, &event);
        postgame_controls::sync_settings(
            &mut self.scene,
            &mut self.steering,
            &mut self.muted,
            &self.menu,
            &result,
        );
        self.quit |= result.quit;
        if result.toggle_help {
            self.help = !self.help;
        }
        match postgame_controls::apply(
            &mut self.scene,
            &mut self.intro,
            &mut self.weapons,
            result.action,
        ) {
            AppliedAction::SaveScores => {
                if let Some(store) = &mut self.score_store {
                    let board = ScoreBoard {
                        scores: self.scene.high_scores,
                        names: self.scene.high_score_names,
                    };
                    if let Err(error) = store.save(&board) {
                        eprintln!("Could not save modern scores: {error}");
                    }
                }
            }
            AppliedAction::StartLevel => {
                self.menu_screen = post.menu_screen();
                self.postgame = None;
                if let Some(session) = self.session.mission_mut() {
                    session.world = None;
                    session.clock.reset();
                }
                self.animation.reset_intro();
                self.scene.render_stage_intro(viewport, &mut self.buffer);
                return &self.buffer;
            }
            AppliedAction::None => {}
        }
        post.advance_menu(dt);
        if self.session.is_mission() {
            if matches!(
                post.screen,
                PostGameScreen::Title | PostGameScreen::SelectLevel
            ) {
                self.animation.menu(post, animation_steps);
            }
        } else {
            post.selector_frame();
        }
        self.scene.render_postgame(post, viewport, &mut self.buffer);
        if matches!(post.screen, PostGameScreen::Title | PostGameScreen::Scores) {
            // On a touch screen a larger menu takes its place.
            if !self.touch {
                self.scene
                    .render_classic_menu(&self.menu, viewport, &mut self.buffer);
                // Continue its nine-row bar to the edges of a wide view.
                let red = Color::rgb(170.0 / 255.0, 0.0, 0.0);
                for x in [-self.spread, crate::properties::LOGICAL_WIDTH] {
                    crate::hud60::add_rect(&mut self.buffer, x, 0.0, self.spread, 9.0, red);
                }
            }
            if self.help {
                self.buffer.add_text(
                    if self.touch {
                        "TAP: SELECT LEVEL   LEFT THUMB: STEER   RIGHT THUMB: BUTTONS"
                    } else {
                        "ENTER: SELECT LEVEL   F3: STEERING   F11: FULLSCREEN   LMB: FIRE   RMB: MISSILE"
                    },
                    Point2D::new(10.0, 330.0),
                    10.0,
                    Color::WHITE,
                );
            }
        }
        &self.buffer
    }
}
