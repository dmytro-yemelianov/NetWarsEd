use netwars_core::canonical;
use netwars_kernel::step::*;
use netwars_kernel::store::*;
use netwars_kernel::types::*;
use proptest::prelude::*;

prop_compose! {
    fn arb_input()(
        turn in -2048i16..=2048,
        thrust in 0i16..=1024,
        fire in any::<bool>(),
    ) -> ShipInput {
        ShipInput { turn, thrust, fire }
    }
}

proptest! {
    #[test]
    fn step_never_panics_on_any_valid_input(inputs in prop::collection::vec(arb_input(), 1..200)) {
        let mut s = GameState::empty();
        spawn_ship(&mut s, 0, 0, 0).unwrap();
        spawn_ship(&mut s, 1000, 0, 16384).unwrap();
        for i in inputs {
            let mut j = JointInput { ships: [i; MAX_SHIPS] };
            j.ships[1].fire = !i.fire;
            let _ = step(&mut s, &j);
        }
    }

    #[test]
    fn live_counts_never_exceed_capacity(inputs in prop::collection::vec(arb_input(), 1..500)) {
        let mut s = GameState::empty();
        spawn_ship(&mut s, 0, 0, 0).unwrap();
        for i in inputs {
            let _ = step(&mut s, &JointInput { ships: [i; MAX_SHIPS] });
            prop_assert!(live_ship_count(&s) <= MAX_SHIPS);
            prop_assert!(live_projectile_count(&s) <= MAX_PROJECTILES);
        }
    }

    #[test]
    fn replay_from_the_same_trace_is_deterministic(inputs in prop::collection::vec(arb_input(), 1..300)) {
        let mut a = GameState::empty();
        let mut b = GameState::empty();
        spawn_ship(&mut a, 0, 0, 0).unwrap();
        spawn_ship(&mut b, 0, 0, 0).unwrap();
        for i in &inputs {
            let j = JointInput { ships: [*i; MAX_SHIPS] };
            let _ = step(&mut a, &j);
            let _ = step(&mut b, &j);
        }
        prop_assert_eq!(canonical::record(&a), canonical::record(&b));
    }
}
