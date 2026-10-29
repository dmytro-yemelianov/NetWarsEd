//! Original spawn rules scheduled within the 60 Hz world.
use netwars_spatial::{setup_mission, step_spawn, Enemy, Flight, MissionSetup, Target};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spawn60 {
    pub mission: MissionSetup,
}

impl Spawn60 {
    pub fn new(stage: i16, linked_remaining: i16) -> Self {
        Self {
            mission: setup_mission(stage, linked_remaining),
        }
    }

    /// Apply original spawn decisions on their elapsed-time boundary. Bodies
    /// are stepped separately at 60 Hz after they enter the world.
    pub fn step(
        &mut self,
        original_tick: u16,
        edge: bool,
        ship: &Flight,
        enemies: &mut [Enemy; 8],
        targets: &mut [Target; 8],
        linked_remaining: i16,
    ) -> Option<usize> {
        if !edge || original_tick & 63 != 0 {
            return None;
        }
        let slot = enemies
            .iter()
            .take(self.mission.slot_limit.max(0) as usize)
            .position(|enemy| enemy.active == 0)?;
        let result = step_spawn(
            self.mission.spawn,
            &enemies[slot],
            targets[slot].hp,
            ship,
            true,
            linked_remaining,
            self.mission.type_one_speed,
        );
        self.mission.spawn = result.spawn;
        enemies[slot] = result.enemy;
        if !result.spawned {
            return None;
        }
        targets[slot] = Target {
            pos: result.enemy.pos,
            active: result.enemy.active,
            phase: result.enemy.phase,
            hp: result.hp,
        };
        Some(slot)
    }
}
