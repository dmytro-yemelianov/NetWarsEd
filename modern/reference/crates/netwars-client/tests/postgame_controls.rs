use netwars_client::{
    classic_menu::ClassicMenu,
    postgame::{PostGame, PostGameScreen},
    postgame_controls::{self, AppliedAction, PostGameInput},
    spatial::{FlightScene, WeaponControls},
    spatial_controls::SteeringMode,
};
use netwars_spatial::{setup_mission, Input};

fn click(x: i16, y: i16) -> PostGameInput<'static> {
    PostGameInput {
        cursor: (x, y),
        cursor_y: f32::from(y),
        click: true,
        ..PostGameInput::default()
    }
}

#[test]
fn gui_dispatch_matches_all_retained_original_menu_events() {
    let mut menu = ClassicMenu::default();
    let mut scene = FlightScene::mission();
    let mut steering = SteeringMode::Keyboard;
    let mut muted = false;
    let mut count = 0;
    for line in include_str!("fixtures/dos-classic-menu-v206.txt")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let (input, output) = line.split_once('\t').unwrap();
        let input: Vec<i16> = input
            .split_whitespace()
            .map(|word| word.parse().unwrap())
            .collect();
        let expected: Vec<i16> = output
            .split_whitespace()
            .map(|word| word.parse().unwrap())
            .collect();
        // The native fixture calls the menu routine for every event. Reset the
        // surrounding screen, while retaining the menu's state across events.
        let mut post = PostGame::opening();
        let result = postgame_controls::dispatch(
            &mut post,
            &mut menu,
            &PostGameInput {
                title_key: input[0],
                cursor: (input[1], input[2]),
                click: input[3] != 0,
                ..PostGameInput::default()
            },
        );
        postgame_controls::sync_settings(&mut scene, &mut steering, &mut muted, &menu, &result);
        let mut actual = vec![
            result.remaining_key.unwrap(),
            menu.open as i16,
            menu.group as i16,
            menu.item as i16,
            menu.mouse_enabled as i16,
            menu.mouse_reversed as i16,
            menu.sound_enabled as i16,
            menu.sound_aux as i16,
            menu.wireframe as i16,
        ];
        for group in menu.selected {
            actual.extend(group.map(i16::from));
        }
        assert_eq!(actual, expected, "DOS menu event {}", count + 1);
        assert_eq!(scene.wireframe(), menu.wireframe);
        assert_eq!(muted, !menu.sound_enabled);
        assert_eq!(
            steering,
            if !menu.mouse_enabled {
                SteeringMode::Keyboard
            } else if menu.mouse_reversed {
                SteeringMode::ReversedMouse
            } else {
                SteeringMode::Mouse
            }
        );
        count += 1;
    }
    assert!(count >= 2500);
}

#[test]
fn mouse_menu_settings_and_level_selection_reach_the_live_scene() {
    let mut scene = FlightScene::mission();
    let mut intro = false;
    let mut weapons = WeaponControls::default();
    let mut post = PostGame::opening();
    let mut menu = ClassicMenu::default();
    let mut steering = SteeringMode::Keyboard;
    let mut muted = false;
    for input in [
        click(90, 5),
        click(90, 41),
        click(240, 5),
        click(240, 17),
        click(180, 5),
        click(180, 17),
    ] {
        let result = postgame_controls::dispatch(&mut post, &mut menu, &input);
        postgame_controls::sync_settings(&mut scene, &mut steering, &mut muted, &menu, &result);
        assert!(!result.quit);
        assert_eq!(
            postgame_controls::apply(&mut scene, &mut intro, &mut weapons, result.action),
            AppliedAction::None
        );
    }
    assert_eq!(steering, SteeringMode::ReversedMouse);
    assert!(scene.wireframe());
    assert!(muted);

    let result = postgame_controls::dispatch(&mut post, &mut menu, &click(320, 175));
    assert_eq!(
        postgame_controls::apply(&mut scene, &mut intro, &mut weapons, result.action),
        AppliedAction::None
    );
    assert_eq!(post.screen, PostGameScreen::SelectLevel);
    let result = postgame_controls::dispatch(&mut post, &mut menu, &click(320, 160));
    assert_eq!(
        postgame_controls::apply(&mut scene, &mut intro, &mut weapons, result.action),
        AppliedAction::StartLevel
    );
    assert_eq!(scene.stage, 3);
    assert!(intro);
    assert_eq!(scene.mission, Some(setup_mission(3, 6)));
    assert!(
        scene.wireframe(),
        "restart preserves selected graphics mode"
    );
}

#[test]
fn keyboard_selector_and_high_score_actions_share_gui_dispatch() {
    let mut scene = FlightScene::mission();
    let mut intro = false;
    let mut weapons = WeaponControls::default();
    let mut post = PostGame::opening();
    let mut menu = ClassicMenu::default();
    for key in [b'G' as i16, 13] {
        let result = postgame_controls::dispatch(
            &mut post,
            &mut menu,
            &PostGameInput {
                title_key: key,
                cursor: (320, 175),
                ..PostGameInput::default()
            },
        );
        assert_eq!(
            postgame_controls::apply(&mut scene, &mut intro, &mut weapons, result.action),
            AppliedAction::None
        );
    }
    assert_eq!(post.screen, PostGameScreen::SelectLevel);
    let down = PostGameInput {
        down: true,
        ..PostGameInput::default()
    };
    for _ in 0..2 {
        postgame_controls::dispatch(&mut post, &mut menu, &down);
    }
    let result = postgame_controls::dispatch(
        &mut post,
        &mut menu,
        &PostGameInput {
            enter: true,
            ..PostGameInput::default()
        },
    );
    assert_eq!(
        postgame_controls::apply(&mut scene, &mut intro, &mut weapons, result.action),
        AppliedAction::StartLevel
    );
    assert_eq!(scene.stage, 2);
    assert!(intro);

    scene.score = 2000;
    scene.shields = 0;
    scene.death_countdown = Some(0);
    scene.tick(Input::default());
    assert!(scene.game_over);
    let slot = scene.high_score_slot.expect("qualifying score");
    let mut post = PostGame::after_game(Some(slot), PostGameScreen::Title);
    let letters = ['X', 'Y', 'Z'];
    let result = postgame_controls::dispatch(
        &mut post,
        &mut menu,
        &PostGameInput {
            characters: &letters,
            ..PostGameInput::default()
        },
    );
    assert_eq!(
        postgame_controls::apply(&mut scene, &mut intro, &mut weapons, result.action),
        AppliedAction::None
    );
    let result = postgame_controls::dispatch(
        &mut post,
        &mut menu,
        &PostGameInput {
            edit_key: Some(13),
            ..PostGameInput::default()
        },
    );
    assert_eq!(
        postgame_controls::apply(&mut scene, &mut intro, &mut weapons, result.action),
        AppliedAction::SaveScores
    );
    assert_eq!(scene.high_score_names[slot], *b"XYZ\0");
    assert_eq!(post.screen, PostGameScreen::Scores);
}
