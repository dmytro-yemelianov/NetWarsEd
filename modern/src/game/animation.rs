//! Time-based rotation of menu, introduction and interstage models.
use crate::{
    clock60::FixedClock60, rotation_integrator60::RotationIntegrator60, time60::AXIS_RATE_UNIT,
};
use netwars_client::{postgame::PostGame, spatial::FlightScene};

#[derive(Default)]
pub(super) struct Animation {
    clock: FixedClock60,
    menu_model: RotationIntegrator60,
    menu_observer: RotationIntegrator60,
    intro_model: RotationIntegrator60,
    intro_observer: RotationIntegrator60,
    interstage: RotationIntegrator60,
}

impl Animation {
    pub(super) fn advance(&mut self, dt: f64) -> u32 {
        self.clock
            .advance(
                std::time::Duration::try_from_secs_f64(dt).unwrap_or_default(),
                crate::properties::MAX_CATCH_UP_STEPS,
            )
            .steps
    }
    pub(super) fn reset_clock(&mut self) {
        self.clock.reset();
    }
    pub(super) fn reset_intro(&mut self) {
        self.intro_model = RotationIntegrator60::default();
        self.intro_observer = RotationIntegrator60::default();
    }
    pub(super) fn reset_interstage(&mut self) {
        self.interstage = RotationIntegrator60::default();
    }
    pub(super) fn menu(&mut self, post: &mut PostGame, steps: u32) {
        for _ in 0..steps {
            let (model, observer) = post.selector_bases();
            post.set_selector_bases(
                self.menu_model.step_3axis(
                    model,
                    [
                        crate::properties::INTRO_MODEL_ANGULAR_RATE * AXIS_RATE_UNIT,
                        crate::properties::INTRO_MODEL_ANGULAR_RATE * AXIS_RATE_UNIT,
                        0,
                    ],
                ),
                self.menu_observer.step_3axis(
                    observer,
                    [
                        0,
                        crate::properties::INTRO_OBSERVER_ANGULAR_RATE * AXIS_RATE_UNIT,
                        0,
                    ],
                ),
            );
        }
    }
    pub(super) fn intro(&mut self, scene: &mut FlightScene, steps: u32) {
        for _ in 0..steps {
            let (model, observer) = scene.intro_bases();
            scene.set_intro_bases(
                self.intro_model.step_3axis(
                    model,
                    [
                        crate::properties::INTRO_MODEL_ANGULAR_RATE * AXIS_RATE_UNIT,
                        crate::properties::INTRO_MODEL_ANGULAR_RATE * AXIS_RATE_UNIT,
                        0,
                    ],
                ),
                self.intro_observer.step_3axis(
                    observer,
                    [
                        0,
                        crate::properties::INTRO_OBSERVER_ANGULAR_RATE * AXIS_RATE_UNIT,
                        0,
                    ],
                ),
            );
        }
    }
    pub(super) fn interstage(&mut self, scene: &mut FlightScene, steps: u32) {
        for _ in 0..steps {
            scene.set_interstage_basis(self.interstage.step_3axis(
                scene.interstage_basis(),
                [
                    crate::properties::INTRO_MODEL_ANGULAR_RATE * AXIS_RATE_UNIT,
                    crate::properties::INTRO_MODEL_ANGULAR_RATE * AXIS_RATE_UNIT,
                    0,
                ],
            ));
        }
    }
}
