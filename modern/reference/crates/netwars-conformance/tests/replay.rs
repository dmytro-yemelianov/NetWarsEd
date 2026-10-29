use netwars_core::canonical;
use netwars_core::snapshot;
use netwars_kernel::step::*;
use netwars_kernel::store::*;
use netwars_kernel::types::*;

fn scripted_input(tick: u32) -> JointInput {
    let mut j = JointInput {
        ships: [ShipInput {
            turn: 0,
            thrust: 0,
            fire: false,
        }; MAX_SHIPS],
    };
    j.ships[0].turn = ((tick % 64) as i16) - 32;
    j.ships[0].thrust = (tick % 97) as i16;
    j.ships[0].fire = tick % 7 == 0;
    j.ships[1].turn = 16;
    j.ships[1].fire = tick % 11 == 0;
    j
}

fn seeded() -> GameState {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    spawn_ship(&mut s, 100 * 65536, 0, 16384).unwrap();
    spawn_ship(&mut s, 0, 100 * 65536, 32768).unwrap();
    s
}

#[test]
fn ten_thousand_updates_are_reproducible() {
    let mut a = seeded();
    let mut b = seeded();
    let mut t: u32 = 0;
    while t < 10_000 {
        let _ = step(&mut a, &scripted_input(t));
        let _ = step(&mut b, &scripted_input(t));
        t += 1;
    }
    let rec_a = canonical::record(&a);
    let rec_b = canonical::record(&b);
    assert_eq!(rec_a, rec_b);
    if let Ok(path) = std::env::var("DUMP_REPLAY_10K") {
        std::fs::write(path, &rec_a).expect("dump replay record");
    }
}

#[test]
fn save_and_load_midway_continues_identically() {
    let mut base = seeded();
    let mut t: u32 = 0;
    while t < 2_500 {
        let _ = step(&mut base, &scripted_input(t));
        t += 1;
    }

    let blob = snapshot::encode(&base);
    let mut restored = snapshot::decode(&blob).expect("round trip must succeed");
    assert_eq!(canonical::record(&base), canonical::record(&restored));

    while t < 7_500 {
        let _ = step(&mut base, &scripted_input(t));
        let _ = step(&mut restored, &scripted_input(t));
        t += 1;
    }
    assert_eq!(canonical::record(&base), canonical::record(&restored));
}

// Review Focus 5: malformed snapshots are rejected structurally.
#[test]
fn invalid_snapshots_are_rejected_with_structured_errors() {
    assert!(snapshot::decode(&[]).is_err(), "empty blob");
    assert!(snapshot::decode(&[0xff; 4]).is_err(), "truncated blob");

    let mut blob = snapshot::encode(&seeded());
    let n = blob.len();
    blob[n - 1] ^= 0xff;
    // Either it decodes to a well-formed state or it errors; it must never panic.
    let _ = snapshot::decode(&blob);

    let mut bad = snapshot::encode(&seeded());
    bad[0] = 0x00; // corrupt the magic
    assert!(
        snapshot::decode(&bad).is_err(),
        "bad magic must be rejected"
    );
}

#[test]
fn a_rejected_step_leaves_the_canonical_record_unchanged() {
    let mut s = seeded();
    let before = canonical::record(&s);
    let mut j = JointInput {
        ships: [ShipInput {
            turn: 0,
            thrust: 0,
            fire: false,
        }; MAX_SHIPS],
    };
    j.ships[0].thrust = 30_000;
    assert!(step(&mut s, &j).is_err());
    assert_eq!(canonical::record(&s), before);
}
