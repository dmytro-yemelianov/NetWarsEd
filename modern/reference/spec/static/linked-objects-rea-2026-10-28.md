# Six linked objects: initial reconstruction

Reference: DOS v2.06 unpacked MZ SHA-256
`eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.
Addresses are Ghidra linear addresses. These findings concern isolated original
machine code; the object's original name and complete mission role remain open.

- `0x17718` activates six `0x70`-byte slots at `DS:ccf2` and sets `DS:c708=6`.
  Assembly evidence `ev_0ed58bfb6758249ad3bab8507e068e927b3f49d9ac09369262109d1c4cd472d1`.
- `0x1773e` initializes active slots, canonical basis vectors, initial position,
  a copied home position, phase 0, model pointer `86d0`, turn limit 128, speed 0
  and acceleration 0. The six home positions are ±1000 display units on each
  world axis; each raw coordinate is ±65536000. The model's first word is zero.
  Assembly evidence `ev_9766a3805b331be267b7bb8d63ea790cb361d25f6e6da0f6167c4f2ad1df0446`.
- `0x1786e` updates active objects. Phase 0 sets pitch/roll to 32, yaw/speed to
  zero, and calls common rotation/motion `0x10dca`. Phase 1 watches a linked
  owner's phase; phase 2 follows the owner; phase 3 steers back to stored home;
  phase -1 advances destruction and retires at age >=64. See assembly evidence
  `ev_b1469282c17de47c5ee03622f81de9e1a901d4f7ed511c105d1a4fd42fb9d53a`.
  On owner death, phase 1 changes to 0 without executing idle logic that update;
  phase 2 changes to 3 but still follows the owner and copies its speed before
  movement. Phase 3 sets speed 200; normalized home range >6 changes it to phase
  0 and speed 0 before common movement. Destruction never applies common movement.
- Player gun update `0x13114` scans these objects after NPCs and hostile missiles;
  a hit sets object phase -1, explosion age 0, and decrements `c708`. Evidence
  `ev_a7c254e80d0dcb1ff9434bbf23f1f39eadfcfc54b4ae7b31828fd4cd94548a0b`.
- Types 1/4 claim the first eligible active phase-0 object, mark it phase 1, and
  store reciprocal near pointers. They differ in subsequent state transitions.
  See `ev_4c072b92d4d712851fc5ab0c7f066ec5c2c848fe31269b55fcc7724bd009e058`
  and `ev_5e6c1a1ad7ce2f563b9a870e3690f7a1ffe17cdfb0336882f7b281c385ca1039`.

`tools/oracle-adapter/probe_linked_objects.py` runs `0x17718`, `0x1773e`, then
one `0x1786e` update in Unicorn with cleared BSS, `SS=DS`, sound disabled and
zero observer basis. Six initial states and six idle updates are retained in
`crates/netwars-spatial/tests/fixtures/dos-linked-objects-v206.txt`; the fresh
initialization and phase-0 idle spin are now executable Lean IR → Rust and match
these observations. `step_linked_object` now implements all observed phases and
requires an explicit owner for phases 1/2; `step_unbound_object` remains the
bounded phase-0 API. `check_linked_objects.py` compares 960 isolated original CPU
updates with Rust, retaining 64 additional numeric observations. Another 1,440
requests compare executable Lean IR and Rust. The mission client now uses these
objects, reciprocal ownership, damage and counters, and types 1/4. Rendering,
full RNG consumers and complete mission execution remain outside these comparisons.
