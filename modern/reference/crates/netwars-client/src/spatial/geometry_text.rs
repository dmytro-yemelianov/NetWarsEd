//! Classic bitmap/vector text call construction and drawing.
use super::*;

/// Text calls made by the normal-color DOS mission HUD, in center-relative pixels.
#[doc(hidden)]
pub fn mission_status_texts(
    score: i32,
    ammo: i16,
    gun: i16,
    boost: i16,
    shields: i16,
) -> Vec<(i16, i16, String)> {
    let mut lines = vec![(160, -160, format!("SCORE: {score:6}"))];
    if shields > 0 {
        if ammo > 0 {
            lines.push((160, -144, format!("MISSILES: {ammo}")));
        }
        if gun > 0 {
            lines.push((160, -128, "EXTRA FIRE POWER".to_owned()));
        }
        if boost > 0 {
            lines.push((160, -112, "EXTRA THRUST".to_owned()));
        }
    }
    lines
}

/// Original text calls, before the DOS bitmap/vector font rasterizers.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassicTextCall {
    pub x: i16,
    pub y: i16,
    pub color: i16,
    pub centered: i16,
    pub vector: bool,
    pub text: String,
}

pub(super) fn classic_text(
    x: i16,
    y: i16,
    centered: i16,
    vector: bool,
    text: String,
) -> ClassicTextCall {
    ClassicTextCall {
        x,
        y,
        color: 12,
        centered,
        vector,
        text,
    }
}

#[doc(hidden)]
pub fn postgame_text_calls(
    postgame: &PostGame,
    scores: &[i32; 10],
    names: &[[u8; 4]; 10],
) -> Vec<ClassicTextCall> {
    match postgame.screen {
        PostGameScreen::Title => {
            let mut calls = vec![
                classic_text(0, -150, 1, false, "PROTECT PODS".to_owned()),
                classic_text(0, -64, 1, false, "DESTROY ALIENS".to_owned()),
                classic_text(0, 48, 1, false, "COLLECT SATELLITES".to_owned()),
            ];
            for (i, (enemy, pickup)) in [
                ("Pirate", "Extra SHIELDS"),
                ("Fighter", "Extra MISSILES"),
                ("Guardian", "Extra THRUST"),
                ("Commander", "Extra FIRE POWER"),
            ]
            .into_iter()
            .enumerate()
            {
                let x = i as i16 * 128 - 192;
                calls.push(classic_text(x, 16, 1, false, enemy.to_owned()));
                calls.push(classic_text(x, 108, 1, false, pickup.to_owned()));
            }
            calls.push(classic_text(
                0,
                150,
                1,
                false,
                "Press ENTER to start".to_owned(),
            ));
            calls
        }
        PostGameScreen::Initials => {
            let mut input = classic_text(
                0,
                0,
                1,
                false,
                String::from_utf8_lossy(&postgame.initials).into_owned(),
            );
            input.color = 15;
            vec![
                input,
                classic_text(0, -64, 1, false, "Congratulations!".to_owned()),
                classic_text(
                    0,
                    -32,
                    1,
                    false,
                    format!(
                        "Your score is ranked {}",
                        10 - postgame.score_slot.expect("score slot")
                    ),
                ),
                classic_text(0, 64, 1, false, "Enter your initials".to_owned()),
            ]
        }
        PostGameScreen::Scores => {
            let mut calls = vec![classic_text(
                0,
                -136,
                1,
                false,
                "High Score Table".to_owned(),
            )];
            for i in 0..10 {
                let y = 112 - i as i16 * 24;
                for x in [-160, -161] {
                    calls.push(classic_text(x, y, 0, true, format!("{:8}", scores[i])));
                }
                calls.push(classic_text(
                    0,
                    y - 4,
                    1,
                    false,
                    "................".to_owned(),
                ));
                let end = names[i].iter().position(|&c| c == 0).unwrap_or(4);
                calls.push(classic_text(
                    100,
                    y - 4,
                    0,
                    false,
                    String::from_utf8_lossy(&names[i][..end]).into_owned(),
                ));
            }
            calls.push(classic_text(
                0,
                136,
                1,
                false,
                "Press ENTER to start".to_owned(),
            ));
            calls
        }
        PostGameScreen::SelectLevel => {
            let mut calls = vec![classic_text(
                0,
                -136,
                1,
                false,
                "Select Start Level".to_owned(),
            )];
            for i in 0..8 {
                for x in [0, 1] {
                    calls.push(classic_text(x, -110 + i * 32, 0, true, (i + 1).to_string()));
                }
            }
            calls.push(classic_text(
                0,
                136,
                1,
                false,
                "Press ENTER to start".to_owned(),
            ));
            calls
        }
    }
}

#[doc(hidden)]
pub fn stage_intro_texts(stage: i16, quotas: [i16; 4], pirate_speed: i16) -> Vec<ClassicTextCall> {
    let mut calls = vec![classic_text(
        0,
        -150,
        1,
        false,
        format!("Level {}", stage.wrapping_add(1)),
    )];
    let names = ["Pirate", "Fighter", "Guardian", "Commander"];
    let speeds = [pirate_speed, 700, 1100, 900];
    let turns = [24, 24, 32, 32];
    let shields = [2, 2, 4, 8];
    for i in 0..4 {
        let y = -108 + i as i16 * 64;
        calls.push(classic_text(
            64,
            y,
            0,
            false,
            format!("Speed Factor    {}", speeds[i]),
        ));
        calls.push(classic_text(
            64,
            y + 10,
            0,
            false,
            format!("Turn Factor     {}", turns[i]),
        ));
        calls.push(classic_text(
            64,
            y + 20,
            0,
            false,
            format!("Shield Strength {}", shields[i]),
        ));
        for x in [-128, -129] {
            calls.push(classic_text(x, y + 12, 0, true, format!("{}", quotas[i])));
        }
        calls.push(classic_text(-256, y + 8, 0, false, names[i].to_owned()));
    }
    calls.push(classic_text(
        0,
        136,
        1,
        false,
        "Press ENTER to continue".to_owned(),
    ));
    calls
}

#[doc(hidden)]
pub fn interstage_texts(stage: i16, linked: i16, score: i32) -> Vec<ClassicTextCall> {
    let level = stage.wrapping_add(1);
    vec![
        classic_text(160, -160, 0, false, format!("SCORE: {score:6}")),
        classic_text(
            0,
            48,
            1,
            false,
            format!("Bonus {linked} x {}", level.wrapping_mul(1000)),
        ),
        classic_text(0, -64, 1, false, format!("Level {level} Completed")),
        classic_text(0, 136, 1, false, "Press ENTER to continue".to_owned()),
    ]
}

pub(super) fn vector_scale(value: i16, scale: i16) -> i16 {
    if scale < 0 {
        value.wrapping_shl((-i32::from(scale)) as u32)
    } else {
        value.wrapping_shr(scale as u32)
    }
}

/// Original 6a2a calls to the line renderer, before viewport mapping.
#[doc(hidden)]
pub fn classic_vector_glyph_lines(
    models: &ClassicModels,
    x: i16,
    y: i16,
    color: i16,
    scale: i16,
    character: u8,
) -> Vec<[i16; 5]> {
    let Some(points) = models.vector_glyph(character) else {
        return Vec::new();
    };
    vector_glyph_segments(points, x, y, color, scale)
}

pub(super) fn vector_glyph_segments(
    points: &[(i16, i16)],
    x: i16,
    y: i16,
    color: i16,
    scale: i16,
) -> Vec<[i16; 5]> {
    points
        .windows(2)
        .map(|p| {
            [
                x.wrapping_add(vector_scale(p[0].0, scale)),
                y.wrapping_add(vector_scale(p[0].1, scale)),
                x.wrapping_add(vector_scale(p[1].0, scale)),
                y.wrapping_add(vector_scale(p[1].1, scale)),
                color,
            ]
        })
        .collect()
}

/// Original 6b37 centered vector text calls, before viewport mapping.
#[doc(hidden)]
pub fn classic_vector_text_lines(
    models: &ClassicModels,
    x: i16,
    y: i16,
    color: i16,
    scale: i16,
    text: &[u8],
) -> Vec<[i16; 5]> {
    vector_text_positions(x, y, scale, text)
        .into_iter()
        .flat_map(|(character, cursor, top)| {
            classic_vector_glyph_lines(models, cursor, top, color, scale, character)
        })
        .collect()
}

pub(super) fn vector_text_positions(
    x: i16,
    y: i16,
    scale: i16,
    text: &[u8],
) -> Vec<(u8, i16, i16)> {
    let text = &text[..text.iter().position(|&b| b == 0).unwrap_or(text.len())];
    let advance = vector_scale(16, scale).wrapping_add(4).wrapping_sub(scale);
    let mut cursor = x.wrapping_sub((text.len() as i16).wrapping_mul(advance) >> 1);
    let top = y.wrapping_sub(advance >> 1);
    let mut positions = Vec::with_capacity(text.len());
    for &character in text {
        positions.push((character, cursor, top));
        cursor = cursor.wrapping_add(advance);
    }
    positions
}

pub(super) fn draw_classic_vector_lines(
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    lines: Vec<[i16; 5]>,
) {
    for [x1, y1, x2, y2, color] in lines {
        draw_direct_classic_line(x1, y1, x2, y2, ega_color(color as u8), vp, buffer);
    }
}

pub(super) fn draw_classic_text_calls(
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    models: Option<&ClassicModels>,
    calls: Vec<ClassicTextCall>,
) {
    for call in calls {
        if call.vector {
            if let Some(models) = models {
                draw_classic_vector_lines(
                    vp,
                    buffer,
                    classic_vector_text_lines(
                        models,
                        call.x,
                        call.y,
                        call.color,
                        call.centered,
                        call.text.as_bytes(),
                    ),
                );
                continue;
            }
            let (x, y, size) = (
                320.0 + f32::from(call.x) - call.text.len() as f32 * 10.0,
                175.0 + f32::from(call.y) + 7.0,
                20.0,
            );
            buffer.add_text(
                call.text,
                Point2D::new(x * vp.width / 640.0, y * vp.height / 350.0),
                size * vp.height / 350.0,
                ega_color(call.color as u8),
            );
        } else {
            let x = (320 + i32::from(call.x)).div_euclid(8) * 8
                - if call.centered != 0 {
                    (call.text.len().div_ceil(2) * 8) as i32
                } else {
                    0
                };
            buffer.add_classic_bitmap_text(
                call.text,
                Point2D::new(
                    x as f32 * vp.width / 640.0,
                    (175.0 + f32::from(call.y)) * vp.height / 350.0,
                ),
                vp.width / 640.0,
                vp.height / 350.0,
                ega_color(call.color as u8),
            );
        }
    }
}
