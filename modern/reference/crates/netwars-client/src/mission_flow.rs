//! Transition handling shared by the interactive scene and controlled tests.
use crate::spatial::{BattleStatus, EncounterMode, FlightScene};

#[derive(Clone, Copy, Debug, Default)]
pub struct FlowInput {
    pub paused: bool,
    pub skip: bool,
    pub restart: bool,
    pub accept: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FlowResult {
    pub skip: bool,
    pub intro_frame: bool,
    pub intro_accepted: bool,
}

/// Process restart, victory, death acknowledgement and the stage introduction.
pub fn advance(scene: &mut FlightScene, intro: &mut bool, input: FlowInput) -> FlowResult {
    advance_with_animation(scene, intro, input, true)
}

/// Allows a host with an independent animation clock to advance the models itself.
pub fn advance_with_animation(
    scene: &mut FlightScene,
    intro: &mut bool,
    input: FlowInput,
    animate: bool,
) -> FlowResult {
    let mut result = FlowResult {
        skip: input.skip,
        ..FlowResult::default()
    };
    if input.restart {
        scene.restart();
        *intro = scene.mode() == EncounterMode::Mission;
        result.skip = true;
    }
    if scene.mode() == EncounterMode::Mission
        && scene.battle_status() == BattleStatus::Victory
        && input.accept
    {
        scene.continue_mission();
        *intro = true;
        result.skip = true;
    }
    if scene.mode() == EncounterMode::Mission
        && scene.battle_status() == BattleStatus::Defeat
        && !scene.game_over
        && !input.paused
        && !result.skip
        && input.accept
    {
        scene.acknowledge_death();
    }
    result.intro_frame = *intro && !input.paused && !result.skip;
    if result.intro_frame {
        if animate {
            scene.stage_intro_frame();
        }
        if input.accept {
            *intro = false;
            result.intro_accepted = true;
        }
    }
    result
}
