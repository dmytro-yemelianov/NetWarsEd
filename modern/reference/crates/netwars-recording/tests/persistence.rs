use netwars_ir::combat::*;
use netwars_recording::{
    read_replay, read_snapshot,
    replay::{Action, Outcome, Player, Recorder, Replay, MAX_RECORDS},
    save_replay, save_snapshot, snapshot, state_digest, Error,
};
use sha2::{Digest as _, Sha256};

const HEADER: usize = 42;
const STATE: usize = 1928;
const FIRST_RECORD: usize = HEADER + STATE + 4;

fn arena() -> State {
    let mut state = State::default();
    for i in 0..MAX_SHIPS {
        spawn_ship(
            &mut state,
            i,
            Vec2 {
                x: (i as i32 - 2) * 500 * 65536,
                y: 0,
            },
            (i as u16).wrapping_mul(16384),
        )
        .unwrap();
    }
    state
}

fn input(tick: u32) -> JointInput {
    let mut joint = JointInput::default();
    for (i, input) in joint.ships.iter_mut().enumerate() {
        *input = ShipInput {
            turn: ((tick * 17 + i as u32 * 31) % 4097) as i32 - 2048,
            thrust: ((tick * 13 + i as u32 * 19) % 1025) as i32,
            fire: tick % 3 != 0,
            brake: tick % 17 < 3,
        };
    }
    joint
}

fn recording(count: u32) -> Replay {
    let mut recorder = Recorder::new(arena()).unwrap();
    for t in 0..count {
        recorder.apply(Action::Step(input(t))).unwrap();
    }
    recorder.finish()
}

fn reseal(bytes: &mut Vec<u8>) {
    bytes.truncate(bytes.len() - 32);
    bytes.extend(Sha256::digest(bytes.as_slice()));
}

#[test]
fn snapshot_roundtrips_every_field_including_dead_slots_and_historical_owners() {
    let mut state = arena();
    state.tick = u32::MAX;
    state.scores = [i32::MAX, 17, 9, 3];
    state.ships[0].pos = Vec2 {
        x: i32::MIN,
        y: i32::MAX,
    };
    state.ships[0].vel = Vec2 { x: -65537, y: 1 };
    step(
        &mut state,
        &JointInput {
            ships: [ShipInput {
                fire: true,
                ..ShipInput::default()
            }; MAX_SHIPS],
        },
    )
    .unwrap();
    state.ships[0].alive = false;
    state.projectiles[MAX_PROJECTILES - 1].generation = u32::MAX;
    let bytes = snapshot::encode(&state).unwrap();
    assert_eq!(bytes.len(), snapshot::SNAPSHOT_BYTES);
    assert_eq!(bytes.len(), HEADER + STATE + 32);
    assert_eq!(snapshot::decode(&bytes).unwrap(), state);
    assert_eq!(
        snapshot::encode(&snapshot::decode(&bytes).unwrap()).unwrap(),
        bytes
    );
}

#[test]
fn snapshots_reject_truncation_trailing_bytes_and_corruption() {
    let bytes = snapshot::encode(&arena()).unwrap();
    for len in 0..bytes.len() {
        assert!(
            snapshot::decode(&bytes[..len]).is_err(),
            "accepted prefix {len}"
        );
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(snapshot::decode(&trailing).is_err());
    let mut corrupt = bytes;
    corrupt[100] ^= 1;
    assert!(matches!(
        snapshot::decode(&corrupt),
        Err(Error::ChecksumMismatch)
    ));
}

#[test]
fn incompatible_headers_and_invalid_state_encodings_are_rejected() {
    let bytes = snapshot::encode(&arena()).unwrap();
    let mut bad = bytes.clone();
    bad[8..10].copy_from_slice(&2u16.to_le_bytes());
    reseal(&mut bad);
    assert!(matches!(
        snapshot::decode(&bad),
        Err(Error::UnsupportedVersion(2))
    ));
    let mut bad = bytes.clone();
    bad[10] ^= 1;
    reseal(&mut bad);
    assert!(matches!(
        snapshot::decode(&bad),
        Err(Error::ProfileMismatch { .. })
    ));
    let mut bad = bytes.clone();
    bad[0] ^= 1;
    reseal(&mut bad);
    assert!(matches!(
        snapshot::decode(&bad),
        Err(Error::Format("wrong magic"))
    ));
    let mut bad = bytes.clone();
    bad[HEADER + 4 + MAX_SHIPS * 4] = 2;
    reseal(&mut bad);
    assert!(matches!(
        snapshot::decode(&bad),
        Err(Error::Format("noncanonical boolean"))
    ));
    let mut bad = bytes.clone();
    bad[HEADER + 4 + MAX_SHIPS * 33 + 23] = MAX_SHIPS as u8;
    reseal(&mut bad);
    assert!(matches!(
        snapshot::decode(&bad),
        Err(Error::Format("player slot out of range"))
    ));
    let mut bad = bytes;
    let ttl = HEADER + 4 + MAX_SHIPS * 33 + 21;
    bad[ttl..ttl + 2].copy_from_slice(&u16::MAX.to_le_bytes());
    reseal(&mut bad);
    assert!(matches!(
        snapshot::decode(&bad),
        Err(Error::InvalidState(_))
    ));
}

#[test]
fn checkpoint_resume_matches_the_entire_remaining_input_trace() {
    let replay = recording(1000);
    let mut player = Player::new(&replay);
    player.seek(437).unwrap();
    let checkpoint = snapshot::decode(&snapshot::encode(player.state()).unwrap()).unwrap();
    let mut resumed = Recorder::new(checkpoint).unwrap();
    for record in &replay.records()[437..] {
        assert_eq!(
            resumed.apply(record.action.clone()).unwrap(),
            record.outcome
        );
        assert_eq!(state_digest(resumed.state()), record.state_digest);
    }
    assert_eq!(resumed.state(), replay.final_state());
    let bytes = resumed.finish().encode().unwrap();
    assert_eq!(
        Replay::decode(&bytes).unwrap().verify().unwrap(),
        *replay.final_state()
    );
    player.seek(replay.records().len()).unwrap();
    assert_eq!(player.state(), replay.final_state());
    player.rewind();
    assert_eq!(player.state(), replay.initial());
    assert!(player.seek(replay.records().len() + 1).is_err());
    assert_eq!(player.cursor(), 0);
}

#[test]
fn spawn_rejections_resets_and_tick_wrap_are_recorded_explicitly() {
    let mut recorder = Recorder::new(State::default()).unwrap();
    let spawn = Action::Spawn {
        slot: 2,
        pos: Vec2::default(),
        heading: 65535,
    };
    assert!(matches!(
        recorder.apply(spawn.clone()).unwrap(),
        Outcome::Spawn(_)
    ));
    assert_eq!(
        recorder.apply(spawn).unwrap(),
        Outcome::Rejected(StepError::Occupied)
    );
    assert_eq!(
        recorder
            .apply(Action::Spawn {
                slot: 4,
                pos: Vec2::default(),
                heading: 0
            })
            .unwrap(),
        Outcome::Rejected(StepError::InvalidSlot)
    );
    let mut invalid = JointInput::default();
    invalid.ships[3].turn = i32::MAX;
    assert_eq!(
        recorder.apply(Action::Step(invalid)).unwrap(),
        Outcome::Rejected(StepError::InvalidTurn)
    );
    let replacement = State {
        tick: u32::MAX,
        ..State::default()
    };
    recorder
        .apply(Action::Reset(Box::new(replacement)))
        .unwrap();
    recorder.apply(Action::Step(JointInput::default())).unwrap();
    assert_eq!(recorder.state().tick, 0);
    let replay = recorder.finish();
    let encoded = replay.encode().unwrap();
    let decoded = Replay::decode(&encoded).unwrap();
    assert_eq!(decoded.records(), replay.records());
    assert_eq!(decoded.verify().unwrap(), *replay.final_state());
    assert_eq!(decoded.encode().unwrap(), encoded);
}

#[test]
fn first_divergence_does_not_advance_the_player() {
    let mut recorder = Recorder::new(State::default()).unwrap();
    recorder.apply(Action::Step(JointInput::default())).unwrap();
    let bytes = recorder.finish().encode().unwrap();
    let mut bad = bytes.clone();
    // Step action = 41 bytes; an empty successful outcome = 3 bytes.
    bad[FIRST_RECORD + 41 + 3] ^= 1;
    reseal(&mut bad);
    let replay = Replay::decode(&bad).unwrap();
    let mut player = Player::new(&replay);
    assert!(matches!(
        player.advance(),
        Err(Error::Divergence { record: 1, .. })
    ));
    assert_eq!(player.cursor(), 0);
    assert_eq!(player.state(), replay.initial());
    assert!(matches!(
        player.seek(1),
        Err(Error::Divergence { record: 1, .. })
    ));
    assert_eq!(player.cursor(), 0);

    let mut bad = bytes.clone();
    bad.splice(FIRST_RECORD + 41..FIRST_RECORD + 44, [3, 0]);
    reseal(&mut bad);
    assert!(matches!(
        Replay::decode(&bad).unwrap().verify(),
        Err(Error::Divergence { record: 1, .. })
    ));
    let mut bad = bytes;
    let final_tick = bad.len() - 32 - STATE;
    bad[final_tick..final_tick + 4].copy_from_slice(&9u32.to_le_bytes());
    reseal(&mut bad);
    assert!(matches!(
        Replay::decode(&bad).unwrap().verify(),
        Err(Error::Divergence { record: 2, .. })
    ));
}

#[test]
fn replay_parser_rejects_hostile_counts_tags_and_truncation_without_panics() {
    let bytes = recording(4).encode().unwrap();
    let mut bad = bytes.clone();
    bad[HEADER + STATE..FIRST_RECORD].copy_from_slice(&(MAX_RECORDS as u32 + 1).to_le_bytes());
    reseal(&mut bad);
    assert!(matches!(Replay::decode(&bad), Err(Error::Limit(_))));
    let mut bad = bytes.clone();
    bad[FIRST_RECORD] = 255;
    reseal(&mut bad);
    assert!(matches!(
        Replay::decode(&bad),
        Err(Error::Format("unknown action tag"))
    ));
    for len in (0..bytes.len()).step_by(17) {
        assert!(Replay::decode(&bytes[..len]).is_err());
    }
    // Recomputed checksums force parser coverage rather than stopping at SHA-256.
    for i in (HEADER..bytes.len() - 32).step_by(13) {
        let mut mutated = bytes.clone();
        mutated[i] ^= 255;
        reseal(&mut mutated);
        assert!(
            std::panic::catch_unwind(|| Replay::decode(&mutated)).is_ok(),
            "panic at byte {i}"
        );
    }
}

#[test]
fn invalid_resets_and_failed_file_writes_preserve_the_previous_data() {
    let mut recorder = Recorder::new(arena()).unwrap();
    let before = *recorder.state();
    let mut invalid = before;
    invalid.ships[0].hp = 0;
    assert!(matches!(
        recorder.apply(Action::Reset(Box::new(invalid))),
        Err(Error::InvalidState(_))
    ));
    assert_eq!(recorder.len(), 0);
    assert_eq!(recorder.state(), &before);

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("nested/checkpoint.nws");
    save_snapshot(&file, &before).unwrap();
    let original = std::fs::read(&file).unwrap();
    assert!(save_snapshot(&file, &invalid).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), original);
    assert_eq!(read_snapshot(&file).unwrap(), before);
    save_snapshot(&file, &State::default()).unwrap();
    assert_eq!(read_snapshot(&file).unwrap(), State::default());
    let replay_path = dir.path().join("match.nwr");
    let replay = recording(50);
    save_replay(&replay_path, &replay).unwrap();
    assert_eq!(
        read_replay(&replay_path).unwrap().verify().unwrap(),
        *replay.final_state()
    );
    let destination_dir = dir.path().join("directory");
    std::fs::create_dir(&destination_dir).unwrap();
    assert!(save_snapshot(&destination_dir, &before).is_err());
    assert!(destination_dir.is_dir());
    assert!(std::fs::read_dir(dir.path()).unwrap().all(|e| !e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with(".netwars-")));
}

#[test]
fn scripted_cross_platform_fixture_contains_every_state_and_ordered_event() {
    let mut recorder = Recorder::new(arena()).unwrap();
    for t in 0..10_000 {
        if t > 0 && t % 512 == 0 {
            recorder.apply(Action::Reset(Box::new(arena()))).unwrap();
        }
        recorder.apply(Action::Step(input(t))).unwrap();
    }
    let replay = recorder.finish();
    assert_eq!(replay.verify().unwrap(), *replay.final_state());
    let bytes = replay.encode().unwrap();
    assert_eq!(
        Replay::decode(&bytes).unwrap().verify().unwrap(),
        *replay.final_state()
    );
    if let Some(path) = std::env::var_os("DUMP_MODERN_REPLAY") {
        std::fs::write(path, &bytes).unwrap();
    }
    if let Some(path) = std::env::var_os("DUMP_MODERN_SNAPSHOT") {
        save_snapshot(path, replay.final_state()).unwrap();
    }
}
