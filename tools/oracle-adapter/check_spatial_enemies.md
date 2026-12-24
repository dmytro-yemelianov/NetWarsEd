# Isolated DOS enemy oracle

`check_spatial_enemies.py` executes original type-2 NPC update `0x64fa` and hostile projectile update `0x79c6` in Unicorn 2.1.4. It uses SS=DS because helpers dereference near stack pointers through DS, clears the known CRT/BSS range `DS:b04c..d4fc` per vector, disables sound, and sets observer basis zero to suppress rendering paths. It does not launch DOS or reimplement physics.

`fighter` accepts 22 entity words, player XYZ, tick, available flag; `hostile` accepts shot position/basis/ttl, player XYZ, shields. Both output raw numeric wires described by the active conformance protocol.

Run ordinary single requests through stdin, or compare the retained DOS MZ machine code with the Rust probe:

```sh
out/verification/flight-oracle/venv/bin/python \
  tools/oracle-adapter/check_spatial_enemies.py --check \
  --fixture crates/netwars-spatial/tests/fixtures/dos-enemies-v206.txt
```

`--check` executes 741 vectors: 606 fighter vectors (including 600 DOS-state-fed
trace steps over pursuit/flee directions, visual ages, tick `65535`, pool-full,
inactive, corpse-age, and 64-bit position inputs) and 135 hostile vectors
(TTL and asymmetric collision-band inputs). It fails nonzero on any wire-word
mismatch and writes `out/verification/spatial-enemies/oracle-report.json`.
The fixture is written only after a mismatch-free run and contains a compact
48-observation cross-section. Scope is deliberately limited: BSS is reset per
vector, `SS=DS` for near stack pointers, sound is disabled, zero observer basis
suppresses render paths, and `DS:b20e=1` suppresses body-ram/tumble. It is not
evidence for whole-game behavior.
