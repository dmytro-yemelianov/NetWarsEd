# NetWars → Lean 4 + Rust — handover

**As of:** 2026-10-29. This handover's original P0/P1 plan snapshot below is historical; the active implementation has since moved into `modern/`.
**Workspace:** `/Users/dmytro/github/NetWarsEd`, branch `main` (working tree contains extensive uncommitted user work; do not assume changes are disposable).

## What this project is

A NetWars implementation where **Lean 4 holds the executable specification** and **Rust holds the
production core**, built verification-first so nothing is thrown away when proofs arrive. NetWars is
both the real target and the vehicle for the method.

Read in this order:
1. `NetWars_Lean4_Rust_Plan_v0.1_UA.md` — the original v0.1 plan (Ukrainian prose, English identifiers)
2. `docs/superpowers/specs/2026-10-05-netwars-p0-p1-design.md` — the approved design, **binding authority**
3. `docs/superpowers/plans/2026-10-05-netwars-p0-p1.md` — 16-task implementation plan
4. `.superpowers/sdd/2026-10-05-netwars-p0-p1/progress.md` — the SDD ledger (gitignored; see below)

## Decisions the user made

| Question | Decision |
|---|---|
| Purpose | Both goals, **verification-first**: correct kernel first, game grows on top, no throwaway architecture |
| Lean↔Rust bridge | **Two-tier kernel** — small `netwars-kernel` inside the Aeneas subset, ordinary Rust everywhere else |
| NetWarsGL licence | **Reference only.** Read it for hypotheses; copy no code, no assets. Repo stays clean |
| Oracle | DOSBox-X stand is **in scope** for this package |
| Ontology / taxonomy | **In scope**, added after the initial plan |
| Static RE | **Ghidra authorised** |
| Execution | **Subagent-driven** — fresh implementer per task, reviewer after each, broad review at the end |

## Reference artifacts — IMPORTANT

Nine archives sit **untracked in the repo root** and must never be committed. `.gitignore` blocks
`*.zip`, `*.tar.gz`, `*.tar.bz2`, `*.exe`. Never `git add -f` them.

- **`classic-dos` target:** NetWars **v2.06, 1993, Novell Inc.**, inner `netwars.exe` 45834 bytes,
  SHA-256 `cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967`. Byte-identical across two
  independent archives — real provenance corroboration. **PKLITE-packed**, entry `CS:IP FFF0:0100`.
- `netwars.zip` holds a *different*, unidentified build (43659 b). Out of scope.
- `Advanced-NetWars_DOS_EN.zip` → the `advanced-dos` target plus a ship editor. Out of scope.
- `netwarsgl-src.*` → 191 C++ files. **Non-commercial licence** ("don't use it to make money in any
  way"), propagates to derivatives. **No multiplayer code at all.** Its `constants.h` reconstructs
  *Advanced* NetWars (HUD strings are `ADNW_`-prefixed), in float/milliseconds, and the author calls
  his own collision detection "really really bad". It is a hypothesis source, never an authority.

## Historical P0/P1 snapshot (2026-10-05)

Commits on top of the initial commit:

```
8dbe502 fix: extract.sh never leaves stale output; record states only what the guard proves
e0366f2 fix: make extract.sh refuse any toolchain that is not the pinned one
9cc01b2 feat: prove Charon/Aeneas handles the kernel's required constructs
60e5214 Add P0+P1 implementation plan; extend spec with ontology and static analysis
d1e06fc Add P0+P1 design spec and reference-artifact guard
```

**Task 1 (the feasibility gate) PASSED.** Charon + Aeneas extract the probe crate and the generated
Lean typechecks. The two-tier design is viable; no fallback to `diff_tested` is needed.

**Task 1 is complete and its review is clean.** Two fix rounds were required: the first because
`extract.sh` defaulted to unpinned toolchains, the second for two overclaims in the decision record
plus a stale-output bug and a verified-path-vs-executed-path gap. The re-review confirmed all four
addressed with no new breakage.

This section records the state when this file was first written. It is not the current project status.

## Current implementation status (2026-10-29)

The active product is the modern Rust 3D NetWars implementation under `modern/`; the original/classic
implementation is frozen under `frozen/classic-20261029/`. Keep new work in `modern/` and its
`modern/reference/` workspace unless the user explicitly redirects scope. The reference DOS/REA
materials and verification fixtures are retained to support behavior reconstruction.

The 60 Hz mission path is implemented through Lean 4 IR → generated Rust, with Rust orchestration for
flight, combat, spawn cadence, weapons, collisions, pickups, and presentation. The modern runtime uses
the reference client's `spatial-only` feature and does not pull the old planar kernel/recording crates
into its normal dependency tree. The sine table remains only in the legacy/reference kernel and its
checks; the modern 3D path does not need it.

Recent maintainability work:

- `Game` runtime sessions are represented by mutually exclusive `Legacy | Mission | Practice` enum
  variants; large session payloads are boxed.
- `Game::frame` delegates to `game/active.rs`, `game/postgame.rs`, and `game/practice.rs`.
- Spatial presentation is split into `presentation.rs` (facade), `presentation_world.rs`,
  `presentation_backdrop.rs`, `presentation_projectiles.rs`, `presentation_entities.rs`,
  `presentation_screens.rs`, and `presentation_hud.rs`.
- Spatial geometry is split into `geometry.rs` helpers plus `geometry_text.rs`, `geometry_hud.rs`,
  `geometry_models.rs`, and `geometry_primitives.rs`.
- High-arity renderer calls now use `MissionInstrumentState` and `ExplosionRender` structs.
- Profiling-guided zero-allocation hot paths: `SmallPoints` inline face buffer (`[Point2D; 6]`),
  stack arrays for projected/smooth model vertices (`[None; 48]`), stack vertex validation before
  backface culling, and stack-buffered span points in classic raster.
- In smooth combat mode, scene construction latency p95 dropped from 54.7 µs to 17.2 µs (~68% reduction).
- Frozen classic code has not been changed by these refactors.

Validation run after the renderer optimization and decomposition:

- `CARGO_TARGET_DIR=target/modern ./modern/tools/check.sh` — passed, including all 78 modern tests,
  formatting, dependency guard, spatial-only check, and Clippy with warnings denied.
- `CARGO_TARGET_DIR=target/modern cargo test --locked --manifest-path modern/reference/Cargo.toml -p netwars-client`
  — passed all 52 unit tests, 51 spatial integration tests, DOS raster, model queue, and presentation fixtures.
- Strict reference-client Clippy (`cargo clippy ... -p netwars-client --lib -- -D warnings`) — passed.
- Native Unicorn differential verification (`check_dos_mission.py`, `check_control60_dos.py`,
  `check_flight60_dos.py`, `check_missile60_dos.py`, `check_enemy60_dos.py`) — 0 mismatches over
  648 victory ticks, 2,291 defeat ticks, and 2,400 attitude comparisons.
- Release GPU smoke — 480 frames, simulation tick 178, 3624 batched vertices at 120 FPS.

Next recommended work:
- Expand 60 Hz mission test scenarios and verify additional enemy type phase transitions against DOS machine code.
- Optimize modern GPU vertex batching (`batch.rs`), evaluating inline vertex caching for static geometry or multi-threaded command translation if scene complexity grows.
- Profile and audit audio latency and tone transition queues under continuous combat sound effects.

## Resuming

Read `modern/README.md`, then `modern/reference/README.md` and `modern/tools/check.sh` before changing
the implementation. Use `REA` evidence and existing DOS fixtures when reconstructing original
behavior. Preserve the frozen classic tree and the user's uncommitted work.

## Toolchain — built and pinned

Built from source into **`~/src/netwars-toolchain/`** (NOT `~/src/charon` and `~/src/aeneas`, which
exist at other commits and belong to other projects — leave those alone):

- Charon `c8f15d7d658c86a95658f71ad99cddd4be002e04`, Aeneas `557eff83ecef5083b98a52a94ca7fae63d6c1dab`
- OCaml switch 5.3.0, Lean `v4.31.0` (per-project via elan), Rust 1.88.0
- All recorded in `assurance/toolchains.lock.json`

`tools/extraction/extract.sh` verifies both binaries against that lock file on every run and aborts on
mismatch. Run it as `./tools/extraction/extract.sh <crate-name>`.

## Hard-won facts — do not relearn these

1. **`charon cargo` needs `--preset=aeneas`** or Aeneas rejects the LLBC.
2. **Aeneas needs `-max-recdepth 8192`** — a 1024-element global array (the sine table) blows the
   default 2048.
3. **The LLBC filename must be underscored.** `netwars-probe.llbc` yields an un-importable
   `Netwars-probe` module; `netwars_probe.llbc` yields `NetwarsProbe`.
4. **`lake build` is green with nothing generated at all** (4 jobs vs 1714). A green Lean build is NOT
   evidence that extraction ran.
5. **A failed Aeneas run writes a partial file** that silently omits the failing function — and
   `lake build` was green against it. `extract.sh` now clears generated output before extracting and
   on any non-zero exit.
6. **Cross-level `break`/`continue`/`return` really are rejected** by Aeneas, with documented errors.
   The gate discriminates; it does not pass everything.
7. **Plain `[]` indexing is fine in the kernel** where the index is provably in range — Aeneas
   discharges it as a proof obligation. Do not switch to `.get()` + `Option`; that adds error branches
   which obscure the proofs.

## Rulings made on the user's behalf

Twelve are recorded in the ledger, each with what it costs if wrong. The ones that bind future work:

- **Task 1 seeds `assurance/claims.yaml`** (all seven claim IDs at `not_run`) because Tasks 8, 10 and
  15 write it before Task 13 creates it.
- **Task 8 creates `lean/NetWars.lean`** — the plan lists it as Modify but nothing created it.
- **Task 11 adds serde + serde_yaml as regular deps** of `netwars-core`; the plan declared them
  dev-only. `netwars-kernel` stays dependency-free.
- **Task 10's Lean snippet is known-unverified.** Extracted names are `netwars_kernel.*` /
  `NetwarsKernel.lean`, and the plan's `.ok`/`.fail` match did not elaborate on a spot check.
- **Task 13's CI must** run `lake exe cache get` and `extract.sh` before `lake build`; assert the
  generated modules actually exist (see fact 4); assert `lean/lakefile.toml`'s Aeneas `rev` agrees with
  `toolchains.lock.json`; and know its generator will overwrite the claims.yaml seed header.
- **`[]` indexing stays** (fact 7 above), which affects Tasks 2–7.

## Deferred minors

Six are parked in the ledger for the final whole-branch review — the `[7; N]` placeholder table vs a
1024-literal one, uncommitted scratch crates behind the negative controls, a Mathlib "equal to a fresh
fetch" overclaim, Charon's `nightly-2026-09-17` missing from the lock, the `GeneratedRust` default
target with gitignored sources, and `verify_tool`'s three `python3` calls.

## The discipline that matters most

Everything in this project turns on **never claiming more assurance than was measured**:

- Claim statuses in `assurance/claims.yaml` are **generated from CI results, never hand-written**.
  There is no `verified` value and no boolean flag.
- `proposed` (our decision) may never be filed under `classic-dos` or `advanced-dos`.
- Promotion to `observed` requires an **oracle evidence manifest**. A disassembly listing is a
  hypothesis about intent, not a measurement.
- **Nothing about the original DOS game has been measured yet.** No behaviour has been observed.
- Generated Lean is never hand-edited to make it build.
- If a proof is intractable, do not weaken the theorem and keep its name — record the obstacle and mark
  the claim `not_run`.

Task 1's review found two honesty defects of exactly this kind (a decision record claiming an unpinned
extraction was "not possible", and concluding "nothing is unmodelled" from a clean grep). Both were
fixed. Expect this failure mode and look for it.

## Resuming

The SDD ledger at `.superpowers/sdd/2026-10-05-netwars-p0-p1/progress.md` is gitignored scratch and
will not survive `git clean -fdx`. If it is gone, rebuild from `git log` and this file. Tasks with a
`Task <N>: complete` line are done; resume at the first without one.

To continue: invoke `superpowers:subagent-driven-development` against
`docs/superpowers/plans/2026-10-05-netwars-p0-p1.md` and resume at the first incomplete task.
