use netwars_client::{
    spatial::{FlightScene, WeaponControls, DISPLAY_STEP},
    spatial_controls::{Button, ControlFrame, SteeringMode},
};
use netwars_spatial::Input;

fn down(pressed: bool) -> Button {
    Button {
        held: true,
        pressed,
    }
}

#[test]
fn real_gui_translation_drives_clicks_through_the_mission_clock() {
    let mut scene = FlightScene::practice();
    scene.tick(Input::default()); // Acquire the target before requesting a missile.
    let mut weapons = WeaponControls::default();
    let click = ControlFrame {
        left_mouse: down(true),
        right_mouse: down(true),
        ..ControlFrame::default()
    };
    click.sample_weapons(&mut weapons, false);
    assert_eq!(
        scene
            .frame_with_controls(DISPLAY_STEP / 2.0, |_| click.pilot_input(&mut weapons))
            .unwrap(),
        0
    );
    // Both buttons are released before the next simulation update.
    let released = ControlFrame::default();
    released.sample_weapons(&mut weapons, false);
    assert_eq!(
        scene
            .frame_with_controls(DISPLAY_STEP / 2.0, |_| released.pilot_input(&mut weapons))
            .unwrap(),
        1
    );
    assert_eq!(scene.missile_ammo, 15);
    assert!(scene.bullets.iter().any(|b| b.remaining > 0));
    scene
        .frame_with_controls(DISPLAY_STEP, |_| released.pilot_input(&mut weapons))
        .unwrap();
    assert_eq!(
        scene.missile_ammo, 15,
        "a single RMB press launches only once"
    );

    // A held acknowledgement cannot fire when the intro ends. Releasing Enter
    // does not suppress a fresh click on the independently released LMB.
    let acknowledgement = ControlFrame {
        enter: down(true),
        ..released
    };
    acknowledgement.sample_weapons(&mut weapons, true);
    let fire_after_intro = ControlFrame {
        enter: down(false),
        left_mouse: down(true),
        ..released
    };
    fire_after_intro.sample_weapons(&mut weapons, false);
    let input = fire_after_intro.pilot_input(&mut weapons);
    assert!(input.flight.fire);
    assert!(!input.missile);
}

#[test]
fn keyboard_and_mouse_translation_control_the_real_spatial_scene() {
    let mut scene = FlightScene::practice();
    let mut weapons = WeaponControls::default();
    let keys = ControlFrame {
        down: true,
        shift: true,
        ..ControlFrame::default()
    };
    for _ in 0..90 {
        keys.sample_weapons(&mut weapons, false);
        scene.tick_with_controls(keys.pilot_input(&mut weapons));
    }
    assert_ne!(
        scene.state.pos.y, 0,
        "pitch and thrust must produce vertical flight"
    );

    let mouse = ControlFrame {
        cursor: (800.0, 160.0),
        viewport: (1280.0, 700.0),
        ..ControlFrame::default()
    };
    assert_eq!(mouse.mouse_aim(SteeringMode::Keyboard), None);
    assert_eq!(mouse.mouse_aim(SteeringMode::Mouse), Some((400, 80)));
    assert_eq!(
        mouse.mouse_aim(SteeringMode::ReversedMouse),
        Some((400, 270))
    );
    let mut normal = FlightScene::mission();
    let mut reversed = FlightScene::mission();
    normal.set_mouse_aim(mouse.mouse_aim(SteeringMode::Mouse));
    reversed.set_mouse_aim(mouse.mouse_aim(SteeringMode::ReversedMouse));
    normal.tick(Input::default());
    reversed.tick(Input::default());
    assert_ne!(normal.state.pitch_rate, 0);
    assert_eq!(
        normal.state.pitch_rate.signum(),
        -reversed.state.pitch_rate.signum()
    );
    assert_eq!(normal.state.yaw_rate, reversed.state.yaw_rate);
}
