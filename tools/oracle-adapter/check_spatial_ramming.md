# Isolated DOS body-ram impact oracle

`check_spatial_ramming.py` runs original NetWars v2.06 routine `0x3560` in Unicorn 2.1.4 over retained unpacked MZ SHA-256 `eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.

It supports a compact numeric conformance wire: `impact` followed by Flight19,
CollisionState7, and `impact_velocity` i64x3 (29 words); it returns Flight19 plus
CollisionState7 (26 words). CollisionState is `[immunity, control_lock,
effect_ticks, pitch, roll, yaw, rng_u32]`. It also accepts JSONL records with
`op: "impact"` (optional), u32 `rng_seed`, velocity-table `slot` (0–3), i64x3
`impact_velocity`, `restore_state`, `impact_ref`, and optional player
basis/position/state. JSON returns before/after player state, counters, and RNG.
The original handler, two original RNG calls, and original velocity-copy routine
execute; neither RNG nor physics is stubbed.

The harness resets known BSS per record, uses `SS=DS` for the small-model near-pointer convention, and disables sound. It calls the impact handler directly. It does **not** establish complete-game equivalence.

The impact source table at `DS:2b1a` is a static vector table selected by
`DS:2aea`; it is not established as velocity history. The compact oracle makes
the copied source explicit as `impact_velocity` so tests do not attach an
unsupported semantic name to it.

`pilot` accepts Flight19 + CollisionState7 + seven binary keys
`[up,down,left,right,shift,ctrl,fire]` (33 words) and executes original
controller `0x1f3e`, returning Flight19 + CollisionState7 + fired + shot i64x6
(33 words). This is the controller-only oracle; contact resolution is exposed
separately by `ram`.

`ram` accepts fighter22 + Flight19 + CollisionState7 + impact_velocity3 + enemy
HP + player HP + u16 tick + availability (55 words), executes original `0x64fa`
once, and returns the agreed 67 words. It installs one type-2 NPC, disables
sound, uses a zero observer basis only while executing native rendering paths,
and restores the caller's Flight basis in the output. It remains a bounded
single-NPC contact oracle.

Run `--check` to compare native CPU output with `target/debug/examples/probe`.
It covers 1,021 fixed vectors: zero plus 128 fixed RNG seeds; all 128 key
patterns under `c05a` values `0`, `1`, `48`, and `-1` with positive/negative
forced rates; and stationary type-2 contact coordinates `±127/128/129` on
each axis crossed with immunity `0/1/-1`, player HP `0/1/32`, and enemy HP
`1/2`, plus inactive/dead cases. It fails nonzero on a mismatch, writes
`out/verification/spatial-ramming/oracle-report.json`, and only then refreshes
the 64-row retained numeric fixture
`crates/netwars-spatial/tests/fixtures/dos-ramming-v206.txt`.

The retained static RNG anchor is REA evidence
`ev_46b21e1c353f026e89a0a08a50929922f402f5e384865467a4c6ddc1914913cf`:
original `0x19d4b` multiplies `DS:aef8/aefa` by `0x015a4e35`, adds one, and
stores the 32-bit result. Thus zero advances to one; an impact calls it twice.
