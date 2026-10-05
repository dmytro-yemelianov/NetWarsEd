# Reference Rights and Intellectual Property Policy

## NetWarsGL Licence

From `README.sourcecode` in the NetWarsGL source distribution:

> "Do with it whatever you want, but don't use it to make money in any way. That means, don't sell the source code or code that contains portions of the code or binaries compiled from such code or code portions."

This is **not** an open-source licence: the non-commercial restriction propagates to derivative works. Furthermore, original Novell binary artifacts are proprietary and not freely redistributable.

## Operational Rules

To ensure strict intellectual property isolation and clean-room implementation integrity, the following five operational rules govern this repository (spec §3):

1. **No archives or binaries in repository:** No reference archive or executable may be committed. `.gitignore` unconditionally blocks `*.zip`, `*.tar.gz`, `*.tar.bz2`, and `*.exe`. Reference artifacts are identified solely by cryptographic digest in `references/manifest.yaml`.
2. **No code copying:** No file from `netwarsgl-src` may be copied into this repository, neither verbatim nor via line-by-line translation.
3. **No asset reuse:** GL assets (`sound/`, `models/`) are excluded. All models, sprites, audio, and visual assets are developed independently.
4. **Attributed numeric parameters only:** Individual numeric parameters may be recorded in profile YAML files as measured external facts about a third-party implementation, with explicit attribution and confidence rating (`inferred`). Recording an empirical constant is not copying creative expression.
5. **Specification-driven synthesis:** Rust and Lean implementations are written from domain behavioral specifications, formal state models, and black-box oracle observations, never by translating decompiled or third-party source code.

## Disclaimer and Risk Assessment

This document expresses project engineering policy, not formal legal counsel. While these rules substantially mitigate copyright and licencing risk, reading third-party source code to inform behavioral models remains derivation by inspection. The project consciously bounds and records this boundary.
