#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;
use netwars_spatial::{Enemy, Missile, Vec3};
use std::{
    fmt::Write as _,
    io::{BufRead, BufReader, Write as _},
    path::PathBuf,
    process::{Command, Stdio},
};

#[test]
#[ignore = "requires built Lean executable; run tools/ir/check.sh"]
fn hostile_missile_updates_and_launch_match_lean() {
    let mut lines = String::new();
    let mut expected = Vec::new();
    let mut check = |request: String| {
        expected.push(wire::process(&request).unwrap());
        writeln!(lines, "{request}").unwrap();
    };
    for kind in [1, 2] {
        for phase in [-1, 0, 1] {
            for age in [-1, 0, 5, 6, 63, 64] {
                for hp in [0, 1, 32] {
                    for x in [-50000, -500, 0, 500, 50000] {
                        let body = Missile {
                            active: kind,
                            phase,
                            visual_scale: age,
                            pos: Vec3 {
                                x: x * 65536,
                                y: 200 * 65536,
                                z: 4000 * 65536,
                            },
                            speed: 1600,
                            speed_limit: 1600,
                            turn_limit: if kind == 1 { 8 } else { 32 },
                            acceleration: if kind == 1 { 0 } else { 50 },
                            ..Missile::default()
                        };
                        let mut w = wire::missile_words(body);
                        w.extend([0, 0, 0, hp]);
                        check(format!("hostile_missile {}", wire::join(&w)));
                    }
                }
            }
        }
    }
    for kind in [1, 4] {
        for available in [0, 1] {
            for i in 0..80 {
                let previous = Missile {
                    pitch_rate: i - 40,
                    roll_rate: 40 - i,
                    ..Missile::default()
                };
                let source = Enemy {
                    active: kind,
                    pos: Vec3 {
                        x: i64::from(i) * 65536,
                        y: 0,
                        z: 0,
                    },
                    ..Enemy::default()
                };
                let mut w = wire::missile_words(previous);
                w.extend(wire::missile_words(source));
                w.push(available);
                check(format!("hostile_launch {}", wire::join(&w)));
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
    let writer = std::thread::spawn(move || stdin.write_all(lines.as_bytes()).unwrap());
    let actual: Vec<_> = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .collect::<Result<_, _>>()
        .unwrap();
    writer.join().unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(actual.len(), expected.len());
    for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(a, e, "request {i}");
    }
    println!("{} hostile-missile requests match Lean", actual.len());
}
