# DOS v2.06 normal-mode pickup investigation

The unpacked MZ SHA-256 is
`eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.
The normal main loop calls `0x16c79` every 128 updates before `0x16e6a`.
At `0x16c79` the original leaves an existing pickup untouched; otherwise it
increments a 16-bit cycle counter and makes three calls to the shared RNG
`0x19d4b`. For each coordinate it computes `floor(random15 * 20000 / 32768)
- 10000` in world units. The post-increment cycle low bits map 0→type 2,
1→type 3, 2→type 4 and 3→type 1. Assembly evidence is
`ev_389d802f0b8c32ed344cccf5d0c20b09b2d433e6c0f28dd14e9e80b201285140`,
RNG evidence `ev_46b21e1c353f026e89a0a08a50929922f402f5e384865467a4c6ddc1914913cf`.

Isolated execution of `0x16c79`, with cycle 0, empty pickup and RNG seed 0,
created type 3 at world coordinates `(-10000, -9789, -9921)`, selected model
`78de` and left the shared RNG at `0x8082a52f`. Code bytes in the inspected
spawn, update and reward ranges were unchanged by the derived-image loader.
The source routines are implemented as typed Lean IR in `Pickup.lean`, emitted
to Rust and integrated into the first mission. A broader comparison is below.

Static decompilation `ev_0133be8acb7dae2fa4d15e95d3638e3d22da26b9b123a5c4b0e56fe23f91bc7b`
shows that `0x16e6a` rotates and renders a live pickup, removes a normal-mode
pickup whose observer-distance scale falls below -1, and applies `0x16d7b` on
contact. In normal mode the four reward branches increase shields by 8 up to
32, missiles by 3 up to 32, a boost counter by 0x400 up to 0x1000, or a gun
counter by 0x40 up to 0x100, respectively. Contact requires the model-0 distance
scale to exceed 6 and the impact-immunity counter to equal zero. Player gunfire
can destroy the pickup, beginning its explosion; another cannot spawn while its
slot is occupied. The first mission updates pickup spawn, collision and rewards
after hostile bullets, matching the inspected loop order. Shields can restore a
player during the death countdown. Original pickup meshes are loaded from a
verified local image when available; mission radar marker rasterization is approximate.

`0x11f3e` doubles target throttle while boost is nonzero and spends a boost unit
on each velocity-axis correction exceeding magnitude 32, increasing that
correction's exponent by one. Original `0x1302a` spends a gun unit when a shot
actually receives a slot; `0x13114` consults the *current* global counter when a
bullet hits, subtracting a second enemy HP when it is positive. Thus the last
boosted launch can consume the final unit before its bullet hits; projectile
identity does not by itself determine extra damage. Assembly and decompilation
evidence is `ev_89d595eff7062c93a24d4daab863e2de21265db25326e7aa9464559dc3d49f3a`
and `ev_5b1e24c73b4594a7f7ed3be1c3897bc851093fa6d8a8b70e520ab58bb7a70b14`.

`check_pickups.py` compared **2,304** original spawn/update cases with Lean and
Rust, including distance, immunity, reward caps, explosion and RNG state;
`check_powered.py` compared **1,115** boosted-controller and gun cases. Both
had zero mismatches. These checks isolate original routines, suppress graphics
and sound, and stub the score formatter for gun kills. The native fixtures and
scene tests cover update order, 128-update spawning, revival and gun charge.
They are not full-game replay or rendering evidence.

Startup calls `0x1a1bd` (DOS date/time conversion), passes its low word to
`0x19d3a`, and seeds the 32-bit RNG by zero-extending that word. This happens
once at program startup; the game does not reseed between missions (REA
`ev_3756b3c5acbaf0fa230609f0c2af634d7d779b7415826c7eac1cb5901bed1d55`,
`ev_642af4d3e041aeebad5dabccc6fa6393f729ce2db23c4a987978d04e4259886e`).
The GUI takes host Unix time in seconds, applies the same Lean-generated
low-word seed rule and preserves the RNG state across mission restarts. Explicit
timestamp construction and the default seed of 1 remain available for
deterministic tests. `check_rng_seed.py` compares 1,510 injected startup times
across DOS, Lean and Rust, and compares DOS time conversion with 303 UTC dates
from 1980 through 2037 with timezone and DST forced off. DOS's own timezone
and DST configuration, its BIOS clock and full startup remain outside this
check; host Unix time does not reproduce every historical DOS environment.
`check_mission_seeded_trace.py` additionally compares 3,072 mission ticks
with three injected seeds after manually initialized stage setup; rendering and
startup remain suppressed there.
Controlled mission
comparisons match the shared RNG with native projection, queue dispatch and
polygon scan conversion enabled, but suppress the final VGA writes, point/line
drawing and text. Consequently pickup positions and impact randomness are not
claimed to match an unrestricted native run. Untested RNG consumers, full
startup, rendering and wall-clock spawn timing remain open.
