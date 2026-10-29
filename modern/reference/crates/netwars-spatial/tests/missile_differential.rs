#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;
use netwars_spatial::{launch_missile, step_missile, Flight, Missile, Target, Vec3};
use std::{
    fmt::Write as _,
    io::{BufRead, BufReader, Write as _},
    path::PathBuf,
    process::{Command, Stdio},
};

#[test]
#[ignore = "requires built Lean executable; run tools/ir/check.sh"]
fn missile_lifecycle_acquisition_and_launch_match_lean_ir() {
    let mut requests = String::new();
    let mut expected = Vec::new();
    let mut check = |line: String| {
        expected.push(wire::process(&line).unwrap());
        writeln!(requests, "{line}").unwrap();
    };
    let mut seed = 0x4d495353494c45u64;
    let mut rand = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for i in 0..1200 {
        let mut missile = launch_missile(
            &Flight::default(),
            &Missile::default(),
            16,
            true,
            true,
            Some(0),
        )
        .missile
        .unwrap();
        let target = Target {
            pos: Vec3 {
                x: (rand() % 20001) as i64 * 65536 - 10000 * 65536,
                y: (rand() % 20001) as i64 * 65536 - 10000 * 65536,
                z: (rand() % 20001) as i64 * 65536 - 10000 * 65536,
            },
            active: 1,
            phase: 0,
            hp: 32,
        };
        for tick in 0..6 {
            let target = if i % 3 == 0 && tick > 2 {
                Target {
                    phase: -1,
                    ..target
                }
            } else {
                target
            };
            check(wire::request(missile, target, Vec3::default()));
            missile = step_missile(&missile, target, Vec3::default()).state;
        }
    }
    let initial = wire::missile_words(Missile::default());
    let ship = [0, 0, 0, 0, 0, 16384, 16384, 0, 0, 0, 16384, 0];
    for ammo in [-32768, -1, 0, 1, 16, 32767] {
        for enabled in [0, 1] {
            for available in [0, 1] {
                for has_target in [0, 1] {
                    let mut w = initial.clone();
                    w.extend(ship);
                    w.extend([ammo, enabled, available, has_target]);
                    check(format!("launch {}", wire::join(&w)));
                }
            }
        }
    }
    for value in [
        i64::MIN,
        i64::MAX,
        -1073807360,
        -536870912,
        -65536,
        -1,
        0,
        1,
        65536,
        536870912,
        1073807360,
    ] {
        let mut w = ship.to_vec();
        w.extend([value, -1, value]);
        check(format!("contact {}", wire::join(&w)));
        check(format!("bullet {}", wire::join(&w)));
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
    for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(a, e, "request {i}");
    }
    println!(
        "{} missile/contact/launch requests match Lean",
        actual.len()
    );
}
