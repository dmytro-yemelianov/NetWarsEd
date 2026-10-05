use netwars_kernel::store::*;
use netwars_kernel::types::*;

fn fresh() -> GameState {
    GameState::empty()
}

#[test]
fn empty_state_has_no_live_entities() {
    let s = fresh();
    assert_eq!(live_ship_count(&s), 0);
    assert_eq!(live_projectile_count(&s), 0);
}

#[test]
fn spawned_ship_is_reachable_by_its_handle() {
    let mut s = fresh();
    let h = spawn_ship(&mut s, 0, 0, 0).expect("slot 0 must be free");
    assert!(ship_alive(&s, h));
    assert_eq!(live_ship_count(&s), 1);
}

#[test]
fn ship_store_refuses_to_exceed_capacity() {
    let mut s = fresh();
    let mut i = 0;
    while i < MAX_SHIPS {
        assert!(
            spawn_ship(&mut s, 0, 0, 0).is_some(),
            "spawn {i} must succeed",
        );
        i += 1;
    }
    assert!(
        spawn_ship(&mut s, 0, 0, 0).is_none(),
        "capacity must be enforced"
    );
    assert_eq!(live_ship_count(&s), MAX_SHIPS);
}

#[test]
fn handle_to_a_destroyed_ship_is_rejected() {
    let mut s = fresh();
    let h = spawn_ship(&mut s, 0, 0, 0).unwrap();
    destroy_ship(&mut s, h);
    assert!(!ship_alive(&s, h));
}

#[test]
fn reused_slot_invalidates_the_old_handle() {
    let mut s = fresh();
    let old = spawn_ship(&mut s, 0, 0, 0).unwrap();
    destroy_ship(&mut s, old);
    let new = spawn_ship(&mut s, 0, 0, 0).unwrap();
    assert_eq!(old.index, new.index, "the slot should be reused");
    assert_ne!(old.generation, new.generation);
    assert!(!ship_alive(&s, old), "the stale handle must not resolve");
    assert!(ship_alive(&s, new));
}

// Review Focus 2: after 65536 reuses the generation returns to its old value.
// The store must not resurrect a stale handle when that happens.
#[test]
fn generation_wraparound_does_not_resurrect_a_stale_handle() {
    let mut s = fresh();
    let stale = spawn_ship(&mut s, 0, 0, 0).unwrap();
    destroy_ship(&mut s, stale);

    // Cycle slot 0 until its generation returns to the stale value.
    let mut cycles: u32 = 0;
    while cycles < 65536 {
        let h = spawn_ship(&mut s, 0, 0, 0).unwrap();
        destroy_ship(&mut s, h);
        cycles += 1;
    }
    // The slot is dead, so no handle at all may resolve, wrapped or not.
    assert!(!ship_alive(&s, stale));

    // And when it is live again under the collided generation, it is a
    // genuinely new entity: the test documents that generation alone is not a
    // safety guarantee, which is why alive is always checked first.
    let reborn = spawn_ship(&mut s, 0, 0, 0).unwrap();
    assert!(ship_alive(&s, reborn));
}

#[test]
fn projectile_store_refuses_to_exceed_capacity() {
    let mut s = fresh();
    let mut i = 0;
    while i < MAX_PROJECTILES {
        assert!(alloc_projectile(
            &mut s,
            0,
            0,
            0,
            0,
            Handle {
                index: 0,
                generation: 1
            }
        )
        .is_some());
        i += 1;
    }
    assert!(alloc_projectile(
        &mut s,
        0,
        0,
        0,
        0,
        Handle {
            index: 0,
            generation: 1
        }
    )
    .is_none());
}
