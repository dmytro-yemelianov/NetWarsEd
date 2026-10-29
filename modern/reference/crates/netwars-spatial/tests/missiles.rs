use netwars_spatial::{
    launch_missile, step_missile, target_contact, Flight, Missile, Target, Vec3,
};

#[test]
fn launch_requires_lock_ammo_and_capacity_and_spawns_in_three_dimensions() {
    let ship = Flight {
        pos: Vec3 {
            x: i64::MAX,
            y: 10,
            z: -20,
        },
        ..Flight::default()
    };
    let previous = Missile::default();
    for (ammo, enabled, available) in [(0, true, true), (16, false, true), (16, true, false)] {
        let out = launch_missile(&ship, &previous, ammo, enabled, available, Some(0));
        assert!(out.missile.is_none());
        assert_eq!(out.ammo, ammo);
    }
    let out = launch_missile(&ship, &previous, 16, true, true, Some(3));
    let missile = out.missile.unwrap();
    assert_eq!(out.ammo, 15);
    assert_eq!(
        missile.pos,
        Vec3 {
            x: i64::MAX,
            y: 10 + 4194304,
            z: -20
        }
    );
    assert_eq!(missile.basis, ship.basis);
    assert_eq!(
        (
            missile.speed,
            missile.turn_limit,
            missile.phase,
            missile.target
        ),
        (1600, 128, 0, Some(3))
    );
    assert_eq!(
        launch_missile(&ship, &previous, 1, true, true, None)
            .missile
            .unwrap()
            .phase,
        1
    );
}

#[test]
fn guided_missile_hits_for_sixteen_damage_and_releases_its_explosion_slot() {
    let ship = Flight::default();
    let mut missile = launch_missile(&ship, &Missile::default(), 16, true, true, Some(0))
        .missile
        .unwrap();
    let mut target = Target {
        pos: Vec3 {
            x: 0,
            y: 0,
            z: 4500 * 65536,
        },
        active: 1,
        phase: 0,
        hp: 16,
    };
    let mut hit = false;
    for _ in 0..80 {
        let out = step_missile(&missile, target, Vec3::default());
        missile = out.state;
        if out.hit {
            assert!(!hit);
            hit = true;
            target.hp = out.target_hp;
            target.phase = out.target_phase;
        }
    }
    assert!(hit);
    assert_eq!((target.hp, target.phase), (0, -1));
    assert_eq!(missile.active, 0);
}

#[test]
fn homing_turns_vertically_and_lost_target_does_not_reacquire() {
    let mut missile = launch_missile(
        &Flight::default(),
        &Missile::default(),
        16,
        true,
        true,
        Some(0),
    )
    .missile
    .unwrap();
    let target = Target {
        pos: Vec3 {
            x: 1200 * 65536,
            y: 1600 * 65536,
            z: 4500 * 65536,
        },
        active: 1,
        phase: 0,
        hp: 64,
    };
    missile = step_missile(&missile, target, Vec3::default()).state;
    assert!(missile.pitch_rate > 0 && missile.yaw_rate > 0);
    assert!(missile.basis.forward.x > 0 && missile.basis.forward.y > 0);
    let out = step_missile(
        &missile,
        Target {
            phase: -1,
            ..target
        },
        Vec3::default(),
    );
    assert_eq!(out.state.phase, 1);
    let lost = step_missile(&out.state, target, Vec3::default()).state;
    assert_eq!((lost.pitch_rate, lost.yaw_rate, lost.phase), (0, 0, 1));
}

#[test]
fn lock_requires_forward_contact_and_preserves_height() {
    let ship = Flight::default();
    assert!(
        target_contact(
            &ship,
            Vec3 {
                x: 0,
                y: 0,
                z: 4500 * 65536
            }
        )
        .lock
    );
    assert!(
        !target_contact(
            &ship,
            Vec3 {
                x: 0,
                y: 0,
                z: -4500 * 65536
            }
        )
        .lock
    );
    assert!(
        !target_contact(
            &ship,
            Vec3 {
                x: 0,
                y: 500 * 65536,
                z: 4500 * 65536
            }
        )
        .lock
    );
}
