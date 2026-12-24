use netwars_client::classic_menu::ClassicMenu;
use netwars_client::postgame::{PostGame, PostGameAction, PostGameScreen};
use netwars_client::spatial::FlightScene;

#[test]
fn single_player_menu_matches_consecutive_dos_events() {
    let mut menu = ClassicMenu::default();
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
        let key = menu.step(input[0], (input[1], input[2]), input[3] != 0);
        let mut actual = vec![
            key,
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
        assert_eq!(actual, expected, "event {}: {input:?}", count + 1);
        count += 1;
    }
    assert!(count >= 2500);
}

#[test]
fn start_game_from_menu_reaches_selected_mission() {
    let mut menu = ClassicMenu::default();
    let mut post = PostGame::opening();
    assert_eq!(menu.step(b'R' as i16, (320, 175), false), 0);
    assert_eq!(menu.step(13, (320, 175), false), 0);
    assert!(menu.wireframe);
    assert_eq!(menu.step(b'G' as i16, (320, 175), false), 0);
    let key = menu.step(13, (320, 175), false);
    assert_eq!(key, 13);
    assert_eq!(post.key(key), PostGameAction::None);
    assert_eq!(post.screen, PostGameScreen::SelectLevel);
    post.key(0x5000);
    post.key(0x5000);
    let PostGameAction::StartLevel(level) = post.key(13) else {
        panic!("menu did not start selected level");
    };
    let mut scene = FlightScene::mission();
    scene.set_wireframe(menu.wireframe);
    scene.restart_at_level(level);
    assert!(scene.wireframe());
    assert_eq!(scene.stage, 2);
    assert_eq!(scene.mission.unwrap().spawn.quotas, [8, 4, 2, 0]);
    assert_eq!(menu.step(b'R' as i16, (320, 175), false), 0);
    assert_eq!(menu.step(0x5000, (320, 175), false), 0);
    assert_eq!(menu.step(13, (320, 175), false), 0);
    scene.set_wireframe(menu.wireframe);
    assert!(!scene.wireframe());
}
