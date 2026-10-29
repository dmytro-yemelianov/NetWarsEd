use netwars_client::draw::{DrawCommand, RenderBuffer, Viewport};
use netwars_client::hud::{Hud, RadarZoom};
use netwars_ir::combat::{Ship as ShipSlot, State as GameState, Vec2};

#[test]
fn zoom_toggle_cycles_correctly() {
    let mut hud = Hud::new();
    assert_eq!(hud.zoom, RadarZoom::Normal);

    hud.zoom_in();
    assert_eq!(hud.zoom, RadarZoom::Close);
    hud.zoom_in();
    assert_eq!(hud.zoom, RadarZoom::Close); // Clamped at close

    hud.zoom_out();
    assert_eq!(hud.zoom, RadarZoom::Normal);
    hud.zoom_out();
    assert_eq!(hud.zoom, RadarZoom::Wide);
    hud.zoom_out();
    assert_eq!(hud.zoom, RadarZoom::Wide); // Clamped at wide
}

#[test]
fn enemy_directly_ahead_appears_at_top_of_radar() {
    let mut state = GameState::default();
    let vp = Viewport::new(800.0, 600.0);
    let hud = Hud::new();

    // Player 0 at (0, 0) facing East (heading = 0, along +X)
    state.ships[0] = ShipSlot {
        alive: true,
        generation: 1,
        pos: Vec2 { x: 0, y: 0 },
        vel: Vec2 { x: 0, y: 0 },
        heading: 0,
        cooldown: 0,
        hp: 4,
    };

    // Enemy Ship 1 directly ahead at (1000 * 65536, 0)
    state.ships[1] = ShipSlot {
        alive: true,
        generation: 1,
        pos: Vec2 {
            x: 1000 * 65536,
            y: 0,
        },
        vel: Vec2 { x: 0, y: 0 },
        heading: 0,
        cooldown: 0,
        hp: 4,
    };

    let mut buf = RenderBuffer::new();
    hud.render(&state, 0, &vp, &mut buf);

    // Radar center is at: (800 - 65 - 25, 600 - 65 - 25) = (710, 510)
    // Enemy directly ahead should be at (710, < 510)
    let enemy_blips: Vec<_> = buf
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCommand::Circle {
                center,
                radius,
                color,
                ..
            } if *radius == 3.0 => Some((*center, *color)),
            _ => None,
        })
        .collect();

    assert_eq!(enemy_blips.len(), 1);
    let (center, _) = enemy_blips[0];
    assert!((center.x - 710.0).abs() < 1.0);
    assert!(
        center.y < 510.0,
        "Enemy ahead must appear above radar center"
    );
}

#[test]
fn hud_renders_full_interface_commands() {
    let state = GameState::default();
    let vp = Viewport::new(1024.0, 768.0);
    let hud = Hud::new();
    let mut buf = RenderBuffer::new();

    hud.render(&state, 0, &vp, &mut buf);

    assert!(buf.total_commands() >= 10);
    assert!(buf.line_count() >= 6); // reticle lines + crosshair
}
