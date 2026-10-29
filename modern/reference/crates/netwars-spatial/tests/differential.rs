#[path = "support/wire.rs"]
mod wire;
use netwars_spatial::{step, Axis3, Flight, Input, Vec3};
use std::{
    fmt::Write as _,
    io::{BufRead, BufReader, Write as _},
    path::PathBuf,
    process::{Command, Stdio},
};

#[test]
#[ignore = "requires built Lean executable; run tools/ir/check.sh"]
fn complete_states_and_shots_match_executable_lean_ir() {
    let mut requests = String::new();
    let mut expected = Vec::new();
    let mut case = |s: &mut Flight, input: Input| {
        writeln!(requests, "{}", wire::request(s, input)).unwrap();
        let output = step(s, input);
        *s = output.state;
        expected.push(wire::response(output));
    };
    for mask in 0..128 {
        case(&mut Flight::default(), input_bits(mask));
    }
    let mut rng = 0x46_4c_49_47_48_54u64;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut s = Flight::default();
    for tick in 0..12000 {
        // Sustained controls include complete loops, inversion and reverse flight.
        let bits = if tick % 20 == 0 { next() } else { tick / 20 };
        case(&mut s, input_bits(bits));
    }
    for _ in 0..2048 {
        let axis = |v: u64| Axis3 {
            x: v as i16,
            y: (v >> 16) as i16,
            z: (v >> 32) as i16,
        };
        let mut s = Flight {
            pos: Vec3 {
                x: next() as i64,
                y: next() as i64,
                z: next() as i64,
            },
            vel: Vec3 {
                x: next() as i64,
                y: next() as i64,
                z: next() as i64,
            },
            basis: netwars_spatial::Basis {
                forward: axis(next()),
                right: axis(next()),
                up: axis(next()),
            },
            pitch_rate: next() as i16,
            yaw_rate: next() as i16,
            throttle: next() as i32,
            fire_gate: next() as i16,
        };
        case(&mut s, input_bits(next()));
    }
    let executable =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../lean/.lake/build/bin/netwars_ir");
    let mut child = Command::new(executable)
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
    println!("{} full flight states/shots match Lean", expected.len());
}
fn input_bits(b: u64) -> Input {
    Input {
        pitch_up: b & 1 != 0,
        pitch_down: b & 2 != 0,
        yaw_left: b & 4 != 0,
        yaw_right: b & 8 != 0,
        accelerate: b & 16 != 0,
        decelerate: b & 32 != 0,
        fire: b & 64 != 0,
    }
}
