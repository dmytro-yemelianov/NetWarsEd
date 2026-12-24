use netwars_ir::combat::*;
use netwars_recording::{
    replay::{Action, Outcome, Recorder, Replay},
    snapshot, Checkpoint,
};
use sha2::{Digest as _, Sha256};

const REPLAY: &[u8] = include_bytes!("fixtures/modern_ir_v1.nwr");
const SNAPSHOT: &[u8] = include_bytes!("fixtures/modern_ir_v1.nws");

#[test]
fn replay_schema_and_ruleset_must_agree_even_with_a_valid_checksum() {
    for (mut bytes, wrong_version) in [
        (REPLAY.to_vec(), 2u16),
        (
            Recorder::new(State::default())
                .unwrap()
                .finish()
                .encode()
                .unwrap(),
            1u16,
        ),
    ] {
        bytes[8..10].copy_from_slice(&wrong_version.to_le_bytes());
        bytes.truncate(bytes.len() - 32);
        let checksum = Sha256::digest(&bytes);
        bytes.extend(checksum);
        assert!(matches!(
            Replay::decode(&bytes),
            Err(netwars_recording::Error::Format(
                "replay version and ruleset disagree"
            ))
        ));
    }
}

#[test]
fn frozen_v1_match_verifies_every_event_and_digest_and_roundtrips_identically() {
    let replay = Replay::decode(REPLAY).unwrap();
    assert_eq!(replay.ruleset(), Ruleset::LegacyV1);
    assert_eq!(replay.records().len(), 987);
    let final_state = replay.verify().unwrap();
    assert_eq!(final_state.tick, 987);
    assert_eq!(final_state.scores, [1, 1, 2, 0]);
    assert_eq!(replay.encode().unwrap(), REPLAY);
    let checkpoint = snapshot::decode_checkpoint(SNAPSHOT).unwrap();
    assert_eq!(
        checkpoint,
        Checkpoint {
            ruleset: Ruleset::LegacyV1,
            state: final_state
        }
    );
    assert_eq!(snapshot::encode_checkpoint(&checkpoint).unwrap(), SNAPSHOT);
    assert!(
        snapshot::decode(SNAPSHOT).is_err(),
        "untagged loading must not change old physics"
    );
}

#[test]
fn legacy_capture_preserves_v1_inputs_and_unbounded_motion() {
    let mut initial = State::default();
    legacy_v1::spawn_ship(
        &mut initial,
        0,
        Vec2 {
            x: i32::MAX - 100,
            y: 0,
        },
        0,
    )
    .unwrap();
    let mut recorder = Recorder::with_rules(Ruleset::LegacyV1, initial).unwrap();
    let mut input = JointInput::default();
    input.ships[0] = ShipInput {
        thrust: MAX_THRUST,
        brake: true,
        ..ShipInput::default()
    };
    let outcome = recorder.apply(Action::Step(input)).unwrap();
    assert!(matches!(outcome, Outcome::Step(_)));
    assert_eq!(recorder.state().ships[0].vel.x, 65536);
    assert_eq!(recorder.state().ships[0].pos.x, i32::MAX);
    let replay = recorder.finish();
    let bytes = replay.encode().unwrap();
    let decoded = Replay::decode(&bytes).unwrap();
    assert_eq!(decoded.records(), replay.records());
    assert_eq!(decoded.verify().unwrap(), *replay.final_state());
}
