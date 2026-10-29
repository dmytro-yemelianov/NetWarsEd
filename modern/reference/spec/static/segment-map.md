# NetWars v2.06 Static Segment Map

> Historical 2026-10-05 analysis, superseded for code/data addressing.
> The prior decompressor was started at file offset 0 and did not produce a
> faithful module. This document is retained as history, not current evidence.
> Use [the REA correction and findings](rea-2026-10-28.md) and the validated
> derived DOS MZ image described there. No runtime memory dump was produced by
> the old `dump_unpacked.sh`.

This document records the memory layout and segment boundaries of the unpacked NetWars v2.06 binary (`netwars.exe`), derived from the reproducible memory dump produced after the PKLITE self-decompression stub transfers control.

## 1. Provenance & Execution Context

| Attribute | Value |
|---|---|
| Source Executable | `netwars.exe` from `NetWars_DOS_EN_v206.zip` |
| Source SHA-256 | `cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967` |
| Unpacked Image | `out/unpacked.bin` |
| Unpacked SHA-256 | `5478c02a2bc706cc1cba63a6b05aa0d89842a20c1cb0b85dcff7936363de168a` |
| Image Size | 117,436 bytes (`0x1CABC`) |
| Compiler / Toolchain | Borland C++ Copyright 1991 Borland International |
| Processor Architecture | x86-16 Real Mode (8086 / 80286+) |
| Disassembler / Analyzer | Ghidra 12.1.3 Headless Analyzer (`x86:LE:16:Real Mode`) |

## 2. Segment Register State at Breakpoint

When the PKLITE decompressor completes in DOSBox-X, it executes a far return (`retf`) to the program's true startup entry point with the following register context:

| Register | Value | Rationale |
|---|---|---|
| `CS` | `0A00h` | Code segment base allocated by DOS above the PSP |
| `IP` | `090Ah` | True entry point (`_start`), entry into Borland `c0.asm` startup module |
| `DS` | `0A00h` | Initial data segment pointing to PSP (relocated to DGROUP by startup code) |
| `ES` | `0A00h` | Initial extra segment pointing to PSP |
| `SS` | `0000h` | Stack segment base relative to load module (set by runtime) |
| `SP` | Runtime | Initialized by startup sequence before calling application main |

## 3. Memory Layout & Section Boundaries

```
0x000000 ┌───────────────────────────────────────────────┐
         │ Header & Prefix Stub Area                     │
0x00090A ├───────────────────────────────────────────────┤
         │ Borland C++ Startup Code (c0.asm)             │
         │ - Installs exception handlers (INT 0/4/5/6)   │
         │ - Queries BIOS system clock (INT 1Ah)         │
         │ - Clears BSS data segment                     │
0x000A8B ├───────────────────────────────────────────────┤
         │ Core Game Engine Code Segment (_TEXT)         │
         │ - Fixed-point 3D transform routines           │
         │ - Entity iteration & state update loops       │
         │ - Ship rendering & vector line drawing        │
0x009565 ├───────────────────────────────────────────────┤
         │ Hardware & Input Abstraction Subroutines      │
         │ - BIOS keyboard service (INT 16h) at 0000:9565│
         │ - Mouse driver interface (INT 33h) at 957B    │
         │ - Mouse position/button polling at 9B2B       │
0x009C00 ├───────────────────────────────────────────────┤
         │ DOS OS & VGA Subsystem                        │
         │ - DOS file & memory services (INT 21h)        │
         │ - VGA video mode initialization (INT 10h)     │
         │ - Hardware port polling (IN AL, DX at BD54)   │
0x011A00 ├───────────────────────────────────────────────┤
         │ Initialized Data Segment (DGROUP / CONST)     │
         │ - Borland C++ runtime signature (0x11A76)     │
         │ - Angle trigonometry lookup table (0x11B1C)   │
         │ - Radial projection lookup table (0x1371C)    │
         │ - Game text & UI strings (0x147A6 - 0x16500)  │
0x01CABC └───────────────────────────────────────────────┘
```

## 4. Recognized Static Tables & Data

- **Angle / Trigonometry Scaling Table (`0x11B1C - 0x1231B`):**
  - Contains 256 16-bit word entries indexing angles from $0$ to $2\pi$.
  - Used for fast integer vector transforms without floating-point coprocessor emulation.
- **Radial Projection Table (`0x1371C - 0x13B1B`):**
  - Secondary lookup table matching radial geometry coefficients.
- **High Scores Identifier (`0x147A6`):**
  - ASCII string `"HISCORES.DAT"` for leaderboard persistence on DOS filesystem.
- **Game Mode Strings & Screen Text (`0x14800 - 0x16500`):**
  - Menu items: `"Single Player Mode"`, `"Multi Player Mode"`, `"Start new game"`, `"Spectate current game"`.
  - Control configuration labels: `"CURSOR KEYS/MOUSE Steer Ship"`, `"NUMBER PAD PLUS Radar zoom in"`.
  - HUD strings: `"SCORE: %6ld"`, `"PLAYER 1"`, `"Game Over"`.
