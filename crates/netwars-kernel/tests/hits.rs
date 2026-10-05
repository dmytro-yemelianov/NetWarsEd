use netwars_kernel::step::*;
use netwars_kernel::store::*;
use netwars_kernel::types::*;

fn idle() -> JointInput {
    JointInput {
        ships: [ShipInput {
            turn: 0,
            thrust: 0,
            fire: false,
        }; MAX_SHIPS],
    }
}

fn count_hits(out: &StepOutcome) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < out.event_count {
        if let Event::Hit { .. } = out.events[i] {
            n += 1;
        }
        i += 1;
    }
    n
}

#[test]
fn projectile_inside_a_ship_registers_a_hit() {
    let mut s = GameState::empty();
    let shooter = spawn_ship(&mut s, 0, 0, 0).unwrap();
    let target = spawn_ship(&mut s, 0, 0, 0).unwrap();
    s.ships[target.index as usize].pos.x = 0;
    alloc_projectile(&mut s, 0, 0, 0, 0, shooter);

    let out = step(&mut s, &idle()).unwrap();
    assert_eq!(count_hits(&out), 1);
}

#[test]
fn a_projectile_does_not_hit_its_own_owner() {
    let mut s = GameState::empty();
    let shooter = spawn_ship(&mut s, 0, 0, 0).unwrap();
    alloc_projectile(&mut s, 0, 0, 0, 0, shooter);
    let out = step(&mut s, &idle()).unwrap();
    assert_eq!(count_hits(&out), 0, "self-fire must not register");
}

// NW-M-005: one projectile, one hit, even with several candidates overlapping.
#[test]
fn single_projectile_hits_exactly_one_target() {
    let mut s = GameState::empty();
    let shooter = spawn_ship(&mut s, 0, 0, 0).unwrap();
    let a = spawn_ship(&mut s, 0, 0, 0).unwrap();
    let b = spawn_ship(&mut s, 0, 0, 0).unwrap();
    s.ships[a.index as usize].hp = 5;
    s.ships[b.index as usize].hp = 5;
    alloc_projectile(&mut s, 0, 0, 0, 0, shooter);

    let out = step(&mut s, &idle()).unwrap();
    assert_eq!(count_hits(&out), 1, "exactly one hit from one projectile");
    // The lowest live non-owner index wins, deterministically.
    assert_eq!(s.ships[a.index as usize].hp, 4);
    assert_eq!(s.ships[b.index as usize].hp, 5);
}

#[test]
fn a_hit_consumes_the_projectile() {
    let mut s = GameState::empty();
    let shooter = spawn_ship(&mut s, 0, 0, 0).unwrap();
    let _t = spawn_ship(&mut s, 0, 0, 0).unwrap();
    alloc_projectile(&mut s, 0, 0, 0, 0, shooter);
    step(&mut s, &idle()).unwrap();
    assert_eq!(live_projectile_count(&s), 0);
}

#[test]
fn lethal_damage_destroys_the_ship_and_scores_the_owner() {
    let mut s = GameState::empty();
    let shooter = spawn_ship(&mut s, 0, 0, 0).unwrap();
    let target = spawn_ship(&mut s, 0, 0, 0).unwrap();
    s.ships[target.index as usize].hp = 1;
    alloc_projectile(&mut s, 0, 0, 0, 0, shooter);

    let out = step(&mut s, &idle()).unwrap();
    assert!(!ship_alive(&s, target));
    assert_eq!(s.ships[shooter.index as usize].score, 1);
    let mut saw_destroy = false;
    let mut i = 0;
    while i < out.event_count {
        if let Event::ShipDestroyed { .. } = out.events[i] {
            saw_destroy = true;
        }
        i += 1;
    }
    assert!(saw_destroy);
}

// Review Focus 3: the owner dies while its bullet is still in flight.
#[test]
fn projectile_still_resolves_after_its_owner_dies() {
    let mut s = GameState::empty();
    let shooter = spawn_ship(&mut s, 0, 0, 0).unwrap();
    let target = spawn_ship(&mut s, 0, 0, 0).unwrap();
    s.ships[target.index as usize].hp = 5;
    alloc_projectile(&mut s, 0, 0, 0, 0, shooter);

    destroy_ship(&mut s, shooter);
    let out = step(&mut s, &idle()).unwrap();

    assert_eq!(count_hits(&out), 1, "the bullet outlives its owner");
    assert_eq!(s.ships[target.index as usize].hp, 4);
}

// The dead owner's slot is reused; the in-flight bullet must not credit the
// new occupant, because it carries the historical identity.
#[test]
fn score_is_not_credited_to_a_reused_owner_slot() {
    let mut s = GameState::empty();
    let shooter = spawn_ship(&mut s, 0, 0, 0).unwrap();
    let target = spawn_ship(&mut s, 0, 0, 0).unwrap();
    s.ships[target.index as usize].hp = 1;
    alloc_projectile(&mut s, 0, 0, 0, 0, shooter);

    destroy_ship(&mut s, shooter);
    let newcomer = spawn_ship(&mut s, 0, 0, 0).unwrap();
    assert_eq!(newcomer.index, shooter.index, "the slot should be reused");

    step(&mut s, &idle()).unwrap();
    assert_eq!(
        s.ships[newcomer.index as usize].score, 0,
        "a reused slot must not inherit a dead owner's kill"
    );
}
