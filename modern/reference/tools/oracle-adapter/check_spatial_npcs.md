# Isolated DOS NPC types 1/3/4 observation oracle

`check_spatial_npcs.py` calls original full NPC update `0x64fa` once in Unicorn
2.1.4 using the retained v2.06 unpacked MZ. It accepts JSONL containing a
22-word entity, HP, player position, tick, u32 RNG state, and raw target pointer.
It returns the original entity/HP/RNG changes and slot counters for enemy bullets
and missiles. Each record gets fresh BSS; sound is off, observer basis is zero,
and `b20e=1` suppresses player body-ram/tumble. This is a bounded conformance
wire for one guard, not a full-game claim.

`guard` is the bounded type-3 numeric wire: entity22 + player XYZ + u16 tick +
availability + waypoint XYZ (30 words), returning entity22 + fired + shot15
(38 words). It writes the waypoint to `DS:31d0`, uses the verified type-3 model
pointer `0x61a0` (header 0) and HP 4, and executes full original `0x64fa`.
