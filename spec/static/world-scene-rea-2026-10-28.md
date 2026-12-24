# DOS v2.06 normal-mode 3D scene: bounded code evidence

This documents the inspected normal single-player frame path in the unpacked
DOS MZ SHA-256 `eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.
It is not an exhaustive proof about every mode, file or indirect call.

The main gameplay loop (`0x118e6`, REA
`ev_dcef69a5b12499dba1135cfee59330469b72ebdc82f8bd3b6da302272b379f62`)
updates the normal-mode NPCs, hostile missiles, player missiles, six linked
objects, hostile shots and pickup. It draws the fixed-direction star backdrop
through `0x146a3` and consumes a depth-sorted drawing queue through `0x10f8a`
(REA `ev_013f2d1fce9bd7220d597759f84859b1a62d7d8e84a2b0853c53ea51eb599fc0`).
The stars are directional rather than fixed world-position geometry; their
projection and local-table comparison are documented in
[starfield](starfield-rea-2026-10-28.md).

The resolved direct callers of the queue insertion routine `0x10edc` are:

- `0x1082c`, which projects a 3D model and queues its visible geometry;
- `0x1118a`, the projectile presentation path;
- `0x167f3`, the explosion presentation path.

REA records the caller set as `ev_91d50ead2986459b94ad0b2900022182bf94a40dfeb9d8373d4f489189c7e5d5`.
The normal-loop path reaches model projection through `0x10dca` for NPCs,
missiles and linked objects (resolved callers
`ev_dbe4a275e7a5288fffebf5abc35f9cb62b31d117263d18ebf28418e8ccd43b2f`),
and directly from pickup handling. Projectile and explosion callers are
`ev_7b9c1e228b6d8b5ac1976830df00d573e85a1b978b91366681dffc8f0d88eb2e`
and `ev_5138e1ee4653932157d0d19e5991575e398d0a6cc497e9aadfdb2c5f0136045f`.

The linked-object initialization places six distinct objects around the
origin in three axes; their homes, owner interactions and motion have separate
native checks in [linked-object analysis](linked-objects-rea-2026-10-28.md).
The current mission renders those positions, the backdrop and supported live
objects; with a verified local original image it loads their original model
vertices and faces. This is a spatial 3D scene, not evidence of a flat
arena.

The original model projection subtracts player position and projects the
relative vector onto the player right, up and forward axes (`0x1082c`,
`ev_b7515c728b2f88952bb2ab8ea7034ce9ec83d912586535fd27eca6d820de28a1`).
Its perspective helpers use signed `right * 512 / depth` and
`up * 384 / depth` (`ev_72538f0bb0fa615954b97b2bb903e8cc204dd5d049e8fe6897db83e51e736dc7`,
`ev_0354b7964a0da6eec5dd1941c1a423dc931caef22a88bb4139c233542862cb1b`).
The mission view uses the player position and axes, these horizontal and
vertical scales, and the original screen-coordinate sign, matching the star
projection in the modern viewport. It does not draw the player's own mesh in
that view. With verified local models, object and vertex projection now use
generated Lean IR as described below; preview geometry and labels still use
the floating-point camera.

In filled mode, original `0x1082c` drops a face if any of its vertices fail the
depth test, and culls a face with three or more vertices according to the
signed determinant of its first three screen points (`ev_2376bdc2dcd4d268a5958d75f48f4c545ad821d74faf02611e446929dffc7652`).
The signed-word subtraction and 32-bit determinant are represented in Lean IR;
`check_face_winding.py` compared 3,004 DOS, Lean and Rust cases with no
differences. The original `0x10edc` queue orders depth keys descending and
keeps equal keys in insertion order (`ev_8b207613025a124ce348e1957edb66a0de3158570f895552f766b1cf04ddf02b`).
`check_depth_queue.py` captured 130 native queue cases, including ties, and
Rust tests replay the retained results. These checks feed already projected
coordinates or depth keys; they do not verify the entire projection pipeline.

With local verified models, the mission queues colored, filled faces and
two-point lines, culls using the recovered winding rule and sorts model faces
by the recovered 32-bit depth key. Lean IR implements the `0x1082c` model
center normalization, object frustum check, model-to-view matrix, vertex
normalization, near-plane test and perspective division, plus `0x19585` depth
key for model exponents 0 and 1. `check_model_projection.py` executes the
original routine on **1,654** synthetic one-vertex models and compares DOS,
Lean and Rust: 603 outside, 390 distant points, 614 projected vertices and
47 clipped vertices, with no mismatches. It intercepts distant-point drawing
and does not exercise faces or VGA. A retained fixture runs without DOS.

The 174 polygon records in the 13 models covered by the local model-data check
were all planar and convex.
For a distant model, `082c` calls `8766` with color 15 (REA
`ev_2e34ea3d200aa77db1c893ca375f05e80e81ca4b84dfa7c8d1d46d8ac7f2366a`;
marker routine `ev_ea6fd4d8f0ee32f8fa96375e2bc2bbc77da0366371890cd6cb1044c894652beb`).
That routine draws a five-pixel cross only when its full 3×3 bounds fit on the
screen. Its signed-coordinate clipping is generated from Lean IR; the client
draws five scaled logical pixels rather than two approximate GPU lines.
`check_distant_marker.py` compares **2,169** original instruction-level
clipping and VGA-mask observations with Lean and Rust, including **926** visible
markers. A separate 640×350 GPU check verifies the five output pixels and one
rejected edge marker; it does not establish hardware VGA behavior or the full
screen. Preview fallback meshes are not in the same depth queue. Palette values,
Full-screen pixel equivalence and physical VGA output remain unverified.

The original `0239` polygon routine walks the two chains of a polygon in
16.16 fixed point and sends inclusive, horizontally clipped spans to `8627`
(REA `ev_abb0fd94804b3f5fd2d0beab05f2b1d6db34cb2fea9e6bd0e5942d727dd06baa`,
`ev_ac79adf51fe076571ffb156130d0d5af9ee53b5d96a16399faaef9cb4fee9e67`).
For synthetic vertices `(0,0), (4,0), (0,4)`, the original emits rows of
5, 4, 3, 2 and 1 pixels; the previous GPU triangle fan produced 3, 2, 1, 0
and 0 on the tested GPU. The client now computes inclusive logical spans for
convex model faces before drawing them. `check_polygon_raster.py` compares
**1,500** synthetic polygons and **149,494** spans with native `0239` and
`8627`, including clipping and both vertex orders, with no differences.
The fixed-point slope `0714` is generated from Lean IR; its signed arithmetic
matches DOS, executable Lean and Rust on **2,500** edge cases, including
wrapped coordinate differences. Retained fixtures do not require the original.
`polygon_raster_gpu_diagnostic` checks the 15-pixel example through the GPU.
These tests stop before original physical VGA writes and do not establish
full-frame GPU pixel equivalence.

`check_mission_polygon_raster.py` also compares actual DOS and Rust mission
queues for **1,416** controlled frames, then executes the native polygon
routine on every unique queued face. All **5,789** queued polygons and
**73,790** scanlines match Rust. Original model coordinates remain in memory;
the report contains aggregate counts only. The test manually initializes the
mission and does not execute startup, final VGA writes or GPU frame replay.

Two-vertex model faces go through `1641` clipping and `8a45` EGA line drawing
(REA `ev_28818010dd98924136c2cb36773669f78a28332175c065bd40167437194e4fbe`,
`ev_ba8c357657fb3665614e35a53948ff130fa16e63333bf60b7dfc4c7fe1f8f1d3`).
The client reproduces their signed clipping, original error-accumulator
traversal and EGA address/mask behavior. `1050` boundary interpolation uses
two separate truncating divisions, generated from Lean IR and compared with
native code for **3,033** cases. `check_line_raster.py` compares **1,730**
synthetic segments and **342,648** pixel writes against original addresses
and masks, with no differences; it also checks all 16 reticle segments against
direct original `8a45` calls. The client uses these pixels for the mission
reticle as well as model lines. A GPU smoke test checks two synthetic lines.

`check_mission_line_raster.py` compares original and Rust mission queues in
**1,416** controlled frames, then compares every unique queued model line
against native rendering: **8,213** line instances and **57,106** pixels
match. This observes EGA addresses and masks before writes, does not model the
physical EGA/VGA hardware or compare full rendered frames.

The HUD instruments, radar grid/contact stems and vector glyphs call `8a45`
directly, without `1641` clipping (REA
`ev_10b6f23ed739a8f1611b970574db1d5b4a73a18c377324678c57f8895b5082d5`,
`ev_2d5a7b3ca44f9c429328c37b64f20a1c476955b30cf898d87bc4805f38e96865`,
`ev_0734131f5ad2e73580a6c1858383713ae6f26e43055a1c94a5e1bd42033dbd6a`).
The client now draws those calls using the direct routine, including wrapped
EGA addresses for inputs outside the viewport. **1,026** synthetic direct
lines and **547,909** individual address/mask observations match native code.
Radar contacts now use the original colored, clipped `8766` five-pixel marker.

`check_mission_hud_raster.py` compares HUD and radar call sequences in
**1,416** controlled frames and compares each unique line or marker against
original raster instructions: **45,701** line calls, **2,954,574** line
pixel writes and **9,669** markers match. This excludes glyphs and text.
Separately, `check_vector_text_raster.py` checks **296** glyph/text cases,
**2,914** line calls and **29,355** pixel writes using locally verified DOS
font data. A retained synthetic fixture checks final colored instrument pixels
through the client without original assets; GPU smoke tests cover representative
direct lines and colored marker pixels. These observations do not establish
physical VGA behavior or full-frame GPU equality.

`check_model_queue.py` executes original `0x1082c` and `0x10edc` together for
locally loaded model records, and compares the entire Rust face queue before
rasterization: depth keys, colors, face sizes, all projected vertices and
ordering. Across 328 scenes using all 13 original models and 128 additional
synthetic scenes, **7,882 queued faces** matched with no differences. Scenes
cover translations, four orientations, several distances and up to six
overlapping models. The 128 synthetic cases are retained as a test fixture;
no original model geometry is saved in the fixture. Distant point drawing is
intercepted, and the test does not submit projectiles or explosions, execute
the whole game, or compare final VGA pixels.

Original projectile renderer `0x1118a` queues live shots as type-0 primitives
and negative-lifetime impact effects as type-1 primitives. It computes each
primitive's screen position, color, size and depth and inserts it into the
same queue (`ev_62c8f4e46e536d61bb13bd12866e2c4d6fa6aad71f49a104249ae8f2e95e28f0`).
The Lean IR implementation was compared against original DOS on **2,288**
synthetic states: 1,858 culled, 301 shots and 129 impacts, with no differences
in kind, color, center, radii or depth. The client now submits those
projectiles alongside model faces and retains the draw state for shots that
expire or hit during the current update. `check_mixed_queue.py` additionally
captured 128 synthetic DOS scenes with 763 model and projectile entries; a Rust
fixture checks their combined order and properties. Original `139e` and `1496`
draw filled projectiles and impact rings as clipped horizontal scanlines, using
the aspect-correcting width lookup `9566` (REA
`ev_c657710ca2feac2a696bb9b772a888e79747811290f0b3df61c430498776df4a`,
`ev_1c0ee03c90558d226968185ab4eae254e4296f1efa72cded1387cf3e9f030c25`,
`ev_313fcf51851c9751bb9c8b7b168b06a1534e15dc5e4b6e5284c0b5416ff501f0`).
The lookup is generated from Lean IR, and the client draws the resulting
logical pixel rows. `check_circle_width.py` checks the original table and 1,369
native calls, then compares all 65,536 input words with Lean and Rust.
`check_projectile_raster.py` compares **1,260** synthetic original filled/ring
cases, including clipping, signed boundaries and small markers: **39,316**
normalized scanlines match. Selected synthetic results are retained as a Rust
test fixture. A 640×350 GPU smoke test checks representative filled, ring, edge and
oversized shapes. The checks intercept final VGA writes and do not establish
whole-screen pixel equality, original hardware colors or all input states.
`check_mission_projectile_raster.py` additionally compares the actual DOS and
Rust primitive queues and their projectile scanlines over **1,416** controlled
mission frames, including the complete 648-frame victory: **16,977** projectile
and explosion primitives and **65,756** normalized scanlines match. It runs
the original raster routines on the actual queued values with final hardware
writes intercepted. A retained fixture covers 31 sampled frames and 56 white
gun shots/impact rings and runs with or without the original assets. Startup,
full VGA framebuffer, GPU timing and physical audio remain outside this check.
Original explosion
routine `0x167f3` also submits depth-sorted type-0 fragments
(`ev_74eef3b514f7bd36a30f28b1c0c8338f4b0edf0b17efcc2465285d36ee7f245d`).
The Lean IR now reproduces its center normalization and visibility gates,
age-dependent spread, projection, colors, depth and radius. The client loads
38 directions from a verified local original image. In filled mode the original
stage setup assigns 38 fragments to NPCs and linked objects, but missile launch
and pickup setup assign 12; older wireframe mode assigns NPCs and linked objects
12 too. REA `ev_dcef69a5b12499dba1135cfee59330469b72ebdc82f8bd3b6da302272b379f62`,
`ev_5ed94066ba447a87ee2442f227241b42ac1a5eafd7b0929678429e49d1f8ec82`,
`ev_1f3329e695f16e6bcfe4c4948874dce4c47d443648967ffc7af0bb9751b79182`,
`ev_533f4003c39a35afbbf6fc28b3bc2bdcf3e0562fc4043fc8595709ff179ba0dd`
and `ev_1059457a67f85c47dea296d80852a077e521ea4b9fd661e503202f296ee77456`
show the relevant assignments. `check_explosion_startup_count.py` executes the
original stage setup and object launch/initialization for both video modes.
The client uses filled mode. Earlier queue comparisons forced 12 fragments
for all entities and consequently did not cover the normal filled-mode count.

`check_explosion_projection.py` compares **2,294** synthetic fragment states
against DOS, Lean and Rust, including 474 visible fragments, with no mismatches.
`check_explosion_queue.py` compares complete queues using the local original
directions for **898** controlled scenes and **4,191** queued fragments, covering
both 12- and 38-fragment objects. These tests stop before VGA rasterization and do not verify a
whole running frame. Explosion fragments use the same verified filled-projectile
scanline rasterizer.

Mission presentation keeps the object state from its submission point in the
update loop, including a model already submitted before a player missile kills
it. A linked object's last age-64 explosion remains visible even though its
slot retires in that update. The last mission frame also retains the player
viewpoint from before `0x143a2` resets it for intermission. These timing choices
have focused regression tests.

`check_mission_queue.py` enables original model, projectile and explosion queue
generation inside the native main-loop slice used by `check_mission_trace.py`.
It compares the actual Rust mission render queue before rasterization on every
frame of three controlled scenarios: a 256-frame seeded duel, 512 maneuver
frames and all 648 frames of a recorded first-stage win. All **30,979** queued
entries matched in depth, kind, color, coordinates, radii and order. The win
case includes its last frame, but not an interstage raster comparison or the
following stage. The local original model records and directions are used in
memory only. The scenes use manually initialized game state and recorded inputs;
startup, BIOS, sound, immediate distant-point drawing, HUD, VGA rasterization
and pixel output remain outside this comparison.

Interstage routine `0x143a2` initializes the linked-object model 3,000 units
ahead, resets the player, then rotates the model twice per displayed frame. It
projects the model separately for each surviving object and draws the queues
at x coordinates 192, 240, 288, 336, 384 and 432. REA pseudocode and assembly:
`ev_ef365a69390233a063b0f0fc6f4b0adf1331f5744ee6a38574e5a059c16865bd`,
`ev_d75a52dd6e73d271783ca067194da0a7853a94390221b9cdd20d5d668eace19b`.
The orientation update is generated from Lean IR. `check_interstage_model.py`
matches **512** controlled rotation states against DOS, Lean and Rust.
`check_interstage_queue.py` compares the actual presentation queues from DOS
and Rust over **224** frames with zero through six surviving objects, including
all projected points, colors, depths, queue order and horizontal placement;
there were no differences. Local original geometry remains local. The text,
font, palette, rasterization and frame cadence are not covered by this check.

The normal HUD's central reticle is drawn by `0x1250f` as four lines without a
lock or twelve lines when an enemy is acquired (`ev_b9c9831a528a6f75b237ff9043598a12dcf50724ea4b5d94bc94b61b9920eab7`;
acquisition sets the same lock flag, `ev_8dc4a9c6230b105b5d748c7620466e10f0982581510b9f2e7383a88b38fb50fe`).
The client now draws these segments centered in the mission view using the
initialized EGA color indices. `check_reticle.py` executes the original HUD
and intercepts its line calls; a retained fixture verifies all 16 segment
coordinates and colors in Rust. Its synthesized MZ relocation incorrectly
modifies the low byte of the lock-flag operand at `0x12537`; the harness
checks the surrounding bytes and restores that one original unpacked byte
before execution. It does not execute VGA line rasterization or the rest of
the HUD.

In normal color-mode HUD routine `0x1250f`, the recovered instrument lines
include throttle, shields, a three-axis velocity indicator and power-up charge
bars. The controller calculates the three velocity components in ship axes
before correcting the velocity (`ev_3f5abbd92ca33a40296dcb4325eb3910b9d7d6b198a33cf1a884734a486b354e`);
the client retains that moment using a generated Lean IR projection. The
original gauge routines are documented by
`ev_10b6f23ed739a8f1611b970574db1d5b4a73a18c377324678c57f8895b5082d5`.
`check_hud_velocity.py` compares **2,500** synthetic projections through
original `0x18e8a`, Lean and Rust. `check_instruments.py` compares **29,004**
DOS and Rust instrument lines on **1,315** state-fed inputs, covering signed
throttle, shields, velocity and gun/boost charge boundaries.
`check_mission_instruments.py` also compares **21,872** lines over **1,416**
controlled mission frames, including the last frame before stage completion.
All comparisons matched. Tests intercept text and VGA routines; they do not
cover the optional `2b84` indicator, original font or pixel rasterization.

The normal mission radar (`0x12cc6`) draws ten grid lines around relative
screen coordinate `(232, 110)`, then contacts in NPC, hostile missile, linked
object and pickup order. `0x12fb7` uses the cached view-space center and
normalization scale, shifts right/up and half-forward components according to
the radar zoom, and draws a height line and marker. The initialized zoom is
`-1`; the original controller bounds it to `-6..2`. Evidence:
`ev_2d5a7b3ca44f9c429328c37b64f20a1c476955b30cf898d87bc4805f38e96865`,
`ev_0c4dd43fa5dd4a78c9e03ff72dd8ccfda7ceea5675d8aeb5c398eabd26e47eda`,
`ev_fb8cb37e166d83237d27c3447aa789c23a934d0afe18366212cbf449d28d182e`.
The contact projection is generated from Lean IR. `check_radar_blip.py`
compares **4,323** synthetic inputs against DOS, Lean and Rust, including
2,432 visible contacts, without mismatches. `check_mission_radar.py` enables
the original radar during controlled native main-loop slices and compares
**32,450** line/marker calls over **1,416** consecutive frames in three
scenarios, including a completed first mission. It injects radar zoom values
across `-6..2`; all calls match. It does not execute VGA rasterization or
compare whole-screen pixels. The host uses its own viewport scaling; the
logical marker pixels are checked separately and in the composition test below.

Within the inspected main-loop and resolved queue-producer paths, no separate
terrain or level-mesh drawing pass was found. This is a bounded static finding,
not proof that no undiscovered geometry exists elsewhere: Ghidra's caller sets
cover resolved references only, and other modes, external resources, indirect
calls and unmodified full-game rendering remain outside this inspection.
The client and its radar are not yet verified as a pixel-faithful reproduction
of the physical DOS VGA display.

### Composed mission frames

`check_mission_world_frame.py` goes beyond comparing individual primitives:
it executes the original mission update and the original drawing routines,
intercepts their ordered raster writes, and composes them into a 640 × 350
indexed framebuffer. It compares every pixel with a capture from the actual Rust
GPU renderer using the same local original model records and recorded inputs.
The REA evidence for the original span, line and marker paths is collected in
`out/verification/rea-20261028/world-composite-20261029.evidence.json`.

With a black initial framebuffer, the world-only comparison matched **19
frames, or 4,256,000 pixels**, across the 256-tick duel, 512-tick maneuver and
648-tick completed mission. The sampled ticks are recorded in the script;
the completed mission includes its final tick. The native side executes the
original clipped span and line algorithms and decodes their masks before the
hardware writes; the comparison maps color indices through the client's EGA
palette. This checks composition, clipping and draw order at those sampled
frames. It does not verify physical VGA registers, the original hardware palette,
unmodified DOS startup, audio, real display timing, or operating-system input.

Setting `NETWARS_FRAME_INSTRUMENTS=1` also executes the original radar and
instrument routines and includes their logical pixels in the composition. The
same 19 sampled frames and 4,256,000 pixels matched, including the reticle,
radar contacts, gauges and vector glyphs. Original bitmap text routines are
stubbed in this comparison, and Rust text and damage overlays are omitted.
The harness initializes the same HUD color values as the earlier HUD raster
check, and restores one relocation-affected operand byte after verifying its
surrounding instructions. It skips drawing routines on unsampled ticks while
still executing each mission update. The comparison is limited to these
controlled scenes and does not establish complete screen or hardware fidelity.

Setting `NETWARS_FRAME_TEXT=1` further restores the original bitmap text
routine and composes its actual glyph masks in call order. The full Rust mission
frame, including text, matched the same **19** sampled frames and **4,256,000**
pixels across the duel, maneuver and completed mission. This exposed a
host-only red damage border; it has been removed from mission rendering. The
original text renderer and the main-loop ordering are covered by REA evidence
`ev_52df9a8cd551e2cfae69b8e4c58e3e06e8ce62f3875e5c9208bee7bd72cd8075`
and `ev_78c8a193206905ec08533a66266097b43deb0cbdead5530557469fa63417d5be`.
The DOS formatter is still substituted with the two observed score and missile
formats, and the video setup helper calls are stubbed. Thus this is a full
logical frame comparison for the sampled controlled states, not a complete DOS
startup or a comparison of actual EGA/VGA hardware output.

The text-enabled comparison also matched five loss-path frames at ticks 2225,
2226, 2227, 2289 and 2290, covering the lethal update, death countdown and
first restart-prompt frame. It decoded 1,336 glyph rows in those frames,
including six centered text calls. Across both runs, the text-enabled check
therefore matched **24 frames and 5,376,000 pixels**. The loss trace starts
from the same manually initialized state and uses the idle input sequence;
the subsequent acknowledgement and postgame screens are outside this pixel
comparison.

`check_interstage_frame.py` compares the original `43a2` interstage screen
against the Rust GPU renderer, composing model polygons, lines and bitmap text
in their original order. Frames 1, 8 and 32 matched for every possible survivor
count from zero through six: **21 frames and 4,704,000 pixels**. Each run starts
from a controlled first-stage score of 800 and applies the original bonus. The
native formatter is substituted with the observed level, bonus and score
formats; VGA setup, actual hardware display, startup, audio and real-time
cadence remain outside this comparison.

With `NETWARS_FRAME_INTRO=1`, the same harness runs original `4c8a` and
includes the rotating models, bitmap text and vector quantity glyphs. Frames
1, 8 and 32 matched for both the normal six-linked-object setup and the
zero-linked-object variant: **6 frames and 1,344,000 pixels**. Intro level,
speed, turn, shield and quantity formats are substituted as in the earlier
text-call comparison. These are controlled first-stage states; the full DOS
startup, physical display and real-time cadence remain outside the comparison.
