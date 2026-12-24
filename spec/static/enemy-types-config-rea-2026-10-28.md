# DOS v2.06 enemy type configuration evidence

Scope: static REA analysis of `out/verification/rea-20261028/classic-v206-unpacked-analysis.exe`, SHA-256 `eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`. This note covers only configuration/initialization and spawning, not AI decision functions.

## Source configuration table

The 48 initialized bytes at `DS:31a0` are four records of six little-endian words (`12` bytes each). Spawn selects record index `0..3`, then writes runtime type as `index + 1`; therefore the rows below are types 1 through 4. Exact words are retained as numeric configuration values until a consuming path proves their semantic name.

| type | word 0 | word 1 | word 2 | word 3 | word 4 | word 5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 2 | 1000 | 24 | 0 | `0x5854` | 100 |
| 2 | 2 | 700 | 24 | 0 | `0x5cfa` | 150 |
| 3 | 4 | 1100 | 32 | 1 | `0x61a0` | 200 |
| 4 | 8 | 900 | 32 | 1 | `0x6646` | 400 |

Spawner `0x15d86` copies word 1 into two per-enemy fields, word 2 into another field, word 4 into the model-pointer field, and word 0 into the field decremented by projectile hits. That establishes word 0 as hit count/HP: `2, 2, 4, 8`. In particular, type 3 has HP 4 and copied values `1100`, `32`, and model pointer `0x61a0`. The configuration/initializer evidence alone does not establish whether `1100` is a maximum speed, or whether `32` is a turn/acceleration limit; those names require the separate AI decision-path evidence.

Word 3 and word 5 are not copied by the observed spawn assignments. Do not invent a gameplay role for them from these values alone.

Evidence: raw table `ev_c52db037e0e6c8c27a1fd9bc38cb9f724cb8627aa133298121ddee96e7789dc4`; spawner `ev_07d0c137ce1bca824b242e12c9d64dcb73f92d2d8959bb37c1a345bae6cc045f`; projectile-hit/HP decrement path `ev_5480c976f876372f1e0f6cf09070e33e3bfe45eca2d50aaca79869e7381c3305`.

## Runtime slot initialization and spawn selection

Initializer `0x15ce6` clears eight enemy slots with stride `0x70`, zeroes the active/type word and selected fields, and writes the same three canonical basis vectors to every slot. Spawner `0x15d86` chooses the first inactive slot below `c306`, then scans up to four remaining quota words in round-robin order beginning at `c2fc & 3`; it decrements the selected quota before filling the slot. In the `c708 == 0` branch it forces runtime type 4, uses model pointer `6aec`, and changes a further runtime field to 4. Otherwise it uses the selected record index plus one as the runtime type and the table pointer above.

This is a genuine stage/mode override, but no name has been recovered for `c708`; the static observation does not justify treating it as a level number. The wider game setup derives the slot limit `c306` from `bf88`: it is `4` while `bf88 < 13`, otherwise `bf88 - 8` capped at `8`. Quota initialization and all stage semantics beyond those operations remain outside this note.

Evidence: initializer `ev_1c676927b694189d235e4c8216ddf13d45ac7aa2fa3129bb923c843f5f991b58`; spawner `ev_07d0c137ce1bca824b242e12c9d64dcb73f92d2d8959bb37c1a345bae6cc045f`; setup/main-loop evidence `ev_dcef69a5b12499dba1135cfee59330469b72ebdc82f8bd3b6da302272b379f62`.

## Model headers and collision scale

The model pointers in records 1–4 resolve to `DS:5854`, `DS:5cfa`, `DS:61a0`, and `DS:6646`. Their first 16-bit header words are all zero. Collision helper `0x133db` reads that first word's low byte as exponent `e`; it uses base `0x200` when `e <= 1` (otherwise shifts it by `e - 1`) and a second bound `0x60 << e`.

Thus all four built-in models—including type 3's `0x61a0` model—use the same observed collision scale: exponent `0`, base bound `0x200`, second bound `0x60`. Adding these existing type models needs no type-specific scale change to projectile or body-contact collision. This statement is limited to the scale branch; it does not claim total weapon/body parity.

Evidence: model-byte reads `ev_6682a3e3e186d8c468f42772c0c3d8a9235d975c654b4ca43050fe80bd89deb3`, `ev_91667ed4460fda31f369910b218214aadbca2ed5dd42121ba3ede4f3f65f774e`, `ev_9b37d41b2965c288e91e1a4bfb3223d0cc5936674e3f51ba02765653c86d98de`, `ev_19594d742225087cc70deaa0e2ec9d74c8d4dd8aa6900192f473c9909f0fde09`; collision helper `ev_5be68b3345686c12a1e3da3c5ddf848ce451c0136931da88c31f5fe35e51ee94`.

## Related initialized data

`DS:31d0` is 24 initialized zero bytes in this artifact. It is not populated by the analyzed configuration/spawn functions, so this note makes no waypoint claim from it.

Evidence: `ev_a737106303e5da591817b44b2ab39a1cb1bc7784b904096165fdfcb88459d44c`.
