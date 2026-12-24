# DOS v2.06 tumble/controller evidence

Scope: static analysis only of `out/verification/rea-20261028/classic-v206-unpacked-analysis.exe`, SHA-256 `eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`. Addresses are REA/Ghidra linear addresses; field names are data-segment offsets. This is reconstruction evidence, not copied source or an implementation prescription.

## Direct observations

| Field | Width/sign | Observed role |
| --- | --- | --- |
| `b20e` | word; signed `CMP`/`JLE`, `DEC` | Collision-candidate cooldown gate. A projection/collision routine enables its local candidate only where its signed depth-like value is `> 6` and this word is zero. The studied impact path writes `8`. |
| `c05a` | word; signed `CMP`/`JLE`, `DEC` | Controller control-loss window. While positive it selects forced rates and skips a later velocity-basis correction branch. Studied impact writes `48` (`0x30`). |
| `2b7a`, `2b7c`, `2b7e` | signed words | Forced pitch, roll, yaw rates. During positive `c05a`, every nonzero value decays one unit toward zero: positive values decrement and negative values increment. |
| `2b82` | signed word | Separate post-physics countdown. The studied impact writes `48`; when positive the main loop calls `0x8bce(..., 1)`, then decrements it. The callee's visible effect is not established here. |

Main-loop order is: increment `bd46`; decrement positive `b20e`; decrement positive `c05a`; call controller `0x11f3e`; later call `0x12cc6` and `0x1250f`; then, if `2b82 > 0`, call `0x8bce(..., 1)` and decrement `2b82`. Therefore no claim here equates `2b82` with controller tumble duration: controller-active duration is `c05a`.

Evidence: main-loop decompilation `ev_dcef69a5b12499dba1135cfee59330469b72ebdc82f8bd3b6da302272b379f62`; exact decrements `ev_26035abd32858d41d0e9b2a17050d7ad058c7d13bf6432c8b092010fd7121d12`, `ev_29c019dc8540ed3484ac4400b818ffad00a89fac93059858b32c87107821cffb`, `ev_372c6fdd37626488ce234d383249b562c1aa58183a9770642390cbf25e2b84a8`.

## Controller boundaries

The normal path first updates signed 16-bit pitch `22ce` and yaw `22d0` from input bytes (bit 7), in steps of two and clamped to `[-24, 24]`; it sets roll `22cc` to zero. Only **afterward** it tests `c05a`.

With signed `c05a > 0`, every nonzero forced rate first decays one unit toward zero; only then does the ordinary (`2ac6 == 0`) branch overwrite rates as `22ce←2b7a`, `22cc←2b7c`, `22d0←2b7e`. The alternate branch adds forced pitch/yaw and sets/adds forced roll to the initially zero roll rate. Thus normal ramp state is updated but is not the applied rate in the ordinary branch that tick. Forced rotations occur in this order: pitch, roll, yaw; each uses `8d92` followed by `8eca`, with the corresponding axis ordering encoded in `0x1214e..0x121d1`.

`c05a` does not branch around throttle/action/weapon-input handling: that code starts at `0x12202`, after all forced-axis rotation. It also does not make an evidenced direct call-level fire or missile prohibition. A held action is separately rate-limited by `2b88`; `0x302a` requires `2ae6 == 0` and a free one of eight `bd68` slots. No `b20e`, `c05a`, or `2b82` test was observed in that callee.

After applying rotations, controller `0x11f3e` derives dot products from components rooted at `2b04`, `2b0c`, and `2b14`. Only with `c05a == 0` does it execute its corrective rotations/normalization around the vector rooted at `2b02`; any nonzero `c05a` jumps to the final transform. Consequently the statically possible negative-`c05a` edge skips the forced-rate block (which needs `c05a > 0`) but also skips this correction. This proves suppression of that correction, not a complete speed/physics model.

Evidence: controller assembly `ev_2453a5d63527433c383ac76aa72a941007c00fd9aad558e2b63f3a598b25cd71`; action allocation `ev_73c25087c8e6f5b2e0e7c68357601e37f12e11de2a3130db406f027817847007`.

## Impact restore and selected slot

Impact routine `0x13560` writes `b20e=8`, `c05a=48`, `2b82=48`, generates pitch/roll rates, sets forced yaw to zero, then invokes the vector-copy helper with destination rooted at `2b02` and source address `2b1a + 24 * 2aea`. The initialized 96 bytes at `2b1a` form four 24-byte records; decoded fixed-point triplets are `[0, 0, +4194304]`, `[0, 0, -4194304]`, `[0, +4194304, 0]`, and `[0, -4194304, 0]`. This is therefore a four-direction kick/reference-vector table, not history state.

`2aea` is a 16-bit quadrant/orientation selector in the inspected selection code: it initializes to zero, wraps left `0→3` and right `3→0` across four slots, and a normal-mode setup switch selects one of four distinct basis orientations by it. Thus the default zero chooses the first table vector above. This does not establish a global invariant for every program mode.

Evidence: impact assembly `ev_1da7385d1f4a09a7f7baf98d6070050fe4976756e6965fcfdbbba5e0a8ee4caa`; initialized table bytes `ev_26b334e16444f61fd1b06bec36620cc137c55799ee63b4a57fc95495e11fd99e`; selection routine `ev_bc7ce9b16d7385e71d81fa25bc17a0591d8ff1504dde68f695e8215d23a48b37`; normal orientation switch `ev_4968862f628cf1e0425097631b164333b643c50a274b1565ba12f407c36b2076`.

## Limits

The exact user-visible effect of `0x8bce`, semantic identity of every action/slot, and all weapon/missile gates remain unmodelled. Static DOS analysis did not replay an impact, so write-to-first-effect frame timing remains unknown.
