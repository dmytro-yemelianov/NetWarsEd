//! Single-channel selector/interrupt sequences for the local DOS oracle.
use netwars_client::{audio::PcSpeaker, classic_models::local_models, spatial::SpeakerCue};
use std::io::{self, BufRead};
fn main() {
    let models = local_models().expect("verified local DOS image required");
    let mut speaker = PcSpeaker::new(models.speaker_tables().clone());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<_> = line.split_whitespace().collect();
        match words[0] {
            "r" => speaker.reset(),
            "t" => {
                speaker.interrupt();
            }
            "s" => {
                let cue = match words[1] {
                    "0" => SpeakerCue::Explosion,
                    "1" => SpeakerCue::Damage,
                    "2" => SpeakerCue::Pickup,
                    "3" => SpeakerCue::Alert,
                    "4" => SpeakerCue::Shot,
                    _ => panic!("bad cue"),
                };
                speaker.select(cue, words[2] == "1", words[3].parse().unwrap());
            }
            _ => panic!("unknown request"),
        }
        println!(
            "{} {} {} {} {}",
            speaker.remaining,
            speaker.selected.map_or(-1, |n| n as i32),
            speaker.next,
            i32::from(speaker.current.is_some()),
            speaker.current.unwrap_or(0)
        );
    }
}
