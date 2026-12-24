# DOS hostile missiles: isolated reconstruction

Reference: DOS v2.06 analysis MZ SHA-256
`eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.
Addresses are Ghidra linear coordinates.

`0x15efb` allocates the first free slot from four `0x70`-byte records at
`DS:c752`, copies source position/basis and initializes speed/max 1600. Source
type 1 creates variant 1, turn limit 8, acceleration 0, model `3c70`; source
type 4 creates variant 2, turn limit 32, acceleration 50, model `4116`. Both
model headers have exponent zero. Existing slot pitch/roll/yaw are not cleared
by the launcher. Assembly evidence `ev_152b7d0a077b0cf301e5a7ee991c585ff3d483ae6657da0e71cb2e4763b87283`;
headers `ev_3588d449ee6fd59d7c95f69b1ad7a72c822a0dc74f175613df07a725541fd7d4`,
`ev_989155eccfd97ee3eb7a12d55b4cb9b0b99b8b6bc188a18aa9f4218073b4fa0d`.

`0x16653` calls the type-2 approach helper to home on the player, then moves.
After motion, variant 1 retires at negative observer-distance scale; variant 2
does not. At scale >5 and positive shields it removes one shield, changes to
phase -1 and sets explosion age 0. Dead missiles advance explosion age and retire
when age >64. The original also updates sound/HUD and a 64-update end counter;
those side effects are not represented by this core function. Evidence
`ev_bd0c764bdf5cf92e38c873423b2f6d4ac73fd1a7e847f65932bd847152494f54`.

`check_hostile_missiles.py` compares 3,200 original CPU updates/launches with
Rust, with zero mismatches. It resets BSS, uses SS=DS, disables sound and sets
observer basis zero. The derived MZ contains a relocation entry which changes
byte `0x166ee` from the unrelocated `5d` (POP BP) to `6d` (INSW), corrupting
the procedure's epilogue. The harness explicitly restores that byte from the
hashed MZ before this isolated call. REA's loaded code agrees with `5d`; this
does not validate the original full DOS loader/relocation sequence. No gameplay
instruction is stubbed. Sixty-four numeric observations are retained for CI;
the Lean/Rust differential additionally checks 860 requests in debug/release.

The generated `launch_hostile_missile` and `step_hostile_missile` functions are
not yet connected to the playable preview; type-1/4 decision logic, pool
selection, player weapon hits against this pool and mission state remain work in
progress. This comparison is bounded to the recorded routines, not a whole-game
or wall-clock timing claim.
