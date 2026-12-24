#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;
use netwars_spatial::{guard_at, step_guard, Basis, Guard, Vec3};
use std::{
    fmt::Write as _,
    io::{BufRead, BufReader, Write as _},
    path::PathBuf,
    process::{Command, Stdio},
};

fn request(g: Guard, player: Vec3, tick: u16, free: bool, waypoint: Vec3) -> String {
    let mut w = wire::missile_words(g);
    w.extend([
        player.x,
        player.y,
        player.z,
        i64::from(tick),
        i64::from(free),
        waypoint.x,
        waypoint.y,
        waypoint.z,
    ]);
    format!("guard {}", wire::join(&w))
}
#[test]
#[ignore = "requires built Lean executable; run tools/ir/check.sh"]
fn waypoint_braking_and_guard_fire_match_executable_lean_ir() {
    let mut requests = String::new();
    let mut expected = Vec::new();
    let mut check = |line: String| {
        expected.push(wire::process(&line).unwrap());
        writeln!(requests, "{line}").unwrap();
    };
    let mut seed = 0x4755415244u64;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        ((seed % 40001) as i64 - 20000) * 65536
    };
    for i in 0..80 {
        let mut g = guard_at(
            Vec3 {
                x: rnd(),
                y: rnd(),
                z: rnd(),
            },
            Basis::default(),
        );
        g.phase = i % 2;
        let player = Vec3 {
            x: rnd(),
            y: rnd(),
            z: rnd(),
        };
        let waypoint = Vec3 {
            x: rnd(),
            y: rnd(),
            z: rnd(),
        };
        for tick in 0..60 {
            let tick = (i as u16).wrapping_mul(655).wrapping_add(tick);
            check(request(g, player, tick, i % 3 != 0, waypoint));
            g = step_guard(&g, player, tick, i % 3 != 0, waypoint).state;
        }
    }
    for phase in [-1, 0, 1, 2] {
        for speed in [-32768, -100, -50, 0, 1, 50, 100, 1100, 32767] {
            for tick in [0, 1, 2, 32768, 65535] {
                for free in [false, true] {
                    let mut g = guard_at(Vec3::default(), Basis::default());
                    g.phase = phase;
                    g.speed = speed;
                    check(request(
                        g,
                        Vec3 {
                            x: 0,
                            y: 0,
                            z: 4000 * 65536,
                        },
                        tick,
                        free,
                        Vec3::default(),
                    ));
                }
            }
        }
    }
    for x in [-257, -256, -255, 0, 255, 256, 257] {
        for y in [-256, 0, 256] {
            check(request(
                guard_at(Vec3::default(), Basis::default()),
                Vec3::default(),
                1,
                true,
                Vec3 {
                    x: x * 65536,
                    y: y * 65536,
                    z: 8192 * 65536,
                },
            ));
        }
    }
    for value in [i64::MIN, i64::MAX, -1, 0, 1] {
        check(request(
            guard_at(
                Vec3 {
                    x: value,
                    y: 0,
                    z: value,
                },
                Basis::default(),
            ),
            Vec3::default(),
            65535,
            true,
            Vec3::default(),
        ));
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
    println!("{} guard requests match Lean", actual.len());
}
