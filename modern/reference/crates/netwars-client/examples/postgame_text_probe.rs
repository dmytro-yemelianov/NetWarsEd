//! Postgame text calls for comparison with the original DOS routines.
use netwars_client::{
    postgame::{PostGame, PostGameScreen},
    spatial::postgame_text_calls,
};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<_> = line.split_whitespace().collect();
        let mut scores = [0i32; 10];
        let mut names = [[0u8; 4]; 10];
        for (i, name) in names.iter_mut().enumerate() {
            name[..3].fill(b'A' + i as u8);
        }
        let post = match words[0] {
            "title" => PostGame::opening(),
            "initial" => {
                let mut post = PostGame::new(Some(words[1].parse().unwrap()));
                if words[2] != "-" {
                    post.initials = words[2]
                        .as_bytes()
                        .chunks_exact(2)
                        .map(|b| u8::from_str_radix(std::str::from_utf8(b).unwrap(), 16).unwrap())
                        .collect();
                }
                post
            }
            "scores" => {
                for (slot, value) in scores.iter_mut().zip(&words[1..]) {
                    *slot = value.parse().unwrap();
                }
                PostGame::new(None)
            }
            "level" => {
                let mut post = PostGame::new(None);
                post.screen = PostGameScreen::SelectLevel;
                post
            }
            _ => panic!("unknown request"),
        };
        let calls = postgame_text_calls(&post, &scores, &names);
        let mut out = vec![calls.len().to_string()];
        for call in calls {
            out.extend(
                [
                    i32::from(call.vector),
                    i32::from(call.x),
                    i32::from(call.y),
                    i32::from(call.color),
                    i32::from(call.centered),
                    call.text.len() as i32,
                ]
                .map(|n| n.to_string()),
            );
            out.extend(call.text.bytes().map(|b| b.to_string()));
        }
        println!("{}", out.join(" "));
    }
}
