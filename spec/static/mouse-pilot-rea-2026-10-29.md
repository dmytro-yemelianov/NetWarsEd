# DOS v2.06 mouse flight controller

Original controller `1f3e` selects its mouse branch when `2ac6` is nonzero.
At the normal 640×350 origin it derives pitch from cursor y minus 175 and yaw
from cursor x minus 320. Each difference is incremented by four with 16-bit
wrap, then shifted arithmetically right by two or three bits respectively.
Negative rates gain one. If the result is zero, the original forces a rate of
one outside the asymmetric cursor interval from center minus eight through
center. REA evidence:
`ev_629767d4810f90e8bd1935c71df1519114bef2bd809458cc7c876ff04aed028d`
and `ev_634adf767ca3cbf5e1f90954119c550b9c26cd42e3b74c09a54a4cbf8d268030`.

During positive collision lock, the original decays all three spin components,
adds pitch and yaw spin to the mouse-derived rates, and applies roll spin
between the pitch and yaw rotations. This differs from keyboard mode, which
replaces the keyboard rates with collision spin. Dead pilots still update their
orientation but do not accelerate, fire or integrate position. The typed
`mouseRates`, `mousePilotOrientation`, living and dead statements are in
`lean/NetWarsIR/Collision.lean`; generated Rust drives the actual mission.

`check_mouse_pilot.py` compared **938** isolated original controller calls
against executable Lean and generated Rust. The cases include cursor positions
near the dead-zone boundaries and screen edges, random positions, boost,
keyboard action flags, living and dead players, and collision lock/spin.
All state, collision, boost and projectile fields matched. Fifty observations
are retained in an asset-free Rust fixture and checked against both Rust and
Lean; `tools/ir/check.sh` runs the Lean check in debug and release.

`check_mouse_mission.py` then executes **1,024** original mission updates across
three consecutive scenarios with supplied cursor positions and key flags, and
compares **356,506** observed fields with the Rust scene. It covers spawning,
NPC movement, gun projectiles and 47 ticks of collision lock after an explicitly
injected impact-spin state, as well as reversed mouse steering. No hostile missile appeared in these runs; the
actual triggering collision itself is not exercised by the injected scenario.
The native harness supplies logical cursor coordinates directly and suppresses
rendering and BIOS input, so it does not verify the original mouse driver,
operating-system events, physical display or timing.

The mission HUD also draws the four original mouse-position indicator segments
from `250f`. Five sampled mouse-controlled frames, including the indicator,
world and HUD text, plus four reversed-mouse frames, matched the composed original logical pixels against the
Rust GPU frame: **2,016,000** pixels with no differences. This check uses the
same supplied cursor trajectory and does not test OS pointer delivery or VGA.

The original mouse callback `93a9` leaves x unchanged and, in reversed mode
outside menus, stores `350 - y` with 16-bit wrapping. When the menu flag is one,
it stores y unchanged. `check_mouse_callback.py` executes the original callback
through its return boundary and compares **1,420** cases against Lean and Rust,
including menu/reversal combinations, all visible y positions and signed
boundaries. Ghidra did not decode this callback in the imported snapshot; the
probe verifies its original bytes and supplies the missing synthesized-MZ DS
relocation before executing it. Cursor drawing and button handling are stubbed.

The client starts with keyboard steering; F3 is a host shortcut that cycles
keyboard, normal mouse and reversed mouse. The title menu also selects these
three modes. The host maps window cursor coordinates into 640×350, applies the
verified callback transformation, and retains the separate LMB gun and RMB
missile controls. This does not reconstruct the original DOS mouse driver or
verify physical OS input delivery.
