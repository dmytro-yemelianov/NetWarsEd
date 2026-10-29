#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;
use netwars_spatial::{fighter_at, step_fighter, Basis, Fighter, Vec3};
use std::{
    fmt::Write as _,
    io::{BufRead, BufReader, Write as _},
    path::PathBuf,
    process::{Command, Stdio},
};

#[test]
#[ignore = "requires built Lean executable; run tools/ir/check.sh"]
fn enemy_updates_and_hostile_hits_match_executable_lean_ir() {
    let mut requests = String::new();
    let mut expected = Vec::new();
    let mut check = |line: String| {
        expected.push(wire::process(&line).unwrap());
        writeln!(requests, "{line}").unwrap();
    };
    let mut seed = 0x4e575f414932u64;
    let mut rand = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for i in 0..96 {
        let pos = Vec3 {
            x: ((rand() % 32001) as i64 - 16000) * 65536,
            y: ((rand() % 32001) as i64 - 16000) * 65536,
            z: ((rand() % 32001) as i64 - 16000) * 65536,
        };
        let mut f = fighter_at(pos, Basis::default());
        for tick in 0..50 {
            let mut words = wire::missile_words(f);
            words.extend([0, 0, 0, tick, i64::from(i % 3 != 0)]);
            check(format!("fighter {}", wire::join(&words)));
            f = step_fighter(&f, Vec3::default(), tick as u16, i % 3 != 0).state;
        }
    }
    for phase in [-1, 0, 1, 2] {
        for scale in [-1, 0, 1, 2, 3, 4, 5, 63, 64] {
            for tick in [0, 1, 3, 4, 32767, 32768, 65535] {
                let f = Fighter {
                    phase,
                    visual_scale: scale,
                    ..fighter_at(
                        Vec3 {
                            x: 0,
                            y: 0,
                            z: 4500 * 65536,
                        },
                        Basis::default(),
                    )
                };
                let mut w = wire::missile_words(f);
                w.extend([0, 0, 0, tick, 1]);
                check(format!("fighter {}", wire::join(&w)));
            }
        }
    }
    let basis = [0, 0, 16384, 16384, 0, 0, 0, 16384, 0];
    for ttl in [0, 1, 2, 24] {
        for hp in [0, 1, 32] {
            for x in [-1025, -1024, -256, 0, 256, 1024, 1025] {
                for z in [-257, -256, 0, 256, 257] {
                    let mut w = vec![0, 0, 0];
                    w.extend(basis);
                    w.extend([ttl, x * 65536, 0, (1024 + z) * 65536, hp]);
                    check(format!("hostile {}", wire::join(&w)));
                }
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
    for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(a, e, "request {i}");
    }
    println!("{} fighter/hostile requests match Lean", actual.len());
}
