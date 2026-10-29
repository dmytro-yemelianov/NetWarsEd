# DOS spatial-table reconstruction evidence

The retained REA-corrected DOS image is read only for validation, never as a
source of committed table bytes. Its SHA-256 is
`79f5a7663f7804b507032c2ad26cd3cce6d40b407e66926b5bba4113aa89464b`.

`tools/ir/spatial_table.py` uses 100-decimal-place arithmetic: Machin's
formula for π, a Decimal Taylor series for sine, and truncation toward zero of
`sin(2πi/2048) * 16384`. It emits that sine sequence as
`NetWarsIR.Spatial.sineTable`; cosine is independently generated as the same
sequence shifted by 512 indices solely for optional evidence comparison. The
generated Lean file therefore derives from a mathematical formula, not from
artifact bytes.

Optional read-only validation checks 2,048 signed little-endian 16-bit values
at offset `0x112ca` (sine) and `0x122ca` (cosine), after first requiring that
exact image hash. This supports the **inference** that the inspected DOS
tables use that Q2.14 formula. It does not establish wider DOS flight/control
semantics, and is not sourced from NetWarsGL.

Run:

```sh
tools/ir/spatial_table.py --check \
  --reference out/verification/rea-20261028/unpacked-correct-offset.bin
```
