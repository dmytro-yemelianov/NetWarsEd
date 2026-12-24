//! Macroquad menu rendering and input. Simulation lives in the generated core.
use crate::menu::{Action, Menu, Screen};
use macroquad::prelude::*;
use netwars_ir::combat::State;

fn panel() -> Rect {
    let width = (screen_width() - 32.0).clamp(240.0, 560.0);
    let height = (screen_height() - 32.0).clamp(360.0, 660.0);
    Rect::new(
        (screen_width() - width) * 0.5,
        (screen_height() - height) * 0.5,
        width,
        height,
    )
}

fn button_rect(index: usize, count: usize) -> Rect {
    let p = panel();
    let height = ((p.h - 230.0) / count.max(1) as f32).clamp(28.0, 47.0);
    let top = p.y + p.h - height * count as f32 - 56.0;
    Rect::new(
        p.x + 28.0,
        top + index as f32 * height,
        p.w - 56.0,
        height - 5.0,
    )
}

pub fn menu_action(
    menu: &mut Menu,
    replay: bool,
    can_resume: bool,
    previous_mouse: (f32, f32),
) -> Option<Action> {
    if menu.is_playing() {
        return None;
    }
    let items = menu.items(replay, can_resume);
    if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
        menu.navigate(-1, items.len());
    }
    if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
        menu.navigate(1, items.len());
    }
    let mouse = mouse_position();
    let moved = mouse != previous_mouse;
    for (i, (action, _)) in items.iter().enumerate() {
        if button_rect(i, items.len()).contains(vec2(mouse.0, mouse.1)) {
            if moved {
                menu.selected = i;
            }
            if is_mouse_button_pressed(MouseButton::Left) {
                menu.selected = i;
                return Some(*action);
            }
        }
    }
    menu.selected = menu.selected.min(items.len().saturating_sub(1));
    if matches!(items.get(menu.selected), Some((Action::Volume, _))) {
        if is_key_pressed(KeyCode::Left) {
            menu.adjust_volume(-1);
        }
        if is_key_pressed(KeyCode::Right) {
            menu.adjust_volume(1);
        }
    }
    if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
        return items.get(menu.selected).map(|(a, _)| *a);
    }
    None
}

fn text_centered(text: &str, y: f32, size: u16, color: Color) {
    let scale = (panel().w / 560.0).min(1.0);
    let size = ((size as f32 * scale) as u16).max(12);
    let m = measure_text(text, None, size, 1.0);
    draw_text(
        text,
        (screen_width() - m.width) * 0.5,
        y,
        size as f32,
        color,
    );
}

pub fn render_menu(menu: &Menu, state: &State, replay: bool, can_resume: bool) {
    if menu.is_playing() {
        return;
    }
    let p = panel();
    draw_rectangle(
        0.0,
        0.0,
        screen_width(),
        screen_height(),
        Color::new(0.0, 0.015, 0.025, 0.76),
    );
    draw_rectangle(p.x, p.y, p.w, p.h, Color::new(0.015, 0.035, 0.055, 0.97));
    draw_rectangle_lines(p.x, p.y, p.w, p.h, 1.0, Color::new(0.12, 0.5, 0.58, 0.9));
    draw_rectangle(p.x, p.y, 3.0, p.h, SKYBLUE);
    text_centered("N E T W A R S", p.y + 65.0, 44, WHITE);
    let label = match menu.screen {
        Screen::Title => "VECTOR ARENA / FOUR PILOTS",
        Screen::Paused => {
            if replay {
                "REPLAY PAUSED"
            } else {
                "MATCH PAUSED"
            }
        }
        Screen::Finished => {
            if replay {
                "REPLAY COMPLETE"
            } else {
                "ROUND COMPLETE"
            }
        }
        Screen::Controls => "FLIGHT CONTROLS",
        Screen::Playing => "",
    };
    text_centered(label, p.y + 96.0, 17, SKYBLUE);
    if menu.screen == Screen::Controls {
        let lines = [
            "W / UP         THRUST",
            "S / DOWN       BRAKE",
            "A D / ARROWS   TURN",
            "SPACE / ENTER  FIRE",
            "+ / -          RADAR ZOOM",
            "ESC            PAUSE / RESUME",
            "R              NEW MATCH / REWIND",
            "M              MUTE",
            "F5 / F6        SAVE / LOAD STATE",
            "F9             SAVE RECORDING",
        ];
        let spacing = ((p.h - 240.0) / lines.len() as f32).min(31.0);
        for (i, line) in lines.iter().enumerate() {
            draw_text(
                line,
                p.x + 30.0,
                p.y + 140.0 + i as f32 * spacing,
                (p.w / 560.0 * 18.0).max(12.0),
                LIGHTGRAY,
            );
        }
    } else if menu.screen == Screen::Finished {
        let winner = if replay {
            "RECORDED SESSION ENDED".to_string()
        } else {
            state.ships.iter().position(|s| s.alive).map_or_else(
                || "DRAW / ALL SHIPS LOST".into(),
                |i| format!("PLAYER {} SURVIVES", i + 1),
            )
        };
        text_centered(&winner, p.y + 133.0, 19, WHITE);
        let scores = state
            .scores
            .iter()
            .enumerate()
            .map(|(i, s)| format!("P{}  {}", i + 1, s))
            .collect::<Vec<_>>()
            .join("     ");
        text_centered(&scores, p.y + 161.0, 18, YELLOW);
    } else {
        text_centered("INERTIAL FLIGHT. ONE ARENA.", p.y + 143.0, 18, LIGHTGRAY);
        text_centered("Hold SPACE to fire / S to brake", p.y + 170.0, 16, GRAY);
    }
    let items = menu.items(replay, can_resume);
    for (i, (_, label)) in items.iter().enumerate() {
        let rect = button_rect(i, items.len());
        if i == menu.selected {
            draw_rectangle(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                Color::new(0.05, 0.18, 0.23, 1.0),
            );
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.0, SKYBLUE);
        }
        draw_text(
            label,
            rect.x + 14.0,
            rect.y + rect.h * 0.67,
            18.0,
            if i == menu.selected { WHITE } else { GRAY },
        );
        if matches!(items[i].0, Action::Volume) {
            let width = rect.w * 0.25;
            let x = rect.x + rect.w - width - 14.0;
            draw_rectangle(x, rect.y + rect.h * 0.5, width, 3.0, DARKGRAY);
            draw_rectangle(
                x,
                rect.y + rect.h * 0.5,
                width * f32::from(menu.volume) / 100.0,
                3.0,
                SKYBLUE,
            );
        }
    }
    text_centered(
        "UP/DOWN SELECT   ENTER CONFIRM   LEFT/RIGHT VOLUME",
        p.y + p.h - 20.0,
        12,
        GRAY,
    );
}
