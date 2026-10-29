//! Three-axis high-frequency integration used by the practice preview.
use crate::time60::FractionalStepper;
use netwars_spatial::Vec3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Motion60 {
    axes: [FractionalStepper; 3],
}

impl Motion60 {
    pub fn step(&mut self, position: Vec3, velocity: Vec3) -> Vec3 {
        Vec3 {
            x: self.axes[0].advance(position.x, velocity.x),
            y: self.axes[1].advance(position.y, velocity.y),
            z: self.axes[2].advance(position.z, velocity.z),
        }
    }

    pub fn reset(&mut self) {
        self.axes = [FractionalStepper::default(); 3];
    }
}
