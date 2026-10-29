# DOS v2.06 line graphics mode

The original single-player Graphics menu switches `22aa` between polygons and
lines. With line graphics, `082c` still projects vertices and culls back-facing
faces, but emits an edge for each visible polygon side. `8d2f` clears an
object-local edge table; `8d43` suppresses duplicate edges regardless of
direction. The first visible face to submit an edge determines its color, and
the first vertex determines its queue depth. In normal color mode, colors 0 and
8 become 7, colors 1–7 gain 8, and colors 9–15 stay unchanged. Faces already
containing two points retain their original color and behavior. REA evidence:
`ev_41d90fb84f26eaa6f83759b3bf96d60acc7f4e15b1fce50fa04ee16217ba9033`,
`ev_c2c6e81968d5522ff953e19e1b9252b6a48ac8977fa133885d28be1bc8f9638c`,
`ev_de9e4f974242b294f0dc987b885d8eeea0aeb873bf8eea51f632da2df724cf02`.

In this mode `0edc` prepends each queue entry instead of sorting by depth, so
models, shots and explosions are rendered in reverse submission order. The
original also uses 64 rather than 256 stars, 12 rather than 38 enemy/linked
explosion directions, and omits the HUD velocity indicator. Evidence:
`ev_66570e29d27c4ff179c17f05e326daa03ef6d6b1612f92a0328bd16d89410762`
and `ev_c87aeb07424ea8a5e61dfc2a3d7249c1be1fe3a2409b6f2600563ba6d73689a8`.
The client switches these paths when Graphics → Lines is selected and retains
the setting when a new game starts. Graphics → Polygons restores filled mode.

`check_wire_model_queue.py` compared **6,287** entries over **384** controlled
scenes using original and synthetic models; 160 synthetic observations are
retained without original assets. `NETWARS_WIREFRAME=1
check_mission_queue.py` compares original and Rust queues over **1,416**
consecutive mission frames in duel, maneuver and first-stage victory scenarios:
all **30,822** entries matched, including projectiles and explosions. The
ordinary filled-mode queue comparison was rerun separately.

The composed-frame oracles compare original raster instructions with the actual
Rust GPU renderer at 640×350. Line mode matched **33 mission frames** across
the same scenarios, loss, normal mouse and reversed mouse, **6 intro frames**,
**21 interstage frames**, **18 title/selector/postgame frames** and **10 menu
frames**: **88 frames and 19,712,000 logical pixels** in total. The original
state is manually initialized and supplied with controlled inputs; DOS string
formatting and some video helpers are substituted. These checks do not verify
unmodified startup, OS input, sound hardware, actual EGA/VGA output or every
possible view and mission state. Original models remain local.
