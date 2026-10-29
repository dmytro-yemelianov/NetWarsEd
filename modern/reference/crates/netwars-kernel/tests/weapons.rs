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

fn firing() -> JointInput {
    let mut i = idle();
    i.ships[0].fire = true;
    i
}

#[test]
fn capacity_inequality_holds_for_the_configured_profile() {
    // MAX_PROJECTILES >= MAX_SHIPS * ceil(BULLET_MAX_AGE / FIRE_INTERVAL)
    assert!(
        capacity_is_adequate(),
        "profile capacities must satisfy the bound"
    );
}

#[test]
fn firing_spawns_one_projectile_and_sets_the_cooldown() {
    let (mut s, h) = one_ship();
    let out = step(&mut s, &firing()).unwrap();
    assert_eq!(live_projectile_count(&s), 1);
    assert_eq!(s.ships[h.index as usize].cooldown, FIRE_INTERVAL);
    assert_eq!(out.event_count, 1);
}

#[test]
fn holding_fire_respects_the_cooldown() {
    let (mut s, _) = one_ship();
    step(&mut s, &firing()).unwrap();
    // Every tick inside the cooldown window must be rejected.
    let mut t = 1;
    while t < FIRE_INTERVAL {
        step(&mut s, &firing()).unwrap();
        assert_eq!(live_projectile_count(&s), 1, "no second shot at tick {t}");
        t += 1;
    }
    // The tick the cooldown expires, the next shot is allowed.
    step(&mut s, &firing()).unwrap();
    assert_eq!(live_projectile_count(&s), 2);
}

#[test]
fn cooldown_rejection_is_reported_as_an_event() {
    let (mut s, _) = one_ship();
    step(&mut s, &firing()).unwrap();
    let out = step(&mut s, &firing()).unwrap();
    let mut saw = false;
    let mut i = 0;
    while i < out.event_count {
        if let Event::FireRejected { reason, .. } = out.events[i] {
            if reason == FireReject::Cooldown {
                saw = true;
            }
        }
        i += 1;
    }
    assert!(saw, "a blocked shot must be observable, not silent");
}

#[test]
fn projectile_inherits_the_firing_ship_velocity() {
    let (mut s, h) = one_ship();
    s.ships[h.index as usize].vel.x = 65536;
    step(&mut s, &firing()).unwrap();
    let mut i = 0;
    let mut found = false;
    while i < MAX_PROJECTILES {
        if s.projectiles[i].alive {
            assert!(
                s.projectiles[i].vel.x > 65536,
                "ship velocity must be added"
            );
            found = true;
        }
        i += 1;
    }
    assert!(found);
}

#[test]
fn projectile_expires_after_bullet_max_age() {
    let (mut s, _) = one_ship();
    step(&mut s, &firing()).unwrap();
    let mut t: u16 = 0;
    while t < BULLET_MAX_AGE {
        step(&mut s, &idle()).unwrap();
        t += 1;
    }
    assert_eq!(live_projectile_count(&s), 0, "the projectile must expire");
}

// Review Focus 4: a full store must reject, never overwrite a live projectile.
#[test]
fn firing_into_a_full_store_is_rejected_not_silently_dropped() {
    let mut s = GameState::empty();
    let h = spawn_ship(&mut s, 0, 0, 0).unwrap();
    // Fill every projectile slot directly.
    let mut i = 0;
    while i < MAX_PROJECTILES {
        assert!(alloc_projectile(&mut s, 0, 0, 0, 0, h).is_some());
        i += 1;
    }
    assert_eq!(live_projectile_count(&s), MAX_PROJECTILES);

    let out = step(&mut s, &firing()).unwrap();
    assert_eq!(
        live_projectile_count(&s),
        MAX_PROJECTILES,
        "nothing may be overwritten"
    );
    let mut saw = false;
    let mut k = 0;
    while k < out.event_count {
        if let Event::FireRejected { reason, .. } = out.events[k] {
            if reason == FireReject::NoCapacity {
                saw = true;
            }
        }
        k += 1;
    }
    assert!(saw, "a capacity rejection must be reported");
}
