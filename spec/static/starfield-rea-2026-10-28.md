# DOS v2.06 star backdrop

The normal game loop invokes `0x146a3`, which iterates a direction table at
`DS:2302`: 256 signed 16-bit triples in full-color mode, or its first 64 in
the reduced mode. For each it computes dot products with the player's forward,
right and up basis vectors. Only a forward result greater than 11999 reaches
projection. The original projects `right * 512 / forward` horizontally and
`up * 384 / forward` vertically, with signed division truncated toward zero.
It draws one pixel, plus an adjacent pixel for even table indices. The star
directions are independent of player position. REA decompilation is retained
as `ev_0133be8acb7dae2fa4d15e95d3638e3d22da26b9b123a5c4b0e56fe23f91bc7b`,
and the projection helper analysis as
`ev_64af845458f514410e8fd5426641d43ce53ac368708975dea8162119960f31e5`.

The exact initialized table was read from the unpacked DOS MZ SHA-256
`eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.
REA byte evidence `ev_675ca50249fef7682c03cce7886760b8ea0cf3b689638385cd97b90972ecb121`
covers all 1,536 bytes; their SHA-256 is
`88497ab18d4dfc2403a9530acf7f3f1c84764d9df172a111100f96d136361073`.
The signed values are retained in `lean/NetWarsIR/StarTable.lean`; projection
is typed IR in `Star.lean` and is emitted to Rust. The mission client uses
that table in place of its invented lattice. Practice and combat preview modes
retain their lattice. The host scales DOS's 640×350 coordinates into the modern
viewport; its camera and scene now use matching perspective scales. The
client draws each star as one or two logical pixels rather than a GPU line.
The two pixels are clipped independently, so an even-index star whose first
pixel is just outside the left edge can still draw its second pixel. The
clipping mask is generated from Lean IR. Original `86f4` pixel clipping and
VGA mask instructions are recorded in REA
`ev_daa574b7ebf3d9d64493554d8ba4881979808b44b08bec503b80b61a131bedab`,
and the original field routine in
`ev_47f9335ca4473272dea6ef854929af251200b10b1fcd9f3ae4370f72df5499db`.

`check_starfield.py` executes original `0x146a3`, dot products and division in
Unicorn, intercepting only the final pixel routine before clipping. Across
**768** isolated stars and orientations DOS, Lean and Rust agree with zero
mismatches; the script checks all table words against the original MZ and also
verifies that the tested code was not changed by relocation. The retained 128
numeric observations run without the binary. This does not establish all VGA
clipping, palette behavior, timing, map geometry or full-game rendering.

`check_star_pixels.py` additionally compares the original `86f4` clipping and
VGA masks on **2,442** individual cases with Lean and Rust, plus **48** full
original `46a3` fields (408 visible pixels) in both star-count modes and with
multiple observer bases. It intercepts port operations and does not model VGA
hardware. The 640×350 GPU smoke test confirms the exact pixels for interior and
edge examples; whole-screen pixels, palette and wall-clock timing remain
unverified.
