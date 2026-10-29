//! Standalone free-flight traces for comparison with the original executable.
use netwars_modern::flight60::Flight60;
use netwars_spatial::Input;

fn main() {
    for scenario in 0..2 {
        let mut flight = Flight60::default();
        for tick in 0..300 {
            flight.step(Input {
                accelerate: tick < 100,
                yaw_right: scenario == 1 && (60..120).contains(&tick),
                pitch_up: scenario == 1 && (120..160).contains(&tick),
                ..Input::default()
            });
            let s = flight.state;
            let b = s.basis;
            println!(
                "{scenario} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                s.pos.x,
                s.pos.y,
                s.pos.z,
                s.vel.x,
                s.vel.y,
                s.vel.z,
                b.forward.x,
                b.forward.y,
                b.forward.z,
                b.right.x,
                b.right.y,
                b.right.z,
                b.up.x,
                b.up.y,
                b.up.z,
                s.throttle
            );
        }
    }
}
