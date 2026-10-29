//! Standalone 60 Hz fighter traces for native DOS comparison.
use netwars_modern::{
    enemy60::Enemy60,
    time60::{DOS_INTERVAL_DENOMINATOR, DOS_INTERVAL_NUMERATOR},
};
use netwars_spatial::{fighter_at, Basis, Vec3};

fn main() {
    for scenario in 0..2 {
        let mut fighter = Enemy60::new(fighter_at(Vec3::default(), Basis::default())).unwrap();
        let observer = Vec3 {
            x: if scenario == 1 { 50_000 * 65_536 } else { 0 },
            z: 100_000 * 65_536,
            ..Vec3::default()
        };
        let mut phase = 0i128;
        let mut original_tick = 0u16;
        for tick in 0..300 {
            phase += DOS_INTERVAL_NUMERATOR;
            let edge = phase >= DOS_INTERVAL_DENOMINATOR;
            if edge {
                phase -= DOS_INTERVAL_DENOMINATOR;
                original_tick += 1;
            }
            let fired = fighter
                .step(observer, original_tick, edge, true, Vec3::default(), 1)
                .is_some();
            let m = fighter.state;
            let b = m.basis;
            println!("{scenario} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                m.pos.x,m.pos.y,m.pos.z,b.forward.x,b.forward.y,b.forward.z,
                b.right.x,b.right.y,b.right.z,b.up.x,b.up.y,b.up.z,
                m.pitch_rate,m.roll_rate,m.yaw_rate,m.speed,m.turn_limit,m.speed_limit,
                m.acceleration,m.active,m.phase,m.visual_scale,u8::from(fired));
        }
    }
}
