//! Encode a synthetic score table in the local compatibility format.
use netwars_client::scores::ScoreBoard;
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let scores: Vec<i32> = line
            .unwrap()
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        assert_eq!(scores.len(), 10);
        let mut board = ScoreBoard {
            scores: scores.try_into().unwrap(),
            names: [[0; 4]; 10],
        };
        for (i, name) in board.names.iter_mut().enumerate() {
            name[..3].fill(b'A' + i as u8);
        }
        assert_eq!(ScoreBoard::decode(&board.encode()).unwrap(), board);
        println!(
            "{}",
            board
                .encode()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
    }
}
