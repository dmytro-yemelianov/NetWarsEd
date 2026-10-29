use netwars_kernel::step::*;
use netwars_kernel::store::*;
use netwars_kernel::types::*;

fn one_ship() -> (GameState, Handle) {
    let mut s = GameState::empty();
    let h = spawn_ship(&mut s, 0, 0, 0).unwrap();
    (s, h)
}

fn idle() -> JointInput {
    JointInput {
        ships: [ShipInput {
            turn: 0,
            thrust: 0,
            fire: false,
        }; MAX_SHIPS],
    }
}

#[test]
fn idle_step_advances_the_tick_and_nothing_else() {
    let (mut s, h) = one_ship();
    let before = s.ships[h.index as usize].pos.x;
    let out = step(&mut s, &idle()).unwrap();
    assert_eq!(s.tick, 1);
    assert_eq!(s.ships[h.index as usize].pos.x, before);
    assert_eq!(out.event_count, 0);
}

#[test]
fn step_never_changes_the_rng_in_the_spike_profile() {
    let (mut s, _) = one_ship();
    let before = s.rng;
    let mut n = 0;
    while n < 50 {
        step(&mut s, &idle()).unwrap();
        n += 1;
    }
    assert_eq!(s.rng, before, "the spike takes no random decisions");
}

#[test]
fn turning_changes_heading_and_wraps() {
    let (mut s, h) = one_ship();
    let mut inp = idle();
    inp.ships[0].turn = 1000;
    step(&mut s, &inp).unwrap();
    assert_eq!(s.ships[h.index as usize].heading, 1000);

    s.ships[h.index as usize].heading = 65000;
    step(&mut s, &inp).unwrap();
    assert_eq!(s.ships[h.index as usize].heading, 464); // 66000 - 65536
}

#[test]
fn thrust_accelerates_along_the_heading() {
    let (mut s, h) = one_ship();
    let mut inp = idle();
    inp.ships[0].thrust = 100;
    step(&mut s, &inp).unwrap();
    // Heading 0 points along +x: cos(0) = 1, sin(0) = 0.
    assert!(s.ships[h.index as usize].vel.x > 0);
    assert_eq!(s.ships[h.index as usize].vel.y, 0);
}

#[test]
fn velocity_integrates_into_position() {
    let (mut s, h) = one_ship();
    s.ships[h.index as usize].vel.x = 65536; // 1.0 per tick
    step(&mut s, &idle()).unwrap();
    assert_eq!(s.ships[h.index as usize].pos.x, 65536);
    step(&mut s, &idle()).unwrap();
    assert_eq!(s.ships[h.index as usize].pos.x, 131072);
}

#[test]
fn out_of_range_input_is_rejected_without_mutating_state() {
    let (mut s, h) = one_ship();
    let tick_before = s.tick;
    let pos_before = s.ships[h.index as usize].pos.x;
    let mut inp = idle();
    inp.ships[0].thrust = 30000; // beyond MAX_THRUST
    let r = step(&mut s, &inp);
    assert!(r.is_err());
    assert_eq!(s.tick, tick_before, "a rejected step must not advance time");
    assert_eq!(s.ships[h.index as usize].pos.x, pos_before);
}

#[test]
fn observation_excludes_the_rng_and_other_ships_internals() {
    let (mut s, h) = one_ship();
    let other = spawn_ship(&mut s, 500, 0, 0).unwrap();
    s.ships[other.index as usize].score = 99;
    let o = observe(&s, h).unwrap();
    assert_eq!(o.visible_ship_count, 1);
    assert_eq!(
        o.self_score, 0,
        "an observer sees its own score, not a rival's"
    );
}

#[test]
fn a_dead_actor_observes_nothing() {
    let (mut s, h) = one_ship();
    destroy_ship(&mut s, h);
    assert!(observe(&s, h).is_none());
}
