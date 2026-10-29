# NetWars Domain Ontology

This document formalizes the ontology of entities, lifecycles, and identity boundaries in the NetWars simulation kernel.

## Core Architectural Distinctions

Per NetWars specification §10a, four invariant distinctions govern all data structures and execution phases:

1. **Player ≠ Ship**:
   A `Player` is an ongoing participant in a match whose session and cumulative record persist across rounds. A `Ship` is a transient physical vehicle with a position, velocity, and health pool that exists only while alive in a single round. Destroying a ship does not destroy a player or erase their historical scoring.
   - *Kernel enforcement*: `ShipSlot` tracks single-ship physics; player session state is maintained externally by the match layer.

2. **Action (Input) ≠ Event**:
   An action (`ShipInput`, `JointInput`) is an unvalidated intention submitted by a controller at the beginning of a tick. An event (`Event` enum) is an authoritative fact produced by the simulation step as a result of state transitions (e.g. `Hit`, `ShipDestroyed`, `ScoreChanged`, `FireRejected`). Controllers cannot emit events; events cannot directly mutate state.
   - *Kernel enforcement*: `validate(&JointInput)` runs before any mutation; `step(&mut GameState, &JointInput)` produces `StepOutcome` containing strictly generated events.

3. **Controller Holds No Authority Over State**:
   A `Controller` (human keyboard/mouse reader, AI agent, network packet receiver) reads an `Observation` and produces a candidate `ShipInput`. It has zero authority to modify `GameState` directly, read unobservable engine internals, or bypass simulation rules.
   - *Kernel enforcement*: `observe(&GameState, Handle) -> Option<Observation>` isolates player perception, while `step` is the sole entry point capable of updating simulation state.

4. **Identity ≠ Slot**:
   A slot index (0..MAX_SHIPS or 0..MAX_PROJECTILES) represents a physical index in a preallocated array. Entity identity is an immutable `Handle { index, generation }`. When a slot is recycled after entity destruction, its generation counter is strictly incremented. A stale handle targeting an old entity never resolves against a recycled slot.
   - *Kernel enforcement*: `ship_alive(state, handle)` verifies both `alive == true` and `generation == handle.generation`. `alloc_projectile` records the immutable owner `Handle` at spawn time so scoring survives owner destruction.

---

## Entity Catalog

### 1. Match
- **Description**: The macro-level container managing game sessions, rounds, map configurations, and win conditions.
- **Identity**: Match ID (UUID or monotonic index).
- **Lifecycle**: Created on lobby initialization; spans multiple rounds; terminates when match victory criteria are satisfied.
- **Microkernel Status**: `not-modelled` (deferred to match orchestrator).

### 2. Player
- **Description**: A human user or bot participant connected to the game.
- **Identity**: Persistent Player ID.
- **Lifecycle**: Connects at match start; persists across ship deaths and respawns.
- **Microkernel Status**: `not-modelled` (deferred to match layer).

### 3. Controller
- **Description**: An agent that decides tactical actions for a ship (human input mapper, AI bot, or network remote).
- **Identity**: Controller reference bound to a Player ID.
- **Lifecycle**: Initialized during player join; produces `ShipInput` every tick.
- **Microkernel Status**: `not-modelled` (pure external input source).

### 4. Ship
- **Description**: The primary physical agent in space combat. Possesses position, velocity, orientation, health, and a weapon cooldown timer.
- **Identity**: `Handle { index: u16, generation: u16 }`.
- **Lifecycle**: Spawned via `spawn_ship`; updated every tick via motion, weapon, and collision phases; destroyed via `destroy_ship` upon taking lethal damage.
- **Kernel Realization**: `netwars_kernel::types::ShipSlot`.

### 5. Projectile
- **Description**: A kinetic weapon projectile flying in a ballistic trajectory with a fixed lifespan.
- **Identity**: `Handle { index: u16, generation: u16 }`.
- **Lifecycle**: Allocated in `alloc_projectile` during `weapon_phase` when fire input is accepted; moves linearly each tick; destroyed on collision or lifespan expiration (`BULLET_MAX_AGE`).
- **Kernel Realization**: `netwars_kernel::types::ProjSlot`.

### 6. Weapon
- **Description**: The firing mechanism mounted on a ship. Controls firing interval and ammunition/energy parameters.
- **Identity**: Weapon definition identifier.
- **Lifecycle**: Static configuration; cooldown tracked in `ShipSlot.cooldown`.
- **Microkernel Status**: `not-modelled` (single canonical weapon hardcoded in spike).

### 7. Pose
- **Description**: The spatial location and orientation of an entity in 2D space.
- **Representation**: Cartesian fixed-point coordinates `Vec2 { x: Fx, y: Fx }` and angular heading `Bam` (0..65535).
- **Lifecycle**: Updated every tick during `motion_phase`.
- **Kernel Realization**: `netwars_kernel::types::Vec2` and `netwars_kernel::bam::Bam`.

### 8. Velocity
- **Description**: The rate of change of position in 2D space per simulation tick.
- **Representation**: Vector `Vec2 { x: Fx, y: Fx }` in Q16.16 fixed-point format.
- **Lifecycle**: Modified by thrust acceleration in `motion_phase`; integrated into position.
- **Kernel Realization**: `netwars_kernel::types::Vec2`.

### 9. Tick
- **Description**: Discrete, monotonic simulation time unit (100 Hz nominal, 10 ms per tick).
- **Representation**: 32-bit unsigned integer `u32`.
- **Lifecycle**: Starts at 0; increments by 1 on every successful `step`.
- **Kernel Realization**: `GameState.tick`.

### 10. Resource
- **Description**: Consumable or rechargeable reserves (e.g. ship energy, shield pools).
- **Identity**: Resource type and current level.
- **Microkernel Status**: `not-modelled` (spike uses direct integer `hp` and `cooldown`).

### 11. ScoreEvent
- **Description**: An authoritative notification that a ship has scored points by destroying an opponent.
- **Payload**: `Event::ScoreChanged { ship: Handle, score: i32 }`.
- **Lifecycle**: Emitted during `collision_phase` when a projectile deals lethal damage to an enemy ship.
- **Kernel Realization**: `netwars_kernel::step::Event`.

### 12. Observation
- **Description**: The filtered snapshot of game state visible to a single actor. Excludes engine RNG and rival internal state.
- **Lifecycle**: Generated on-demand via `observe(&GameState, Handle)`.
- **Kernel Realization**: `netwars_kernel::step::Observation`.

### 13. RuleProfile
- **Description**: The immutable set of physics parameters, boundary limits, and timing constants governing a simulation.
- **Lifecycle**: Loaded from YAML configuration (`profiles/*.yaml`) and validated before engine launch.
- **Kernel Realization**: `netwars_core::profile::Profile`.
