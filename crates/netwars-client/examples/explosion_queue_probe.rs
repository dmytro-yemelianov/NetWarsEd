//! Compare explosion queues using directions loaded from a local verified image.
use netwars_client::{classic_models::ClassicModels, spatial::trace_explosion_queue};
use netwars_spatial::{Axis3, Basis, Flight, Vec3};
use std::{
    io::{self, BufRead},
    path::Path,
};

fn vec(words: &[i64], at: usize) -> Vec3 {
    Vec3 {
        x: words[at],
        y: words[at + 1],
        z: words[at + 2],
    }
}
fn axis(words: &[i64], at: usize) -> Axis3 {
    Axis3 {
        x: words[at].try_into().unwrap(),
        y: words[at + 1].try_into().unwrap(),
        z: words[at + 2].try_into().unwrap(),
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("expected verified unpacked image path")?;
    let models = ClassicModels::load(Path::new(&path))?;
    for line in io::stdin().lock().lines() {
        let words: Vec<i64> = line?
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        assert_eq!(words.len(), 17);
        let observer = Flight {
            pos: vec(&words, 0),
            basis: Basis {
                forward: axis(&words, 3),
                right: axis(&words, 6),
                up: axis(&words, 9),
            },
            ..Flight::default()
        };
        let faces = trace_explosion_queue(
            &observer,
            vec(&words, 12),
            words[15].try_into()?,
            &models.explosion_directions()[..usize::try_from(words[16])?],
        );
        let mut output = vec![faces.len().to_string()];
        for face in faces {
            output.extend([
                face.depth.to_string(),
                face.color.to_string(),
                face.points[0].0.to_string(),
                face.points[0].1.to_string(),
                face.points[1].0.to_string(),
            ]);
        }
        println!("{}", output.join(" "));
    }
    Ok(())
}
