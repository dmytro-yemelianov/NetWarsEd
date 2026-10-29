#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;

use netwars_spatial::{
    initial_linked_objects, step_linked_object, step_unbound_object, Enemy, Vec3,
};

#[test]
fn fresh_objects_and_idle_spin_match_original_cpu_observations() {
    let objects = initial_linked_objects();
    let mut count = 0;
    for line in include_str!("fixtures/dos-linked-objects-v206.txt").lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let values: Vec<_> = line.split('\t').collect();
        assert_eq!(values.len(), 3);
        let index: usize = values[0].parse().unwrap();
        assert_eq!(wire::join(&wire::missile_words(objects[index])), values[1]);
        let updated = step_unbound_object(&objects[index], Vec3::default()).unwrap();
        assert_eq!(wire::join(&wire::missile_words(updated)), values[2]);
        count += 1;
    }
    assert_eq!(count, 6);
}

#[test]
fn unreconstructed_bound_or_destroyed_phases_are_rejected() {
    let mut object = initial_linked_objects()[0];
    for phase in [-1, 1, 2, 3] {
        object.phase = phase;
        assert_eq!(step_unbound_object(&object, Vec3::default()), None);
    }
    object.active = 0;
    assert_eq!(step_unbound_object(&object, Vec3::default()), Some(object));
}

#[test]
fn linked_owner_is_required_only_for_phases_that_dereference_it() {
    let mut object = initial_linked_objects()[0];
    for phase in [1, 2] {
        object.phase = phase;
        assert_eq!(
            step_linked_object(&object, object.pos, None, Vec3::default()),
            None
        );
        assert!(step_linked_object(
            &object,
            object.pos,
            Some(&Enemy::default()),
            Vec3::default()
        )
        .is_some());
    }
    object.phase = -1;
    object.visual_scale = 63;
    assert_eq!(
        step_linked_object(&object, object.pos, None, Vec3::default())
            .unwrap()
            .active,
        0
    );
}
