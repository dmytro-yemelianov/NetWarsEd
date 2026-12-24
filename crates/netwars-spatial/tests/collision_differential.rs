#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;
use netwars_spatial::{
    begin_collision_tick, end_collision_tick, fighter_at, player_impact, step_pilot, Basis,
    CollisionState, Flight, Input, Vec3, IMPACT_VELOCITIES,
};
use std::{
    fmt::Write as _,
    io::{BufRead, BufReader, Write as _},
    path::PathBuf,
    process::{Command, Stdio},
};

fn pilot_request(s: Flight, c: CollisionState, flags: usize) -> String {
    let mut w = wire::flight_words(s);
    w.extend(wire::collision_words(c));
    w.extend((0..7).map(|b| ((flags >> b) & 1) as i64));
    format!("pilot {}", wire::join(&w))
}
#[test]
#[ignore = "requires built Lean executable; run tools/ir/check.sh"]
fn ram_tumble_and_rng_match_executable_lean_ir() {
    let mut requests = String::new();
    let mut expected = Vec::new();
    let mut check = |line: String| {
        expected.push(wire::process(&line).unwrap());
        writeln!(requests, "{line}").unwrap();
    };
    for lock in [-1, 0, 1, 48] {
        for (pitch, roll) in [(-48, 48), (9, -10)] {
            for flags in 0..128 {
                check(pilot_request(
                    Flight::default(),
                    CollisionState {
                        control_lock: lock,
                        pitch,
                        roll,
                        yaw: 11,
                        ..CollisionState::default()
                    },
                    flags,
                ));
            }
        }
    }
    for seed in 0..128 {
        let mut w = wire::flight_words(Flight::default());
        w.extend(wire::collision_words(CollisionState {
            rng: seed * 33554467,
            ..CollisionState::default()
        }));
        w.extend([i64::MIN, 4194304, i64::MAX]);
        check(format!("impact {}", wire::join(&w)));
    }
    for seed in 0..32 {
        let mut o = player_impact(
            &Flight::default(),
            CollisionState {
                rng: seed,
                ..CollisionState::default()
            },
            IMPACT_VELOCITIES[seed as usize % 4],
        );
        for tick in 0..50 {
            o.collision = begin_collision_tick(o.collision);
            let flags = (seed as usize * 17 + tick * 31) % 128;
            check(pilot_request(o.state, o.collision, flags));
            o = step_pilot(
                &o.state,
                o.collision,
                Input {
                    pitch_up: flags & 1 != 0,
                    pitch_down: flags & 2 != 0,
                    yaw_left: flags & 4 != 0,
                    yaw_right: flags & 8 != 0,
                    accelerate: flags & 16 != 0,
                    decelerate: flags & 32 != 0,
                    fire: flags & 64 != 0,
                },
            );
            o.collision = end_collision_tick(o.collision);
        }
    }
    for axis in 0..3 {
        for distance in [-129, -128, -127, 0, 127, 128, 129] {
            for immunity in [-1, 0, 1] {
                for shields in [0, 1, 32] {
                    for hp in [1, 2] {
                        let mut body = fighter_at(Vec3::default(), Basis::default());
                        body.speed = 0;
                        body.phase = 2;
                        let mut w = wire::missile_words(body);
                        w[axis] = distance * 65536;
                        w.extend(wire::flight_words(Flight::default()));
                        w.extend(wire::collision_words(CollisionState {
                            immunity,
                            ..CollisionState::default()
                        }));
                        w.extend([0, 0, 4194304, hp, shields, 4, 1]);
                        check(format!("ram {}", wire::join(&w)));
                    }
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
    println!("{} ram/tumble/RNG requests match Lean", actual.len());
}
