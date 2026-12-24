#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;
use netwars_spatial::{initial_linked_objects, Enemy};
use std::{
    fmt::Write as _,
    io::{BufRead, BufReader, Write as _},
    path::PathBuf,
    process::{Command, Stdio},
};

#[test]
#[ignore = "requires built Lean executable; run tools/ir/check.sh"]
fn linked_states_match_executable_lean_ir() {
    let mut requests = String::new();
    let mut expected = Vec::new();
    for phase in [-1, 0, 1, 2, 3, 4] {
        for owner_phase in [-1, 0, 1] {
            for i in 0..80 {
                let mut body = initial_linked_objects()[i % 6];
                body.phase = phase;
                body.visual_scale = [0, 62, 63, 64][i % 4];
                body.pitch_rate = i as i16 - 40;
                body.roll_rate = 40 - i as i16;
                body.speed = [-50, 0, 200, 700][i % 4];
                let owner = Enemy {
                    phase: owner_phase,
                    pos: netwars_spatial::Vec3 {
                        x: (i as i64 - 40) * 100 * 65536,
                        y: (40 - i as i64) * 50 * 65536,
                        z: 0,
                    },
                    speed: [-50, 0, 200, 700][i % 4],
                    ..Enemy::default()
                };
                let mut words = wire::missile_words(body);
                words.extend([0, 1000 * 65536, 0]);
                words.extend(wire::missile_words(owner));
                words.extend([0, 0, 0]);
                let line = format!("linked {}", wire::join(&words));
                expected.push(wire::process(&line).unwrap());
                writeln!(requests, "{line}").unwrap();
            }
        }
    }
    let exe =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../lean/.lake/build/bin/netwars_ir");
    let mut child = Command::new(exe)
        .arg("replay")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(requests.as_bytes()).unwrap());
    let actual: Vec<_> = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .collect::<Result<_, _>>()
        .unwrap();
    writer.join().unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(actual.len(), expected.len());
    for (i, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(actual, expected, "request {i}");
    }
    println!("{} linked-object requests match Lean", actual.len());
}
