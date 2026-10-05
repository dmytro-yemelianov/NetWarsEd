# Unknowns Register

This register enumerates behavioral, numerical, and mechanical questions about the original NetWars v2.06 DOS executable (identified by SHA-256 `cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967`).

Per the assurance discipline, **every row starts at `status: unknown` with `evidence: none`**. NetWarsGL answers questions solely about NetWarsGL and cannot be used to settle questions about the DOS original. A question is promoted to `observed` only when empirical evidence from the DOSBox-X oracle stand establishes the fact. Disassembly from Ghidra static analysis promotes unknowns to `inferred` only, citing discovered function addresses in `spec/static/function-map.yaml`.

| ID | Area | Question | Status | Evidence |
|---|---|---|---|---|
| `UNK-TIME-001` | Time | What triggers update: timer interrupt (e.g. IRQ 0 / INT 8/1C), tight loop iteration, or elapsed time measurement? Do host CPU speed and frame rate alter simulation cadence? | inferred | ghidra: function `_start` (`0000:090a`), reads BIOS system clock via INT 1Ah (`0000:0921`), `reads_timer: true` in `spec/static/function-map.yaml` |
| `UNK-INP-001` | Input | Which control axes and keycodes are recognized? What is the semantics of key hold, press edge detection, and BIOS autorepeat? | inferred | ghidra: function `FUN_0000_9565` (`0000:9565`), reads keyboard scan codes via BIOS INT 16h, `reads_keyboard: true` in `spec/static/function-map.yaml`; mouse driver via INT 33h in `FUN_0000_957b` |
| `UNK-MOT-001` | Motion | How do thrust acceleration and turn rates integrate into velocity and position? What are the coordinate system bounds and wraparound boundaries? | inferred | ghidra: functions `FUN_0000_0a8b` (`0000:0a8b`) and `FUN_0000_0ec3` (`0000:0ec3`), 16-bit integer coordinate integration routines in `spec/static/function-map.yaml` |
| `UNK-NUM-001` | Numerics | What integer bit width, signedness, fixed-point shift (e.g. Q16.16), rounding behavior, and overflow handling are used? Are angles 16-bit BAM with lookup tables or software trig? | inferred | ghidra: functions `FUN_0000_0a8b` and 256-word precomputed angle lookup table at data offset `0x11b1c` documented in `spec/static/segment-map.md` |
| `UNK-WEAP-001` | Weapons | When is firing permitted? What is the exact fire cooldown interval? Does a newly spawned projectile inherit the firing ship's velocity? | unknown | none |
| `UNK-COL-001` | Collision | Are collision checks performed point-to-point, segment/swept trajectory, or bounding radius? Does surface contact count as hit? What is target resolution priority order? | unknown | none |
| `UNK-DMG-001` | Damage | What player resources exist (shields, hull, fuel)? How are zero-HP boundary and lethal damage / overkill accounted for? | unknown | none |
| `UNK-CONC-001` | Concurrency | Is mutual destruction possible within a single simulation tick? Does lethal damage to a ship in a tick cancel its outgoing projectile or weapon event? | unknown | none |
| `UNK-BOT-001` | Bots | What inputs and world state do AI bots observe? Where is bot internal decision state and RNG stored, and how is it seeded? | unknown | none |
| `UNK-MATCH-001` | Match | What are the exact conditions for player elimination, round victory, match termination, and respawn / rejoin? | unknown | none |
| `UNK-DISP-001` | Display | What data is displayed on the 2D tactical HUD and radar display, and in what projection or coordinate frame? | inferred | ghidra: functions `FUN_0000_8e27` (`0000:8e27`) and `FUN_0000_b0ab` (`0000:b0ab`), VGA video initialization via INT 10h in `spec/static/function-map.yaml` |
