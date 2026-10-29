//! Title, postgame, stage-intro, and interstage presentation.
use super::*;

impl FlightScene {
    pub fn render_postgame(&self, postgame: &PostGame, vp: &Viewport, buffer: &mut RenderBuffer) {
        self.render_postgame_inner(postgame, vp, buffer, None);
    }

    /// Draw the original single-player title menu over a rendered title or score screen.
    pub fn render_classic_menu(
        &self,
        menu: &ClassicMenu,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
    ) {
        let bar: Vec<_> = (-175..-166).map(|y| (-320, 319, y)).collect();
        draw_classic_spans(&bar, ega_color(4), vp, buffer);
        let text = |x, y, color, value: &str| {
            let mut call = classic_text(x, y, 0, false, value.to_owned());
            call.color = color;
            call
        };
        for (i, label) in LABELS.iter().enumerate() {
            draw_classic_text_calls(
                vp,
                buffer,
                self.render.classic_models.as_deref(),
                vec![text(MENU_X[i] - 320, -175, 15, label)],
            );
        }
        if menu.open {
            let group = menu.group;
            for (i, label) in ITEMS[group].iter().enumerate() {
                let y = -164 + i as i16 * 12;
                let selected = i == menu.item;
                let color = if selected { 15 } else { 4 };
                let spans: Vec<_> = (y - 1..y + 10)
                    .map(|row| {
                        (
                            MENU_X[group] - 336,
                            MENU_X[group] - 320 + POPUP_WIDTH[group],
                            row,
                        )
                    })
                    .collect();
                draw_classic_spans(&spans, ega_color(color), vp, buffer);
                let foreground = if selected { 0 } else { 15 };
                let marker = if menu.selected[group][i] {
                    "\u{10} "
                } else {
                    "  "
                };
                draw_classic_text_calls(
                    vp,
                    buffer,
                    self.render.classic_models.as_deref(),
                    vec![
                        text(MENU_X[group] - 328, y, foreground, marker),
                        text(MENU_X[group] - 312, y, foreground, label),
                    ],
                );
            }
        }
        draw_classic_text_calls(
            vp,
            buffer,
            self.render.classic_models.as_deref(),
            vec![text(168, -175, 15, "Press F1 for help")],
        );
    }

    #[doc(hidden)]
    pub fn trace_level_selector_queue(&self, postgame: &PostGame) -> Vec<ClassicQueueFace> {
        let mut trace = Vec::new();
        self.render_postgame_inner(
            postgame,
            &Viewport::new(640.0, 350.0),
            &mut RenderBuffer::new(),
            Some(&mut trace),
        );
        trace.into_iter().next().unwrap_or_default()
    }

    #[doc(hidden)]
    pub fn trace_title_queues(&self, postgame: &PostGame) -> Vec<Vec<ClassicQueueFace>> {
        let mut trace = Vec::new();
        self.render_postgame_inner(
            postgame,
            &Viewport::new(640.0, 350.0),
            &mut RenderBuffer::new(),
            Some(&mut trace),
        );
        trace
    }

    pub(super) fn render_postgame_inner(
        &self,
        postgame: &PostGame,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
        mut trace: Option<&mut Vec<Vec<ClassicQueueFace>>>,
    ) {
        if matches!(
            postgame.screen,
            PostGameScreen::Title | PostGameScreen::SelectLevel
        ) {
            let fallback = fallback_classic_model();
            let models: Vec<(ModelKind, i16, i16, i16)> =
                if postgame.screen == PostGameScreen::Title {
                    vec![
                        (ModelKind::Linked, 0, -111, 1),
                        (ModelKind::TypeOne, -192, -19, 1),
                        (ModelKind::TypeTwo, -64, -19, 1),
                        (ModelKind::TypeThree, 64, -19, 1),
                        (ModelKind::TypeFour, 192, -19, 1),
                        (ModelKind::Shield, -192, 85, 0),
                        (ModelKind::Ammo, -64, 85, 0),
                        (ModelKind::Boost, 64, 85, 0),
                        (ModelKind::Gun, 192, 85, 0),
                    ]
                } else {
                    vec![(ModelKind::LevelSelector, 0, 0, 1)]
                };
            for (kind, x, y, scale) in models {
                let model = self
                    .render
                    .classic_models
                    .as_ref()
                    .map_or(&fallback, |models| models.model(kind));
                let z = if postgame.screen == PostGameScreen::Title {
                    3072
                } else {
                    1024
                };
                let mut faces = Vec::new();
                queue_classic_model_mode(
                    &postgame.selector_observer,
                    vp,
                    (buffer, &mut faces, 0),
                    (
                        Vec3 {
                            x: 0,
                            y: 0,
                            z: z * 65536,
                        },
                        postgame.selector_model_basis,
                    ),
                    model,
                    scale,
                    (self.render.wireframe, self.render.smooth_geometry),
                );
                for face in &mut faces {
                    for point in &mut face.points {
                        point.x += f32::from(x) * vp.width / 640.0;
                        point.y += f32::from(y) * vp.height / 350.0;
                    }
                }
                if let Some(trace) = trace.as_deref_mut() {
                    sort_queued_faces_mode(&mut faces, self.render.wireframe);
                    trace.push(faces.iter().map(trace_queue_face).collect());
                }
                draw_queued_faces_mode(
                    buffer,
                    &mut faces,
                    vp,
                    self.render.wireframe,
                    self.render.smooth_geometry,
                );
            }
        }
        draw_classic_text_calls(
            vp,
            buffer,
            self.render.classic_models.as_deref(),
            postgame_text_calls(postgame, &self.high_scores, &self.high_score_names),
        );
        let lines: Vec<[i16; 4]> = match postgame.screen {
            PostGameScreen::Initials => vec![[-32, 9, 32, 9]],
            PostGameScreen::SelectLevel => {
                let y = -110 + postgame.level * 32;
                vec![
                    [-96, y - 16, -96, y + 16],
                    [96, y - 16, 96, y + 16],
                    [-96, y - 16, 96, y - 16],
                    [-96, y + 16, 96, y + 16],
                ]
            }
            PostGameScreen::Title | PostGameScreen::Scores => Vec::new(),
        };
        for [x1, y1, x2, y2] in lines {
            draw_direct_classic_line(x1, y1, x2, y2, ega_color(10), vp, buffer);
        }
    }

    /// Draw the four enemy records shown by the original stage introduction.
    pub fn render_stage_intro(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        self.render_stage_intro_inner(vp, buffer, None);
    }

    #[doc(hidden)]
    pub fn trace_stage_intro_queues(&self) -> Vec<Vec<ClassicQueueFace>> {
        let mut trace = Vec::new();
        self.render_stage_intro_inner(
            &Viewport::new(640.0, 350.0),
            &mut RenderBuffer::new(),
            Some(&mut trace),
        );
        trace
    }

    pub(super) fn render_stage_intro_inner(
        &self,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
        mut trace: Option<&mut Vec<Vec<ClassicQueueFace>>>,
    ) {
        let fallback = fallback_classic_model();
        let types = [
            ModelKind::TypeOne,
            ModelKind::TypeTwo,
            ModelKind::TypeThree,
            if self.linked_remaining == 0 {
                ModelKind::TypeFourAttack
            } else {
                ModelKind::TypeFour
            },
        ];
        let quotas = self.mission.map_or([0; 4], |mission| mission.spawn.quotas);
        let pos = Vec3 {
            x: 0,
            y: 0,
            z: 3072 * 65536,
        };
        for (i, kind) in types.iter().enumerate() {
            let model = self
                .render
                .classic_models
                .as_ref()
                .map_or(&fallback, |models| models.model(*kind));
            let mut faces = Vec::new();
            queue_classic_model_mode(
                &self.state,
                vp,
                (buffer, &mut faces, 0),
                (pos, self.presentation.intro_basis),
                model,
                1,
                (self.render.wireframe, self.render.smooth_geometry),
            );
            let offset = (i as f32 * 64.0 - 96.0) * vp.height / 350.0;
            for face in &mut faces {
                for point in &mut face.points {
                    point.y += offset;
                }
            }
            if let Some(trace) = trace.as_deref_mut() {
                sort_queued_faces_mode(&mut faces, self.render.wireframe);
                trace.push(faces.iter().map(trace_queue_face).collect());
            }
            draw_queued_faces_mode(
                buffer,
                &mut faces,
                vp,
                self.render.wireframe,
                self.render.smooth_geometry,
            );
        }
        draw_classic_text_calls(
            vp,
            buffer,
            self.render.classic_models.as_deref(),
            stage_intro_texts(
                self.stage,
                quotas,
                self.mission.map_or(500, |m| m.type_one_speed),
            ),
        );
    }

    #[doc(hidden)]
    pub fn trace_interstage_queues(&self) -> Vec<Vec<ClassicQueueFace>> {
        let mut trace = Vec::new();
        self.render_interstage(
            &Viewport::new(640.0, 350.0),
            &mut RenderBuffer::new(),
            Some(&mut trace),
        );
        trace
    }

    pub(super) fn render_interstage(
        &self,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
        mut trace: Option<&mut Vec<Vec<ClassicQueueFace>>>,
    ) {
        let fallback = fallback_classic_model();
        let model = self
            .render
            .classic_models
            .as_ref()
            .map_or(&fallback, |models| models.model(ModelKind::Linked));
        let observer = Flight::default();
        let pos = Vec3 {
            x: 0,
            y: 0,
            z: 3000 * 65536,
        };
        for i in 0..self.linked_remaining.clamp(0, 6) {
            let mut faces = Vec::new();
            queue_classic_model_mode(
                &observer,
                vp,
                (buffer, &mut faces, 0),
                (pos, self.presentation.interstage_basis),
                model,
                1,
                (self.render.wireframe, self.render.smooth_geometry),
            );
            let offset = (f32::from(i) * 48.0 - 128.0) * vp.width / 640.0;
            for face in &mut faces {
                for point in &mut face.points {
                    point.x += offset;
                }
            }
            if let Some(trace) = trace.as_deref_mut() {
                sort_queued_faces_mode(&mut faces, self.render.wireframe);
                trace.push(faces.iter().map(trace_queue_face).collect());
            }
            draw_queued_faces_mode(
                buffer,
                &mut faces,
                vp,
                self.render.wireframe,
                self.render.smooth_geometry,
            );
        }
        draw_classic_text_calls(
            vp,
            buffer,
            self.render.classic_models.as_deref(),
            interstage_texts(self.stage, self.linked_remaining, self.score),
        );
    }
}
