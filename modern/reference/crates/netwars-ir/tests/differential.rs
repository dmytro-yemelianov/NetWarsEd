//! Independent execution of the Lean IR and emitted Rust, including every field
//! and ordered event after each step. Run through tools/ir/check.sh.
#[path = "support/combat.rs"]
mod combat;
use netwars_ir::{step, Event, Input, State, StepError, Vec2};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn state_words(s: &State) -> String {
    let sh = s.ship;
    let mut out = format!(
        "{} {} {} {} {} {} {} {}",
        s.tick,
        u8::from(sh.alive),
        sh.pos.x,
        sh.pos.y,
        sh.vel.x,
        sh.vel.y,
        sh.heading,
        sh.cooldown
    );
    for p in s.projectiles {
        write!(
            out,
            " {} {} {} {} {} {}",
            u8::from(p.alive),
            p.pos.x,
            p.pos.y,
            p.vel.x,
            p.vel.y,
            p.ttl
        )
        .unwrap();
    }
    out
}

fn case(state: &mut State, input: Input, requests: &mut String, expected: &mut Vec<String>) {
    writeln!(
        requests,
        "step {} {} {} {}",
        state_words(state),
        input.turn,
        input.thrust,
        u8::from(input.fire)
    )
    .unwrap();
    let result = step(state, input);
    let mut events = Vec::new();
    let status = match result {
        Ok(log) => {
            for e in log.as_slice() {
                events.push(match e {
                    Event::Spawned(i) => format!("spawn:{i}"),
                    Event::Expired(i) => format!("expire:{i}"),
                    Event::Cooldown => "cooldown".into(),
                    Event::NoCapacity => "capacity".into(),
                    Event::None => panic!("unused event in active prefix"),
                });
            }
            "ok"
        }
        Err(StepError::InvalidTurn) => "err:turn",
        Err(StepError::InvalidThrust) => "err:thrust",
        Err(StepError::EventOverflow) => "err:events",
    };
    let mut answer = format!("{status} {} {}", state_words(state), events.len());
    for event in events {
        write!(answer, " {event}").unwrap();
    }
    expected.push(answer);
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 as u32
    }
    fn vec(&mut self) -> Vec2 {
        Vec2 {
            x: self.next() as i32,
            y: self.next() as i32,
        }
    }
}

#[test]
#[ignore = "requires the Lean reference executable; run tools/ir/check.sh"]
fn lean_and_generated_rust_agree_on_states_errors_and_ordered_events() {
    let executable = std::env::var_os("NETWARS_LEAN_IR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../lean/.lake/build/bin/netwars_ir")
        });
    let mut requests = String::new();
    let mut expected = Vec::new();

    // Exhaust every heading through both table implementations, independently
    // of the program-level motion tests below.
    for heading in 0..=u16::MAX {
        writeln!(requests, "trig {heading}").unwrap();
        expected.push(format!(
            "{} {}",
            netwars_kernel::bam::bam_sin(heading),
            netwars_kernel::bam::bam_cos(heading)
        ));
    }
    // Every sine-table bin and its boundary, with both signs of turning/thrust
    // projection and with an inherited negative velocity.
    for heading in (0..=u16::MAX).step_by(32) {
        let mut state = State::default();
        state.ship.heading = heading;
        state.ship.vel = Vec2 { x: -1, y: -65537 };
        case(
            &mut state,
            Input {
                turn: -1,
                thrust: 1023,
                fire: true,
            },
            &mut requests,
            &mut expected,
        );
    }
    let mut rng = Rng(0x4e45_5457_4152_5349);
    let mut replay = State::default();
    for tick in 0..10_000 {
        let input = Input {
            turn: (rng.next() % 4097) as i32 - 2048,
            thrust: (rng.next() % 1025) as i32,
            fire: tick % 3 != 0,
        };
        case(&mut replay, input, &mut requests, &mut expected);
    }
    // Arbitrary machine states exercise saturation, negative fixed-point
    // rounding, dead ships, TTL boundaries and fully occupied stores.
    for _ in 0..2048 {
        let mut state = State {
            tick: rng.next(),
            ..State::default()
        };
        state.ship.alive = rng.next() % 4 != 0;
        state.ship.pos = rng.vec();
        state.ship.vel = rng.vec();
        state.ship.heading = rng.next() as u16;
        state.ship.cooldown = (rng.next() % 12) as u16;
        for p in &mut state.projectiles {
            p.alive = rng.next() % 4 != 0;
            p.pos = rng.vec();
            p.vel = rng.vec();
            p.ttl = (rng.next() % 151) as u16;
        }
        let input = Input {
            turn: (rng.next() % 4097) as i32 - 2048,
            thrust: (rng.next() % 1025) as i32,
            fire: true,
        };
        case(&mut state, input, &mut requests, &mut expected);
    }
    for turn in [i32::MIN, -2049, -2048, -1, 0, 1, 2048, 2049, i32::MAX] {
        for thrust in [i32::MIN, -1, 0, 1024, 1025, i32::MAX] {
            let mut state = State {
                tick: u32::MAX,
                ..State::default()
            };
            state.ship.pos = Vec2 {
                x: i32::MAX,
                y: i32::MIN,
            };
            state.ship.vel = state.ship.pos;
            state.ship.heading = 65535;
            state.ship.cooldown = 1;
            for p in &mut state.projectiles {
                p.alive = true;
                p.ttl = 1;
                p.pos = state.ship.pos;
                p.vel = state.ship.vel;
            }
            case(
                &mut state,
                Input {
                    turn,
                    thrust,
                    fire: true,
                },
                &mut requests,
                &mut expected,
            );
        }
    }

    let mut child = Command::new(&executable)
        .arg("replay")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| {
            panic!(
                "cannot run {}: {e}; build with tools/ir/check.sh",
                executable.display()
            )
        });
    let mut stdin = child.stdin.take().unwrap();
    // Write concurrently: both request and response streams exceed pipe capacity.
    let writer = std::thread::spawn(move || stdin.write_all(requests.as_bytes()));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    assert!(
        output.status.success(),
        "Lean reference failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<_> = actual.lines().collect();
    assert_eq!(lines.len(), expected.len(), "reference response count");
    for (index, (actual, expected)) in lines.iter().zip(&expected).enumerate() {
        assert_eq!(actual, expected, "Lean/Rust mismatch at request {index}");
    }
    println!(
        "Compared {} requests: all 65,536 headings and 14,150 full state/event transitions.",
        expected.len()
    );
}
