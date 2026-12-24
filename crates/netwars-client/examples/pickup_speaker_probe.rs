//! Isolated mission pickup sound selectors, for the local DOS oracle.
use netwars_client::spatial::{FlightScene, SpeakerCue};
use netwars_spatial::{Enemy, Input};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let words: Vec<i16> = line
            .unwrap()
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        assert_eq!(words.len(), 2);
        let mut scene = FlightScene::mission();
        scene.shields = words[1];
        scene.pickup = Enemy {
            active: words[0],
            ..Enemy::default()
        };
        scene.tick(Input::default());
        let events = scene.take_speaker_events();
        let mut out = vec![events.len().to_string()];
        for event in events {
            out.push(
                match event {
                    SpeakerCue::Explosion => 0,
                    SpeakerCue::Damage => 1,
                    SpeakerCue::Pickup => 2,
                    SpeakerCue::Alert => 3,
                    SpeakerCue::Shot => 4,
                }
                .to_string(),
            );
        }
        println!("{}", out.join(" "));
    }
}
