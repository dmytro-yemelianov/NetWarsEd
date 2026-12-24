//! Score and name insertion through the real mission death transition.
use netwars_client::spatial::FlightScene;
use netwars_spatial::Input;
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let words: Vec<i32> = line
            .unwrap()
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        assert_eq!(words.len(), 11);
        let mut scene = FlightScene::mission();
        scene.high_scores.copy_from_slice(&words[..10]);
        for (i, name) in scene.high_score_names.iter_mut().enumerate() {
            name[..3].fill(b'A' + i as u8);
        }
        scene.score = words[10];
        scene.shields = 0;
        scene.death_countdown = Some(0);
        scene.acknowledge_death();
        scene.tick(Input::default());
        let mut out: Vec<String> = scene.high_scores.iter().map(ToString::to_string).collect();
        out.push(scene.high_score_slot.map_or(-1, |n| n as i32).to_string());
        out.extend(
            scene
                .high_score_names
                .into_iter()
                .flatten()
                .map(|n| n.to_string()),
        );
        println!("{}", out.join(" "));
    }
}
