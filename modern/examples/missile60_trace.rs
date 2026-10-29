//! Guided missile traces for the native DOS oracle.
use netwars_modern::missile60::Missile60;
use netwars_spatial::{Missile, Target, Vec3};

fn main() {
    for scenario in 0..2 {
        let initial = Missile {
            active: 1,
            speed: 1600,
            speed_limit: 1600,
            acceleration: 100,
            turn_limit: 128,
            ..Missile::default()
        };
        let mut missile = Missile60::new(initial).unwrap();
        let mut target = Target {
            active: 1,
            hp: 16,
            pos: Vec3 {
                x: if scenario == 1 { 50_000 * 65_536 } else { 0 },
                z: 100_000 * 65_536,
                ..Vec3::default()
            },
            ..Target::default()
        };
        for tick in 0..300 {
            missile.step(&mut target, Vec3::default());
            let m = missile.state;
            let b = m.basis;
            println!("{scenario} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                m.pos.x,m.pos.y,m.pos.z,b.forward.x,b.forward.y,b.forward.z,
                b.right.x,b.right.y,b.right.z,b.up.x,b.up.y,b.up.z,
                m.pitch_rate,m.roll_rate,m.yaw_rate,m.speed,m.turn_limit,m.speed_limit,
                m.acceleration,m.active,m.phase,m.visual_scale);
        }
    }
}
