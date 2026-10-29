//! Machine-readable high-frequency controller trace for the DOS oracle.
use netwars_modern::control60::ControlRates60;
use netwars_spatial::Input;

fn main() {
    for scenario in 0..4 {
        let mut rates = ControlRates60::default();
        for tick in 0..300 {
            let held = tick < 180;
            let input = Input {
                pitch_up: held && scenario & 1 != 0,
                pitch_down: held && scenario & 1 == 0,
                yaw_left: held && scenario & 2 != 0,
                yaw_right: held && scenario & 2 == 0,
                ..Input::default()
            };
            let (pitch, yaw) = rates.step(input);
            println!("{scenario} {tick} {pitch} {yaw}");
        }
    }
}
