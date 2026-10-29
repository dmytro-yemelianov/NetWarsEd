//! Stateful text protocol for original menu transition comparisons.
use netwars_client::{
    classic_menu::ClassicMenu,
    postgame::PostGame,
    postgame_controls::{self, PostGameInput},
    spatial::FlightScene,
    spatial_controls::SteeringMode,
};
use std::io::{self, BufRead};

fn main() {
    let mut menu = ClassicMenu::default();
    let mut scene = FlightScene::mission();
    let mut steering = SteeringMode::Keyboard;
    let mut muted = false;
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        if line == "reset" {
            menu = ClassicMenu::default();
            scene = FlightScene::mission();
            steering = SteeringMode::Keyboard;
            muted = false;
            println!("reset");
            continue;
        }
        let words: Vec<i16> = line
            .split_whitespace()
            .map(|word| word.parse().unwrap())
            .collect();
        assert_eq!(words.len(), 4);
        let mut post = PostGame::opening();
        let result = postgame_controls::dispatch(
            &mut post,
            &mut menu,
            &PostGameInput {
                title_key: words[0],
                cursor: (words[1], words[2]),
                click: words[3] != 0,
                ..PostGameInput::default()
            },
        );
        postgame_controls::sync_settings(&mut scene, &mut steering, &mut muted, &menu, &result);
        let key = result.remaining_key.unwrap();
        let mut out = vec![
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
            out.extend(group.map(i16::from));
        }
        println!(
            "{}",
            out.iter().map(i16::to_string).collect::<Vec<_>>().join(" ")
        );
    }
}
