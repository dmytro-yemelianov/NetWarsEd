use netwars_spatial::{
    initial_linked_objects, step_raider, type_four_at, type_one_at, Axis3, Basis, Vec3,
};

fn facing() -> Basis {
    Basis {
        forward: Axis3 {
            x: 0,
            y: 0,
            z: -16384,
        },
        right: Axis3 {
            x: -16384,
            y: 0,
            z: 0,
        },
        up: Axis3 {
            x: 0,
            y: 16384,
            z: 0,
        },
    }
}

#[test]
fn missile_pool_full_changes_type_one_and_four_transitions_differently() {
    let pos = Vec3 {
        x: 0,
        y: 0,
        z: 4500 * 65536,
    };
    let mut one = type_one_at(pos, facing(), 500);
    one.visual_scale = 2;
    let mut four = type_four_at(pos, facing());
    four.visual_scale = 2;
    let one = step_raider(&one, Vec3::default(), None, false, true).unwrap();
    let four = step_raider(&four, Vec3::default(), None, false, true).unwrap();
    assert_eq!((one.state.phase, four.state.phase), (0, 1));
    assert!(!one.missile_requested && !four.missile_requested);
}

#[test]
fn claim_sets_linked_phase_and_reports_ownership() {
    let mut one = type_one_at(Vec3::default(), Basis::default(), 500);
    one.phase = 1;
    one.visual_scale = 0;
    let linked = initial_linked_objects()[0];
    let out = step_raider(&one, Vec3::default(), Some(linked), true, true).unwrap();
    assert!(out.claimed);
    assert_eq!(out.state.phase, 2);
    assert_eq!(out.linked.unwrap().phase, 1);
    let unavailable = step_raider(&one, Vec3::default(), None, true, true).unwrap();
    assert!(!unavailable.claimed);
    assert_eq!(unavailable.state.phase, 0);
}

#[test]
fn type_four_consumes_object_then_can_fire_gun() {
    let mut four = type_four_at(Vec3::default(), Basis::default());
    four.phase = 3;
    let mut linked = initial_linked_objects()[0];
    linked.pos = Vec3::default();
    linked.phase = 1;
    let out = step_raider(&four, Vec3::default(), Some(linked), true, true).unwrap();
    assert!(out.removed);
    assert_eq!(out.state.phase, 4);
    assert_eq!(out.linked.unwrap().phase, -1);
    let gun = step_raider(
        &out.state,
        Vec3 {
            z: 4500 * 65536,
            ..Vec3::default()
        },
        out.linked,
        true,
        true,
    )
    .unwrap();
    assert!(gun.shot.is_some());
    assert_eq!(gun.state.acceleration, 50);
}

#[test]
fn type_one_exit_deactivates_both_and_reports_one_removal() {
    let mut one = type_one_at(Vec3::default(), Basis::default(), 500);
    one.phase = 4;
    one.visual_scale = -1;
    let mut linked = initial_linked_objects()[0];
    linked.phase = 2;
    let out = step_raider(&one, Vec3::default(), Some(linked), true, true).unwrap();
    assert!(out.removed);
    assert_eq!(out.state.active, 0);
    assert_eq!(out.linked.unwrap().active, 0);
}
