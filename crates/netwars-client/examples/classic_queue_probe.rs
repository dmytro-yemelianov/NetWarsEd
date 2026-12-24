//! Numeric face queue for a verified local DOS model image; no asset export.
use netwars_client::{
    classic_models::{ClassicModel, ClassicModels, Face, ModelKind},
    spatial::trace_classic_model_queue_mode,
};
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
fn basis(words: &[i64], at: usize) -> Basis {
    Basis {
        forward: axis(words, at),
        right: axis(words, at + 3),
        up: axis(words, at + 6),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("expected verified unpacked image path")?;
    let models = ClassicModels::load(Path::new(&path))?;
    let synthetic = ClassicModel {
        vertices: vec![
            [-100, -100, 0],
            [100, -100, 0],
            [100, 100, 0],
            [-100, 100, 0],
            [0, 0, 180],
        ],
        faces: [
            (4, vec![0, 1, 2, 3]),
            (5, vec![2, 1, 0]),
            (6, vec![0, 4, 1]),
            (7, vec![1, 4, 2]),
            (8, vec![2, 4, 3]),
            (9, vec![3, 4, 0]),
            (10, vec![0, 4]),
        ]
        .into_iter()
        .map(|(color, vertices)| Face { color, vertices })
        .collect(),
    };
    let kinds = [
        ModelKind::TypeOne,
        ModelKind::TypeTwo,
        ModelKind::TypeThree,
        ModelKind::TypeFour,
        ModelKind::TypeFourAttack,
        ModelKind::Linked,
        ModelKind::PlayerMissile,
        ModelKind::HostileMissileOne,
        ModelKind::HostileMissileTwo,
        ModelKind::Shield,
        ModelKind::Ammo,
        ModelKind::Boost,
        ModelKind::Gun,
    ];
    for line in io::stdin().lock().lines() {
        let words: Vec<i64> = line?
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let count: usize = words[12].try_into()?;
        assert_eq!(words.len(), 13 + count * 14);
        let observer = Flight {
            pos: vec(&words, 0),
            basis: basis(&words, 3),
            ..Flight::default()
        };
        let entries: Vec<_> = (0..count)
            .map(|i| {
                let at = 13 + i * 14;
                let kind: usize = words[at].try_into().unwrap();
                let model = if kind == kinds.len() {
                    &synthetic
                } else {
                    models.model(kinds[kind])
                };
                (
                    vec(&words, at + 1),
                    basis(&words, at + 4),
                    model,
                    words[at + 13].try_into().unwrap(),
                )
            })
            .collect();
        let faces = trace_classic_model_queue_mode(
            &observer,
            &entries,
            std::env::var_os("NETWARS_WIREFRAME").is_some(),
        );
        let mut output = vec![faces.len().to_string()];
        for face in faces {
            output.extend([
                face.depth.to_string(),
                face.color.to_string(),
                face.points.len().to_string(),
            ]);
            for (x, y) in face.points {
                output.extend([x.to_string(), y.to_string()]);
            }
        }
        println!("{}", output.join(" "));
    }
    Ok(())
}
