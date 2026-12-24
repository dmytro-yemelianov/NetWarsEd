//! Calls for the original intro/interstage text oracle.
use netwars_client::spatial::{interstage_texts, stage_intro_texts};
use netwars_spatial::finish_stage;
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<_> = line.split_whitespace().collect();
        let num = |i: usize| words[i].parse::<i32>().unwrap();
        let calls = match words[0] {
            "intro" => stage_intro_texts(
                num(1) as i16,
                [num(2) as i16, num(3) as i16, num(4) as i16, num(5) as i16],
                num(6) as i16,
            ),
            "inter" => {
                let stage = num(1) as i16;
                let linked = num(2) as i16;
                let score = finish_stage(stage, linked, num(3), 32).score;
                interstage_texts(stage, linked, score)
            }
            _ => panic!("unknown mode"),
        };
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
                .map(|v| v.to_string()),
            );
            out.extend(call.text.bytes().map(|v| v.to_string()));
        }
        println!("{}", out.join(" "));
    }
}
