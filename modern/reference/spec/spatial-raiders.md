# Type 1 and type 4 NPCs, linked objects and hostile missiles

The typed Lean IR in `Enemy.lean` describes the DOS v2.06 type-1 and type-4
decisions; `SpatialRust.lean` generates the Rust implementation. The source
artifact is the unpacked MZ with SHA-256
`eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.
Addresses below follow the REA linear-byte convention.

Type 1 (`0x16150`) approaches the player, requests a missile when aligned and
the previous visual scale exceeds 1, and enters phase 1 only if a missile slot
is available, or independently when that scale exceeds 3. After evasion it
claims the first active idle object in the six-slot linked pool. It steers to
the object, attaches it, aligns away from it and retreats; once the previous
visual scale is negative, both leave and the remaining-object counter falls.
Type 1 starts with 2 HP; the preview uses speed 500, a low-stage value rather
than claiming a particular original mission.

Type 4 (`0x163a7`) enters evasion when aligned even if the missile pool is full.
It later claims the first idle linked object, pursues it and destroys it on
arrival, decrementing the counter and entering an attack phase that can fire
the shared hostile gun. It starts with 8 HP and speed 900. The destroying
transition retains the object's existing explosion age; it does not reset it.
Both decisions process only one phase per update. Their proximity thresholds
refer to the previous visual scale, and linked claims set reciprocal owner and
target references. The client preserves original slot order and advances newly
created hostile missiles in that same update.

The linked-object lifecycle, original six positions and 960 native vectors are
documented in [linked objects](static/linked-objects-rea-2026-10-28.md). The
four-slot hostile missile pool, guidance, damage and its loader caveat are
documented in [hostile missiles](static/hostile-missiles-rea-2026-10-28.md).
The native main loop orders player gun, NPCs, hostile missiles, player missiles,
linked objects, then hostile bullets (REA evidence
`ev_3756b3c5acbaf0fa230609f0c2af634d7d779b7415826c7eac1cb5901bed1d55`);
the separate four-type preview uses a fixed roster, while mission mode includes
the recovered periodic spawn between gun and NPC updates.

`tools/oracle-adapter/check_raiders.py` executed original `0x164fa` for 2,228
vectors with zero mismatches. It isolates one NPC and one linked object with
fresh BSS, sound disabled, zero observer basis and body damage suppressed.
Ninety-six retained observations run without the original binary; another 1,920
requests compare Lean and Rust. Client tests cover first-free object selection,
same-update missile movement, object destruction and missile retirement.
These are bounded routine and integration checks, not whole-game conformance.

`check_mission_raider_traces.py` compares **527,417** fields across **2,048**
consecutive original-loop updates with the Rust mission scene. The first
scenario selects stage index 4 and naturally observes type-1 and type-4 phases
0 through 4 and linked-object phases 0, 1, 2 and -1. At tick 481 a type-4
enemy destroys its claimed object; at tick 730 a type-1 enemy escapes with an
attached object. Both original counter changes and reciprocal states match.
The second scenario starts stage 0, then injects loss of all six
linked objects: at tick 64 the original consumes a type-1 quota but spawns a
type-4 enemy directly in phase 4. That run also reaches player death and the
restart prompt while enemies continue updating. First observations of phases
and counter changes are retained in a Rust fixture without original assets.
The test executes original new-game and selected-stage setup, but uses injected
initial conditions for the all-objects-lost case, and suppresses rendering,
formatting, BIOS and physical input. REA observations
`ev_87df4b17a8b69d523ca1223b677df861925f98e18533e4e5f6f57f9e31ff463b`,
`ev_d7a1883af2fb279953401c0ad54a50d4a1968fcd4a6d4b9ba716f3242ed028d8` and
`ev_07d0c137ce1bca824b242e12c9d64dcb73f92d2d8959bb37c1a345bae6cc045f`
cover the type-1, type-4 and spawn decisions.

`check_mission_raider_queue.py` additionally enables original queue generation
and compares **7,921** model, projectile and explosion entries over **1,314**
frames of these scenarios. The all-objects-lost presentation trace stops at
the defeat prompt after 290 frames; the state trace above continues until tick
1,024. Model and explosion data remain in memory from the verified local image.
Queue equality does not establish physical VGA pixels or full-screen output.

The isolated checks and these controlled traces do not establish every possible
mission or interaction. The original full startup, real-time interrupt phase,
physical graphics/audio and post-retreat collision behavior for unusual raw
states remain outside their scope. The
[mission specification](spatial-mission.md) describes the reconstructed stage,
scoring, HUD, spawning and full controlled first-stage victory.
