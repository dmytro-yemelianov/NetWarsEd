# Reference Acquisition Notes

- Date: 2026-10-05
- Scope: Ingestion and corroboration of 9 reference archives for NetWars research

## Artifact Inventory and Corroboration

Nine reference archives were collected outside the repository to serve as targets, corroboration sources, and hypothesis references. None of these binary or archive assets are committed to git; they reside locally and are referenced solely by SHA-256 digests in `references/manifest.yaml`.

### 1. Primary Classic DOS Target (`netwars-dos-v206`)
- **Archive:** `NetWars_DOS_EN_v206.zip`
- **Archive SHA-256:** `f2482d038b3b4f052894a000182f4a46934c9fb9bc093297e5120b976a85561a`
- **Target binary:** `netwars.exe` (45,834 bytes)
- **Binary SHA-256:** `cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967`
- **Packaging:** PKLITE-compressed real-mode DOS executable (`CS:IP FFF0:0100`).
- **Provenance:** NetWars v2.06 (1993, Novell Inc., English, documented in `file_id.diz`). This binary is the pinned target for the `classic-dos` profile and DOSBox-X oracle stand.

### 2. Independent Corroboration Source (`netwars-novell`)
- **Archive:** `Net_Wars_(Novell_Inc).zip`
- **Archive SHA-256:** `cf0851c610ff190eb180ac8867f0f50477569775befa14f6da8c04f750e33914`
- **Target binary:** `Net_Wars_(Novell_Inc)/netwars.exe` (45,834 bytes)
- **Binary SHA-256:** `cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967`
- **Significance:** Independently acquired distribution archive containing byte-identical `netwars.exe`. Establishes cryptographic confidence in binary provenance without bit rot or tampering.

### 3. Unidentified DOS Build (`netwars-unidentified`)
- **Archive:** `netwars.zip`
- **Archive SHA-256:** `33190ed189755dc58b5a64a7736027749c7ff36400eba3be41b4f23eb81426c6`
- **Target binary:** `netwars.exe` (43,659 bytes)
- **Binary SHA-256:** `b43f9fea8b025ae3cf352c144a4b5b7606e8312a8c576f06762dbff69380fde4`
- **Status:** Different build of unverified origin and version. Excluded from scope.

### 4. Advanced NetWars Target (`advanced-netwars`)
- **Archive:** `Advanced-NetWars_DOS_EN.zip`
- **Archive SHA-256:** `7d23c50ea5e62f9ffe7d8c4626f73d50ed660bcf85009bd093ebb4150c70998c`
- **Binary:** `netwars/netwars.exe` (78,694 bytes)
- **Binary SHA-256:** `89a54136cfc3af1e8bab44f62cdbb4626f7d5a155bd608a42e75c676a59730a0`
- **Status:** Advanced NetWars release containing `nwdraw.exe`, `JTNWDraw.exe` (ship editor), and `kahn.vxd`. Target for future `advanced-dos` profile; out of scope for this package.

### 5. NetWarsGL Source Archives (`netwarsgl-source-*`)
- **Archives:**
  - `netwarsgl-src.zip` (`4e1f9631a1136e382fab8bc9248ce1023fa42bcaec109454f8fa8b6201fdbac2`)
  - `netwarsgl-src.tar.gz` (`31816a098cd41fa01fae0ffffdbf0751c8cb49dda49e377b400e1f5d5878c697`)
  - `netwarsgl-src.tar.bz2` (`3f2036d9f37151f3440bc62e77e7138f2940341746294cba3104aa90d88de664`)
- **Contents:** 191 C++ files, identical file manifest across archive formats.
- **License:** Non-commercial restriction (see `references/rights.md`).
- **Technical notes:** Contains no multiplayer/network code. Numeric constants (`constants.h`) reconstruct Advanced NetWars using floating-point and millisecond units. Serves as hypothesis reference only.

### 6. Observation Binaries (`netwarsgl-binary`, `nsxe`)
- **`netwarsgl-0.4.zip`:** Windows binary build (`d98308d2469dfcf09ca9e94c16570188a7e70a3426e8e772a4778562a6eb530c`).
- **`nsxe-0.4.zip`:** Predecessor project binary (`0cd586f1ea8d7295f9e1da6a1da13959850f3c13343e1538dcf2a7079362e857`).
- **Role:** Visual observation only.
