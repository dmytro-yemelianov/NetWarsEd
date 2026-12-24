use netwars_ir::combat::*;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn words(s: &State) -> String {
    let mut out = s.tick.to_string();
    for score in s.scores {
        write!(out, " {score}").unwrap();
    }
    for sh in s.ships {
        write!(
            out,
            " {} {} {} {} {} {} {} {} {}",
            u8::from(sh.alive),
            sh.generation,
            sh.pos.x,
            sh.pos.y,
            sh.vel.x,
            sh.vel.y,
            sh.heading,
            sh.cooldown,
            sh.hp
        )
        .unwrap();
    }
    for p in s.projectiles {
        write!(
            out,
            " {} {} {} {} {} {} {} {} {}",
            u8::from(p.alive),
            p.generation,
            p.pos.x,
            p.pos.y,
            p.vel.x,
            p.vel.y,
            p.ttl,
            p.owner.slot.get(),
            p.owner.generation
        )
        .unwrap();
    }
    out
}

fn owner(h: ShipHandle) -> String {
    format!("{}:{}", h.slot.get(), h.generation)
}
fn projectile(h: ProjectileHandle) -> String {
    format!("{}:{}", h.slot, h.generation)
}
fn event(e: Event) -> String {
    match e {
        Event::None => panic!("unused event in active event prefix"),
        Event::Spawned {
            owner: o,
            projectile: p,
        } => format!("spawn:{}:{}", owner(o), projectile(p)),
        Event::Expired(p) => format!("expire:{}", projectile(p)),
        Event::Cooldown(s) => format!("cooldown:{}", owner(s)),
        Event::NoCapacity(s) => format!("capacity:{}", owner(s)),
        Event::Hit {
            projectile: p,
            target,
        } => format!("hit:{}:{}", projectile(p), owner(target)),
        Event::Destroyed(s) => format!("destroy:{}", owner(s)),
        Event::ScoreChanged { player, score } => format!("score:{}:{score}", player.get()),
    }
}

fn response(state: &State, result: Result<Vec<String>, StepError>) -> String {
    match result {
        Ok(events) => {
            let mut out = format!("ok {} {}", words(state), events.len());
            for e in events {
                write!(out, " {e}").unwrap();
            }
            out
        }
        Err(e) => {
            let name = match e {
                StepError::InvalidTurn => "turn",
                StepError::InvalidThrust => "thrust",
                StepError::EventOverflow => "events",
                StepError::Occupied => "occupied",
                StepError::GenerationExhausted => "generation",
                StepError::InvalidSlot => "slot",
            };
            format!("err:{name} {} 0", words(state))
        }
    }
}

fn step_case(
    state: &mut State,
    input: &JointInput,
    requests: &mut String,
    expected: &mut Vec<String>,
) {
    step_case_for(Ruleset::ArenaV2, state, input, requests, expected);
}

fn step_case_for(
    ruleset: Ruleset,
    state: &mut State,
    input: &JointInput,
    requests: &mut String,
    expected: &mut Vec<String>,
) {
    let command = if ruleset == Ruleset::LegacyV1 {
        "combat-v1"
    } else {
        "combat"
    };
    write!(requests, "{command} {}", words(state)).unwrap();
    for i in input.ships {
        write!(requests, " {} {} {}", i.turn, i.thrust, u8::from(i.fire)).unwrap();
        if ruleset == Ruleset::ArenaV2 {
            write!(requests, " {}", u8::from(i.brake)).unwrap();
        }
    }
    requests.push('\n');
    let result = step_for(ruleset, state, input)
        .map(|events| events.as_slice().iter().copied().map(event).collect());
    expected.push(response(state, result));
}

fn spawn_case(
    state: &mut State,
    slot: usize,
    pos: Vec2,
    heading: u16,
    requests: &mut String,
    expected: &mut Vec<String>,
) {
    writeln!(
        requests,
        "spawn {} {} {} {} {}",
        words(state),
        slot,
        pos.x,
        pos.y,
        heading
    )
    .unwrap();
    let result = spawn_ship(state, slot, pos, heading).map(|_| vec![]);
    expected.push(response(state, result));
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
#[ignore = "requires Lean; run tools/ir/check.sh"]
fn combat_and_spawn_match_lean_including_all_fields_and_events() {
    let mut requests = String::new();
    let mut expected = Vec::new();
    let mut rng = Rng(0x434f_4d42_4154_4952);
    let mut state = State::default();
    for tick in 0..10_000 {
        if tick % 500 == 0 {
            state = State::default();
            for i in 0..MAX_SHIPS {
                spawn_case(
                    &mut state,
                    i,
                    Vec2 {
                        x: (i as i32 - 2) * 500 * 65536,
                        y: 0,
                    },
                    (i as u16).wrapping_mul(16384),
                    &mut requests,
                    &mut expected,
                );
            }
        }
        let mut input = JointInput::default();
        for i in &mut input.ships {
            i.turn = (rng.next() % 4097) as i32 - 2048;
            i.thrust = (rng.next() % 1025) as i32;
            i.fire = rng.next() % 3 != 0;
            i.brake = rng.next() % 7 == 0;
        }
        step_case(&mut state, &input, &mut requests, &mut expected);
    }
    // Dense combat and arbitrary machine states, not only reachable happy paths.
    for n in 0..2048 {
        let mut state = State {
            tick: rng.next(),
            ..State::default()
        };
        for (i, ship) in state.ships.iter_mut().enumerate() {
            ship.alive = rng.next() % 5 != 0;
            ship.generation = rng.next();
            ship.pos = if n % 2 == 0 {
                Vec2 {
                    x: (i as i32) * 32 * 65536,
                    y: 0,
                }
            } else {
                rng.vec()
            };
            ship.vel = if n % 2 == 0 {
                Vec2::default()
            } else {
                rng.vec()
            };
            ship.heading = rng.next() as u16;
            ship.cooldown = (rng.next() % 12) as u16;
            ship.hp = [i32::MIN, 0, 1, 4, i32::MAX][rng.next() as usize % 5];
            state.scores[i] = [i32::MIN, 0, i32::MAX][rng.next() as usize % 3];
        }
        for p in &mut state.projectiles {
            let slot = (rng.next() % MAX_SHIPS as u32) as usize;
            p.alive = rng.next() % 4 != 0;
            p.generation = rng.next();
            p.pos = if n % 2 == 0 {
                state.ships[slot].pos
            } else {
                rng.vec()
            };
            p.vel = if n % 2 == 0 {
                Vec2::default()
            } else {
                rng.vec()
            };
            p.ttl = (rng.next() % 151) as u16;
            p.owner = ShipHandle {
                slot: ShipIndex::new(slot).unwrap(),
                generation: state.ships[slot].generation,
            };
        }
        let input = JointInput {
            ships: [ShipInput {
                turn: -1,
                thrust: 17,
                fire: true,
                brake: n % 3 == 0,
            }; MAX_SHIPS],
        };
        step_case(&mut state, &input, &mut requests, &mut expected);
    }
    for i in 0..MAX_SHIPS {
        for generation in [0, 65535, 65536, u32::MAX - 1, u32::MAX] {
            let mut state = State::default();
            state.ships[i].generation = generation;
            state.scores[i] = 42;
            spawn_case(
                &mut state,
                i,
                Vec2 {
                    x: i32::MIN,
                    y: i32::MAX,
                },
                65535,
                &mut requests,
                &mut expected,
            );
            spawn_case(
                &mut state,
                i,
                Vec2::default(),
                0,
                &mut requests,
                &mut expected,
            );
        }
    }
    for turn in [i32::MIN, -2049, -2048, -1, 0, 1, 2048, 2049, i32::MAX] {
        for thrust in [i32::MIN, -1, 0, 1024, 1025, i32::MAX] {
            for bad_slot in 0..MAX_SHIPS {
                let mut state = State {
                    tick: u32::MAX,
                    ..State::default()
                };
                for i in 0..MAX_SHIPS {
                    spawn_ship(&mut state, i, Vec2::default(), 65535).unwrap();
                }
                for p in &mut state.projectiles {
                    p.alive = true;
                    p.ttl = 1;
                    p.generation = u32::MAX;
                }
                let mut input = JointInput {
                    ships: [ShipInput {
                        turn: 0,
                        thrust: 0,
                        fire: true,
                        brake: false,
                    }; MAX_SHIPS],
                };
                input.ships[bad_slot] = ShipInput {
                    turn,
                    thrust,
                    fire: true,
                    brake: false,
                };
                step_case(&mut state, &input, &mut requests, &mut expected);
            }
        }
    }
    // Explicit terminal counter states and retired projectile slots.
    let mut state = State::default();
    for i in 0..MAX_SHIPS {
        spawn_ship(&mut state, i, Vec2::default(), 0).unwrap();
    }
    for p in &mut state.projectiles {
        p.generation = u32::MAX;
    }
    step_case(
        &mut state,
        &JointInput {
            ships: [ShipInput {
                fire: true,
                ..ShipInput::default()
            }; MAX_SHIPS],
        },
        &mut requests,
        &mut expected,
    );

    // The retained v1 AST has an independent interpreter too. Exercise signed
    // extremes and legacy saturation separately from arena normalization.
    for n in 0..1024 {
        let mut state = State::default();
        for slot in 0..MAX_SHIPS {
            legacy_v1::spawn_ship(&mut state, slot, rng.vec(), rng.next() as u16).unwrap();
            state.ships[slot].vel = rng.vec();
        }
        let input = JointInput {
            ships: [ShipInput {
                turn: (n % 4097) - 2048,
                thrust: n % 1025,
                fire: n % 3 != 0,
                brake: true,
            }; MAX_SHIPS],
        };
        step_case_for(
            Ruleset::LegacyV1,
            &mut state,
            &input,
            &mut requests,
            &mut expected,
        );
    }

    let executable = std::env::var_os("NETWARS_LEAN_IR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../lean/.lake/build/bin/netwars_ir")
        });
    let mut child = Command::new(executable)
        .arg("replay")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("build Lean using tools/ir/check.sh");
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(requests.as_bytes()));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    assert!(
        output.status.success(),
        "Lean failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<_> = actual.lines().collect();
    assert_eq!(lines.len(), expected.len());
    for (i, (a, b)) in lines.iter().zip(&expected).enumerate() {
        assert_eq!(a, b, "combat/spawn mismatch at request {i}");
    }
    println!(
        "Compared {} four-player combat/spawn requests, including full states and ordered events.",
        expected.len()
    );
}
