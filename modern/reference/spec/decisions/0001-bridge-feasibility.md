# 0001: Rust-to-Lean bridge feasibility (Charon + Aeneas)

- Date: 2026-10-05
- Status: accepted
- Decision: **proceed** (do not fall back to `diff_tested`)

## Question

Can Charon and Aeneas extract the constructs the NetWars kernel depends on to
Lean that typechecks? Spec 11.3 says: if not, record the construct, drop the
kernel to `diff_tested` against the executable Lean specification, and decide
explicitly. This record is that gate, run before any kernel code exists.

## Answer

Yes. Every construct in the probe extracted with Charon and Aeneas, and the
generated Lean typechecks under Lean 4.31.0 against the Aeneas Lean library.
No Rust construct was rewritten, removed or weakened to get there.

Getting there needed four tool-configuration fixes (not construct changes).
They are listed under "Deviations from the task brief" together with the exact
error each one cured. Two of them mean the brief's Step 7 and Step 8, run
verbatim, do not pass.

## Toolchain (also in `assurance/toolchains.lock.json`)

| Component | Value |
| --- | --- |
| Rust (workspace) | `rustc 1.88.0 (6b00bc388 2025-06-23)` |
| Charon | `c8f15d7d658c86a95658f71ad99cddd4be002e04` (`charon version`: `0.1.279`) |
| Charon's own rustc | `nightly-2026-09-17` (pinned by Charon's `rust-toolchain`) |
| Aeneas | `557eff83ecef5083b98a52a94ca7fae63d6c1dab` (its `charon-pin` is the Charon commit above) |
| Lean | `v4.31.0` (project pin, equals Aeneas's `backends/lean/lean-toolchain`) |
| Lake | `5.0.0` |
| Mathlib (via Aeneas) | `fabf563a7c95a166b8d7b6efca11c8b4dc9d911f` (`v4.31.0`) |
| OCaml | opam switch `5.3.0` (`ocaml 5.3.0`) |

Aeneas's own Makefile refuses macOS's `make` 3.81; it was built with `gmake`
(Homebrew GNU make 4.4.1). Charon built with the system `make`.

### Where the binaries live, and how that is enforced

Other, unpinned Charon and Aeneas builds already exist on this machine:
`~/src/charon` (commit `a1d9890`) and `~/src/aeneas` (commit `74a460a`), both
from 2026-08-21 and in use by other projects. They are not the versions this
project pinned, and they were left untouched. The project therefore builds its
own pinned copies under `~/src/netwars-toolchain/`:

- `~/src/netwars-toolchain/charon/bin/charon` (commit `c8f15d7d658c`)
- `~/src/netwars-toolchain/aeneas/bin/aeneas` (commit `557eff83ecef`; its
  `charon` is a symlink to the Charon clone above, so Aeneas's own commit check
  is skipped, and the Charon HEAD was verified by hand to equal `charon-pin`)

The lock file is only true if what runs is what it records, so
`tools/extraction/extract.sh` enforces that correspondence instead of trusting
the caller. It defaults to the pinned location and, before it runs anything,
for each of Charon and Aeneas:

1. reads the expected commit from `assurance/toolchains.lock.json` (it is not
   written a second time in the script);
2. resolves the binary's real path, takes the git checkout it sits in
   (`<checkout>/bin/<tool>`) and compares that checkout's `HEAD` with the lock;
3. rejects a checkout with modified tracked files;
4. runs the binary's own version command and compares the commit it reports.

Any mismatch, a binary outside a git checkout, a binary that does not report
its commit, or a missing binary aborts with exit 1 before any extraction, and
the message names the expected and the found commit. `CHARON_BIN` and
`AENEAS_BIN` are still honoured, but an override goes through exactly the same
checks, so naming a different binary does not skip them. To change a pinned
version, change the lock file and rebuild; the script will not accept a binary
that disagrees with it. This makes an accidental run with an unpinned toolchain
fail loudly. It is not a proof of provenance; see the next paragraph.

**Path and output hygiene (added after review).** After verification the script
replaces `CHARON` and `AENEAS` with the absolute, symlink-resolved paths it
actually checked and runs those. Previously it kept the caller's spelling, so
with `CHARON_BIN=bin/charon` run from inside the Charon checkout it verified
that file, changed into the crate directory, and executed a different
`crates/netwars-probe/bin/charon` (reproduced with a planted script). Then, still
before invoking Charon, it deletes the crate's earlier output (`<crate>.llbc` and
every `.lean` whose second line is the `-- [<crate>]` marker Aeneas writes), and
it deletes the same files again on any non-zero exit through an `EXIT` trap.
Without this, a failed Charon run left an old `NetwarsProbe.lean` in place and
`lake build` passed against it, and a failed Aeneas run left a partial file that
silently omitted the function that failed, which `lake build` also accepted.
A toolchain-check abort happens before the clean-up and leaves existing output
alone. One consequence to keep in mind: with no generated file, `lake build` is
also green (4 jobs; the `GeneratedRust` library's glob matches nothing), so a
green `lake build` is not evidence that extraction ran. The exit status of
`extract.sh` is.

**What the guard does not prove.** It compares identity claims: a checkout's
`HEAD` and a binary's own report of its commit. It does not establish that the
executable that runs was compiled from the pinned source. Specifically:

- `bin/` is gitignored in both checkouts (as are `_build/` and `target/`), so
  the clean-tree check (`git diff --quiet HEAD`) says nothing about the
  binaries themselves. A binary rebuilt or replaced from other source sits
  invisibly in a clean checkout at the pinned commit.
- A binary that falsely reports the right commit passes. The reported commit
  is the binary's own claim, not a verified fact.
- `charon-driver`, the separate executable that `charon cargo` invokes, is
  never checked: not its location, not its commit. It is found beside the
  `charon` that was verified, and nothing more is asserted.
- Aeneas's `charon` symlink is not checked. `aeneas/charon` (gitignored) points
  at a Charon clone, and Aeneas compiles the OCaml library vendored from it
  (`vendored_dirs charon` in `src/dune`). `extract.sh` verifies neither where
  that link points nor where it pointed when Aeneas was built; that the Aeneas
  binary was built against the pinned Charon rests on the manual check noted
  above.
- `lean/lakefile.toml` pins the Aeneas Lean library with a second copy of the
  Aeneas commit (`rev`). It is not checked against the lock or against the
  binary, so extraction and typechecking can drift onto different Aeneas
  commits if one is changed without the other.

These are the gaps known today; the list is not a claim that nothing else is
missing.

## Constructs tested

All rows: Charon OK, Aeneas OK, generated Lean typechecks (`lake build`, exit 0).

| Construct | Probe item | Result |
| --- | --- | --- |
| Guarded i32 saturation, all arithmetic in i32 | `sat_add` | pass |
| `const` fixed-size array, 1024 elements, `[7; TABLE_LEN]` | `TABLE`, `TABLE_LEN` | pass (needs `-max-recdepth`, see below) |
| Global array lookup with computed index `(u16 >> 6) as usize` | `table_lookup` | pass |
| Single `while` loop reading through `&Store` | `lowest_match` | pass |
| **Nested** `while` loops, no control transfer between levels, mutation through `&mut` in the inner loop | `nested_apply` (added, see below) | pass |
| Struct mutation through `&mut` into an array of structs, `u16` wrap via `u32` | `bump` | pass |
| Structs containing `[Slot; 4]`, `bool`/`u16`/`i32` fields | `Slot`, `Store` | pass |

`#print axioms` on all five functions reports only `propext`,
`Classical.choice`, `Quot.sound`; no `sorryAx`. A `grep` of the generated file
finds no `axiom`, `opaque` or `sorry`. What that does and does not establish
about Aeneas's "unknown external definitions" warning is in Observation 6.

### What "pass" does not cover

The generated Lean typechecks. That shows the extraction is well formed, not
that it is semantically what the Rust does. I tried to spot-check `sat_add` by
`rfl` and `simp [sat_add]` and did not get them through quickly (the extracted
`Result` is not reducible by `rfl`). That belongs to the real proof work in
Task 10, not to this gate. Treat "typechecks" as exactly that.

## Negative controls: the gate can fail

A gate that cannot fail proves nothing, so the documented Aeneas limits were
run as scratch crates (not committed) and each is rejected with a precise
error. Each crate used the same `Store` as the probe.

| Construct | Charon | Aeneas | Exact error |
| --- | --- | --- | --- |
| `break 'outer` from the inner of two `while` loops | OK | **rejected**, exit 1 | `[Error] Breaks to outer loops are not supported yet` |
| `continue 'outer` from the inner of two `while` loops | OK | **rejected**, exit 1 | `[Error] Continue to outer loops are not supported yet` |
| `return` inside the inner of two `while` loops | OK | **rejected**, exit 1 | `[Error] Returns inside of nested loops are not supported yet` |

In each case Aeneas then prints `[Error] Ignoring the body of '<crate>::f'
because of previous error` and writes a *partial* file. A partial file is not a
success; the exit code is 1.

So the kernel rule "no `break`/`continue`/`return` that crosses a loop level" is
a real constraint of this toolchain, not a stylistic preference.

### Other shapes the real kernel needs (scratch, all accepted)

Run the same way, all extracted and typechecked:

| Shape | Result |
| --- | --- |
| `step(&mut Store, i32) -> Result<Outcome, StepError>` with an error enum, early `return Err(..)` outside any loop, `i64` widening multiply with saturating narrowing | pass |
| `enum Event { None, Hit(u8, i32), Spawn { slot: u8 } }` inside `[Event; 4]`, `Option<usize>` local, `&mut Log` push | pass |
| `const SIN_TABLE: [i32; 1024]` with 1024 distinct literals (the real sine table) | pass at `maxRecDepth 8192`, **fails at 2048** |
| `fn f(&mut Store, usize) -> Option<&mut Slot>` | pass (the generic-with-`&mut` limit did not trigger at this Aeneas commit) |
| `struct Wrap<T>`; `fn pick(&mut Store, usize) -> Wrap<&mut Slot>` | pass (same) |

The last two are informational: the project rule still forbids relying on them,
since the limit is documented upstream and may be reinstated.

## Deviations from the task brief

None of these changed a Rust construct. Each is the exact failure that forced it.

### 1. `charon cargo` needs `--preset=aeneas`

The brief's `extract.sh` ran `charon cargo --dest-file ...`. Charon succeeded;
Aeneas then refused the LLBC:

```
[Info ] Imported: .../lean/GeneratedRust/netwars-probe.llbc
[Error] Invalid option detected: the serialized crate was generated by Charon without the `--preset=aeneas` option. Please regenerate the crate by calling Charon with `--preset=aeneas`.
```

Fix: `"$CHARON" cargo --preset=aeneas --dest-file ...`. Aeneas's README states
this is mandatory.

### 2. LLBC file name decides the Lean module name

With `$CRATE.llbc` (`netwars-probe.llbc`) Aeneas wrote `Netwars-probe.lean`, a
hyphenated module name that cannot be imported without guillemets. Naming the
LLBC `netwars_probe.llbc` gives `NetwarsProbe.lean` (module
`GeneratedRust.NetwarsProbe`, namespace `netwars_probe`). The plan's Task 10
imports `GeneratedRust.NetwarsKernel`, which only works with the underscored
name. Fix: `LLBC="$ROOT/lean/GeneratedRust/${CRATE//-/_}.llbc"`.

### 3. `-max-recdepth 8192` for the 1024-element global

With Aeneas's default (`set_option maxRecDepth 2048` in the generated file),
`lake build` fails on the 1024-element global:

```
error: GeneratedRust/NetwarsProbe.lean:27:0: maximum recursion depth has been reached
use `set_option maxRecDepth <num>` to increase limit
use `set_option diagnostics true` to get diagnostic information
error: Lean exited with code 1
```

Line 27 is the declaration of `TABLE`:

```lean
@[global_simps, irreducible]
def TABLE : Array Std.I32 1024#usize := Array.repeat 1024#usize 7#i32
```

Isolated findings: it needs both attributes together (`@[global_simps]` alone
and `@[irreducible]` alone elaborate fine); the length at which it breaks is
between 256 (ok) and 512 (fails); `maxRecDepth 8192` fixes 1024 for both the
repeat form and the 1024-literal form. The literal form fails differently at
2048:

```
error: could not synthesize default value for parameter 'hl' using tactics
error: Tactic `simp` failed with a nested error:
maximum recursion depth has been reached
error: maximum recursion depth has been reached
```

Fix: pass `-max-recdepth 8192` to Aeneas (a documented Aeneas option that sets
the generated file's `set_option maxRecDepth`). The sine table must be re-checked
if it ever grows past 1024 entries.

### 4. The brief's Lean project could not verify anything

Step 8 says `cd lean && lake build` with the brief's `lakefile.toml`. Run
verbatim it fails before looking at any generated code:

```
info: NetWars: no previous manifest, creating one from scratch
info: toolchain not updated; already up-to-date
✖ [0/1] Running job computation
error: NetWars: some modules have bad imports
Some required targets logged failures:
- job computation
error: build failed
```

(`NetWars` has no root module file.) It would have been hollow even with one:
the lakefile did not require Aeneas, and `GeneratedRust/` was not part of any
library, so generated Lean was never compiled. Changes to make Step 8 a real
check:

- `lean/lakefile.toml`: added `[[require]] aeneas` pinned to the Aeneas commit
  (git, `subDir = "backends/lean"`), added a `GeneratedRust` library with
  `globs = ["GeneratedRust.+"]`, and made both libraries default targets.
- `lean/NetWars.lean`: a placeholder root module (Task 8 fills it in).
- `lean/lake-manifest.json`: committed; this is the lock for Aeneas, Mathlib and
  their dependencies. All nine transitive packages resolved to exactly the revs
  in Aeneas's own manifest.

That `GeneratedRust` is genuinely compiled is shown by item 3: the build failed
there until the fix.

### 5. Probe addition: a real nested loop

The brief's `lowest_match` has a doc comment saying "Nested loop", but the body
is a single `while`. Nested loops with no cross-level control transfer was one
of the four constructs the gate is supposed to prove, so the brief's probe as
written would have passed without testing it. `nested_apply` was **added**
below the brief's code; the brief's code is unchanged. It is the
hit-resolution shape: an outer and an inner `while`, the inner mutating the
store through `&mut` via `sat_add`, no `break`/`continue`/`return`.

```rust
pub fn nested_apply(store: &mut Store, targets: &[i32; 4]) -> u8 {
    let mut applied: u8 = 0;
    let mut i: usize = 0;
    while i < 4 {
        let mut j: usize = 0;
        while j < 4 {
            if store.slots[i].alive && store.slots[i].value == targets[j] {
                store.slots[i].value = sat_add(store.slots[i].value, 1);
                applied += 1;
            }
            j += 1;
        }
        i += 1;
    }
    applied
}
```

It extracts to two nested loop functions, `nested_apply_loop0` and
`nested_apply_loop0_loop0`, threading `Store × U8` through the loop state.

### 6. `extract.sh` refuses an unpinned toolchain

Added after review. The brief's script defaulted to `~/src/charon` and
`~/src/aeneas`, which on this machine are other projects' builds at other
commits, so a bare `extract.sh` would have extracted with compilers the lock file
does not record. The script now defaults to the pinned build and verifies every
binary, override included, against `assurance/toolchains.lock.json`; see "Where
the binaries live, and how that is enforced" above.

## Observations that affect later tasks

These are facts about the extracted output, not decisions.

1. **Names.** The module is `GeneratedRust.NetwarsProbe`; definitions live in
   namespace `netwars_probe` (snake case, from the crate). Task 10 writes
   `NetwarsKernel.GameState`; the actual qualified name will be
   `netwars_kernel.GameState`. The plan also says
   `lean/GeneratedRust/netwars-kernel.lean`; the file will be
   `NetwarsKernel.lean`.
2. **Generated Lean is gitignored** (`/lean/GeneratedRust/*.lean` already in
   `.gitignore`); `*.llbc` was added to the same block. CI must run
   `extract.sh` before `lake build`.
3. **Every arithmetic operation is a monadic obligation.** `a + b`, `i + 1`,
   `core.num.I32.MAX - b` extract to `Result`-valued binds, so each addition
   carries an overflow side condition to discharge in proofs.
4. **Mutation is threaded as values.** `bump(&mut Store, usize) -> bool`
   extracts to `Result (Bool × Store)`; `step` would extract to
   `Result (core.result.Result Outcome StepError × GameState)`. Task 10's
   theorem statement matches on `.ok (r', _)` / `.fail _`; in this Aeneas
   version `Result` is not an ordinary inductive and a `| .ok v =>` pattern did
   not elaborate in a spot check (`Invalid pattern(s): 'v' is an explicit
   pattern variable, but it only occurs in positions that are inaccessible to
   pattern matching`). Task 10's statement will probably need to be phrased
   through Aeneas's own spec machinery. This is unverified beyond that one
   attempt.
5. **Short-circuit `&&` duplicates branches** (`sat_add` repeats the `a + b`
   leaf three times). Harmless, but proof terms are longer than the Rust.
6. **Aeneas warns** `The crate contains extracted external, unknown
   definitions: we advise using the option -split-files to allow manually
   providing these definitions in separate files`, on every run. What is
   established: a `grep` of the generated file finds no `axiom`, `opaque` or
   `sorry`, and `#print axioms` on the five functions shows only the three
   standard axioms. What is **not determined**: which external definitions the
   warning refers to. Aeneas's `-print-unknown-externals`, the option meant to
   list them, crashes on this crate (`Failure "Can't convert the name of a
   tuple to a pattern"`, raised from Charon's `NameMatcher.name_to_pattern`), and
   no other way of enumerating them was tried. The progress output also reports
   `Translated trait declarations: 4/5` and `Translated trait impls: 4/8`
   (alongside globals 4/4, opaque functions 14/14, transparent functions 7/7).
   Each bar ends with a check mark, but I have no explanation for the trait
   counts not being n/n and I do not know whether they relate to the warning.
   So this record does not claim that nothing is unmodelled. It is open, and
   matters more for the real kernel than for this probe.
7. **Nightly cargo warns about the brief's workspace `Cargo.toml`** (`unused
   field license in workspace.package`, same for `publish`) because the member
   crate does not inherit them. Charon runs cargo from its nightly toolchain, so
   the warning appears during extraction; stable 1.88.0 `cargo build` is silent.
   Harmless.

## Cost of the gate

Reusing Mathlib: `lake build` needs the Mathlib `v4.31.0` oleans. On a fresh
machine run `lake exe cache get` from `lean/` first. Here, the nine packages
were APFS-cloned from an existing project with identical revs (verified against
`lake-manifest.json`) to avoid a re-download, which gives a result equal to a
fresh fetch. Charon took about 2 to 3 minutes to build and Aeneas about a minute (the
machine already had the nightly Rust toolchain and every opam package), and the
Aeneas Lean library about a minute once Mathlib was present.

## Reproduce

```bash
./tools/extraction/extract.sh netwars-probe     # -> lean/GeneratedRust/NetwarsProbe.lean
cd lean && lake build                           # Build completed successfully (1714 jobs).
```

## Consequence

The bridge is feasible for the construct set tested. The kernel proceeds on the
planned architecture (`verified-extracted` target, Task 10 gate). The kernel
rules in the plan's Global Constraints stay as written, with the loop rule now
confirmed by the three negative controls above.
