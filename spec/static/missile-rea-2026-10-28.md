# DOS v2.06 spatial weapons — REA evidence

Original EXE SHA256 `cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967`;
derived analysis MZ SHA256 `eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.
Addresses below are Ghidra linear addresses in the derived image.

The initial launch-only inspection left movement unresolved. The subsequent
main-loop path establishes `0x166f0` as the four-slot missile updater; `0x13114`
is the separate eight-slot bullet updater. Field +64 = 12 is the explosion
particle count, **not TTL**. The [executable behavioral specification](../spatial-weapons.md)
records the final reconstruction and its explicit scope.

| Routine | Role | REA Evidence |
|---|---|---|
| `0x118e6` | Main order; initial ammo 16; controller, bullets, AI, missiles | `ev_dcef69a5b12499dba1135cfee59330469b72ebdc82f8bd3b6da302272b379f62` |
| `0x15fe9` | Launch gates, four-slot allocation, ammo, basis and target selection | `ev_533f4003c39a35afbbf6fc28b3bc2bdcf3e0562fc4043fc8595709ff179ba0dd` |
| `0x164fa` | Enemy update and center-of-view acquisition gate | `ev_88a71cdc98a2c47369d62c2c862cc7b38b215d5f03194e9382822af6493cb1e0` |
| `0x166f0` | Missile lifecycle, lost target, contact, damage 16, explosion | `ev_6bd87660c0af79a1fea8d9d7136834c2fbd9702e3ccbe351f955ff0404d95713` |
| `0x17312` | Target guidance and contact-distance scale | `ev_ae11794e4f6a76afea211693e0afe0f7d67246c7b59a7687d134c82fc787748c` |
| `0x17312` assembly | Signed shifts, zero-to-one turn, angle/speed bounds | `ev_4d3c9fad8a0027935539c228ccd5374bc90ab83521cfd25dec0ba0efe0ea7db4` |
| `0x10dca` | Object rotations, forward speed, render preparation | `ev_319356697d5a783783188c2ae515a119eb16b0be8635d60b13e83bd0ab551da1` |
| `0x19064` | Signed basis × speed into 64-bit vector | `ev_d9f0d3bf5dc6d4cc772081c30afb678d12cd66bd0db74ed3a5ddc90dc5cc3c22` |
| `0x19241` assembly | Normalize downward via middle-word comparisons | `ev_d8e3482a206c51b4c9b1002c96f27c2b894220d2c0da091cceb61c24c373f845` |
| `0x1919f` assembly | Normalize upward, limit 8 | `ev_9e18e3c9c3b93f6ff1b307510e5de2c7e0e42684a161b97b9eaae95ed619f810` |
| `0x1082c` | Distance scale and view projections before graphics branch | `ev_639fe578ac8356f0d23b28a5a0dd119c4e13c7e4b305763e3d2874f1e84c6ae7` |
| `0x167f3` | Explosion counter and particle renderer | `ev_bfee8f29c04532b1e8308f17b4cd98d92461ccf921f0b6af9b269474056b77bf` |
| model header `0x2944a` | Numeric model exponent 0; geometry not reused | `ev_cd33c1f147b0ec880ae8e92cfcdc78853af9ab6f777edfd2c2fca07d69ff59db` |
| `0x133db` assembly | Bullet oriented-box contact and inclusive bounds | `ev_f592f76eccdcf74f05c79c75a06c7e673bf4a2268d3a41c57242aa05e2917db7` |
| `0x13114` | Gun damage 1, impact counter -8, target ordering | `ev_5480c976f876372f1e0f6cf09070e33e3bfe45eca2d50aaca79869e7381c3305` |
| `0x145c6` | Match score and formatted score string; isolated probe excludes this | `ev_13709d3aaed9aed3983505dc127227046cff95b2c0585f687e49b04016dd3687` |

Observed layouts: missile slots `DS:cb32 + index*0x70`, active +0,
position +2 (3×64), basis +40/+46/+4c (hex, 3×signed16 each), pitch/roll/yaw
+52/+54/+56, model pointer +58, phase +5a, speed +5c, turn limit +5e,
max speed +60, acceleration +62, explosion particles +64, HP +66,
target pointer +6e. +32 is view-distance scale while flying and explosion age
while phase=-1. Launch copies position plus up scaled by `2^8`; no inherited
velocity field is used by missile motion.

Static observations remain distinct from execution. The isolated CPU comparison
subsequently matched 866 missile updates and 149 bullet contacts (model exponent
0) against generated Rust. Scope: normal weapons, explicit synthetic observer
and scoring isolation; complete DOS update cadence, input IRQ timing, world/map,
enemy AI and whole-game equivalence remain unresolved.
