#!/usr/bin/env python3
"""JSONL Unicorn oracle for isolated NetWars v2.06 controller/flight math.

This never launches the DOS game. It maps a retained derived MZ image and calls
only selected near routines.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import struct
import sys
from pathlib import Path
from typing import Any

from unicorn import Uc, UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_16, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_AX, UC_X86_REG_CS, UC_X86_REG_DS, UC_X86_REG_ES, UC_X86_REG_EIP, UC_X86_REG_ESP, UC_X86_REG_SS

SHA256 = "eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4"
LOAD_SEG, DS_SEG, SS_SEG = 0x1000, 0x2122, 0x9000
BASE, RET_IP = 0x10000, 0xFFFE
CONTROLLER, BULLET, ROTATE, DOT, CROSS, SCALE = 0x1F3E, 0x302A, 0x8D92, 0x8E8A, 0x8ECA, 0x9021
FORWARD, RIGHT, UP, ROLL, PITCH, YAW = 0x22BA, 0x22C0, 0x22C6, 0x22CC, 0x22CE, 0x22D0
POSITION, VELOCITY, THROTTLE = 0x22D2, 0x2B02, 0x2AEC
ACTIVE, NORMAL_KEYBOARD, TUMBLE, BOOST, FIRE_GATE = 0x2AF0, 0x2AC6, 0xC05A, 0x2B8C, 0x2B88
SOUND_ENABLE, PROJECTILE_INHIBIT, PROJECTILE_SPECIAL, PROJECTILE_BASE = 0x2ACA, 0x2AE6, 0x2B8A, 0xBD68
KEYS = {"up": 0x3B8F, "down": 0x3B97, "left": 0x3B92, "right": 0x3B94,
        "shift_left": 0x3B71, "shift_right": 0x3B7D, "ctrl": 0x3B64, "fire": 0x3B80}


class ProbeError(ValueError):
    pass


def integer(value: Any, bits: int, field: str) -> int:
    if not isinstance(value, int) or isinstance(value, bool):
        raise ProbeError(f"{field} must be an integer")
    if not -(1 << (bits - 1)) <= value < (1 << (bits - 1)):
        raise ProbeError(f"{field} is outside signed {bits}-bit range")
    return value


def vec(value: Any, bits: int, field: str) -> list[int]:
    if not isinstance(value, list) or len(value) != 3:
        raise ProbeError(f"{field} must be a three-element array")
    return [integer(x, bits, f"{field}[{i}]") for i, x in enumerate(value)]


class Probe:
    def __init__(self, path: Path):
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != SHA256:
            raise ProbeError("image SHA-256 does not match the retained analysis target")
        if data[:2] != b"MZ":
            raise ProbeError("image is not MZ")
        self.uc = Uc(UC_ARCH_X86, UC_MODE_16)
        self.uc.mem_map(0, 0x200000, UC_PROT_ALL)
        self._load_mz(data)
        self.initial_image = bytes(self.uc.mem_read(BASE, len(data) - struct.unpack_from("<H", data, 8)[0] * 16))
        self.returned = False
        self.fire: list[dict[str, Any]] = []
        self.uc.hook_add(UC_HOOK_CODE, self._hook)

    def reset(self) -> None:
        """Restore relocated image memory before every externally supplied vector."""
        self.uc.mem_write(BASE, self.initial_image)
        self.fire = []

    def _load_mz(self, data: bytes) -> None:
        cblp, pages, relocs, header_paras, _, _, _, _, _, reloc_off = struct.unpack_from("<10H", data, 2)
        total = (pages - 1) * 512 + (cblp or 512)
        header = header_paras * 16
        if total > len(data) or header > total:
            raise ProbeError("invalid MZ header")
        self.uc.mem_write(BASE, data[header:total])
        for i in range(relocs):
            off, seg = struct.unpack_from("<HH", data, reloc_off + i * 4)
            at = BASE + (seg << 4) + off
            word = struct.unpack("<H", self.uc.mem_read(at, 2))[0]
            self.uc.mem_write(at, struct.pack("<H", (word + LOAD_SEG) & 0xFFFF))

    @staticmethod
    def linear(seg: int, off: int) -> int:
        return (seg << 4) + off

    def read(self, off: int, size: int) -> bytes:
        return bytes(self.uc.mem_read(self.linear(DS_SEG, off), size))

    def write(self, off: int, data: bytes) -> None:
        self.uc.mem_write(self.linear(DS_SEG, off), data)

    def i16(self, off: int) -> int:
        return struct.unpack("<h", self.read(off, 2))[0]

    def put_i16(self, off: int, value: int) -> None:
        self.write(off, struct.pack("<h", integer(value, 16, "i16")))

    def i32(self, off: int) -> int:
        return struct.unpack("<i", self.read(off, 4))[0]

    def put_i32(self, off: int, value: int) -> None:
        self.write(off, struct.pack("<i", integer(value, 32, "i32")))

    def v16(self, off: int) -> list[int]:
        return list(struct.unpack("<hhh", self.read(off, 6)))

    def put_v16(self, off: int, value: Any) -> None:
        self.write(off, struct.pack("<hhh", *vec(value, 16, "vec16")))

    def v64(self, off: int) -> list[int]:
        return list(struct.unpack("<qqq", self.read(off, 24)))

    def put_v64(self, off: int, value: Any) -> None:
        self.write(off, struct.pack("<qqq", *vec(value, 64, "vec64")))

    def _hook(self, _uc: Uc, address: int, _size: int, _data: Any) -> None:
        if address == BASE + BULLET:
            self.fire.append({"position": self.v64(POSITION), "velocity": self.v64(VELOCITY),
                              "throttle": self.i32(THROTTLE), "pitch": self.i16(PITCH), "yaw": self.i16(YAW)})
        if address == BASE + RET_IP:
            self.returned = True
            self.uc.emu_stop()

    def call(self, ip: int, args: list[int] = []) -> None:
        self.uc.reg_write(UC_X86_REG_CS, LOAD_SEG)
        self.uc.reg_write(UC_X86_REG_DS, DS_SEG)
        self.uc.reg_write(UC_X86_REG_ES, DS_SEG)
        self.uc.reg_write(UC_X86_REG_SS, SS_SEG)
        sp = 0xF000
        words = [RET_IP] + [x & 0xFFFF for x in args]
        self.uc.mem_write(self.linear(SS_SEG, sp), struct.pack("<" + "H" * len(words), *words))
        self.uc.reg_write(UC_X86_REG_ESP, sp)
        self.uc.reg_write(UC_X86_REG_EIP, ip)
        self.returned = False
        self.uc.emu_start(BASE + ip, 0, count=1_000_000)
        if not self.returned:
            raise ProbeError(f"routine 0x{ip:04x} did not return")

    def set_state(self, request: dict[str, Any]) -> None:
        basis = request.get("basis", {})
        if not isinstance(basis, dict):
            raise ProbeError("basis must be an object")
        self.put_v16(FORWARD, basis.get("forward", [0, 0, 16384]))
        self.put_v16(RIGHT, basis.get("right", [16384, 0, 0]))
        self.put_v16(UP, basis.get("up", [0, 16384, 0]))
        self.put_i16(ROLL, request.get("roll", 0))
        self.put_i16(PITCH, request.get("pitch", 0)); self.put_i16(YAW, request.get("yaw", 0))
        self.put_v64(POSITION, request.get("position", [0, 0, 0]))
        self.put_v64(VELOCITY, request.get("velocity", [0, 0, 0]))
        self.put_i32(THROTTLE, request.get("throttle", 0))
        self.put_i16(FIRE_GATE, request.get("fire_gate", 0))
        self.put_i16(ACTIVE, request.get("active", 1)); self.put_i16(NORMAL_KEYBOARD, request.get("normal_keyboard", 0))
        self.put_i16(TUMBLE, request.get("tumble", 0)); self.put_i16(BOOST, request.get("boost", 0))
        # Original 0x302a is safe in this isolated contract: no projectile
        # inhibit/special state, empty slots, and sound path disabled at 0x2aca.
        self.put_i16(SOUND_ENABLE, 0); self.put_i16(PROJECTILE_INHIBIT, 0); self.put_i16(PROJECTILE_SPECIAL, 0)
        self.write(PROJECTILE_BASE, b"\0" * (8 * 0x44))
        keys = request.get("keys", {})
        if not isinstance(keys, dict) or any(k not in KEYS for k in keys):
            raise ProbeError("keys has an unsupported name")
        for name, off in KEYS.items():
            if not isinstance(keys.get(name, False), bool):
                raise ProbeError(f"keys.{name} must be boolean")
            self.write(off, bytes([0x80 if keys.get(name, False) else 0]))

    def controller(self, request: dict[str, Any]) -> dict[str, Any]:
        self.set_state(request)
        ticks = request.get("ticks", 1)
        if not isinstance(ticks, int) or not 1 <= ticks <= 128:
            raise ProbeError("ticks must be an integer in [1,128]")
        self.fire = []
        for _ in range(ticks): self.call(CONTROLLER)
        return {"basis": {"forward": self.v16(FORWARD), "right": self.v16(RIGHT), "up": self.v16(UP)},
                "roll": self.i16(ROLL), "pitch": self.i16(PITCH), "yaw": self.i16(YAW), "position": self.v64(POSITION),
                "velocity": self.v64(VELOCITY), "throttle": self.i32(THROTTLE),
                "fire_gate": self.i16(FIRE_GATE), "shot": self.v64(PROJECTILE_BASE + 2) + self.v64(PROJECTILE_BASE + 0x1A) if self.fire else [0] * 6,
                "fire_trace_before_movement": self.fire}

    def math(self, request: dict[str, Any]) -> dict[str, Any]:
        fn = request.get("fn")
        a, b, out = 0x6000, 0x6010, 0x6020
        self.put_v16(a, request.get("a"))
        if fn == "rotate":
            self.put_v16(b, request.get("b"))
            self.call(ROTATE, [a, b, out, integer(request.get("angle"), 16, "angle")])
            return {"a": self.v16(a)}
        if fn == "dot":
            self.put_v16(b, request.get("b")); self.call(DOT, [a, b])
            ax = self.uc.reg_read(UC_X86_REG_AX) & 0xFFFF
            return {"value": struct.unpack("<h", struct.pack("<H", ax))[0]}
        if fn == "cross":
            self.put_v16(b, request.get("b")); self.call(CROSS, [a, b, out])
            return {"value": self.v16(out)}
        if fn == "scale":
            self.call(SCALE, [a, out, integer(request.get("shift"), 16, "shift")])
            return {"value": self.v64(out)}
        raise ProbeError("math fn must be rotate, dot, cross, or scale")


def default_image() -> Path:
    return Path(__file__).resolve().parents[2] / "out/verification/rea-20261028/classic-v206-unpacked-analysis.exe"


def request(image: Path, item: Any, probe: Probe | None = None) -> dict[str, Any]:
    if not isinstance(item, dict): raise ProbeError("JSONL record must be an object")
    probe = probe or Probe(image)
    probe.reset()
    op = item.get("op", "controller")
    if op == "controller": result = probe.controller(item)
    elif op == "math": result = probe.math(item)
    else: raise ProbeError("op must be controller or math")
    return {"target_sha256": SHA256, "op": op, "result": result}


def flight_words(image: Path, words: list[str], probe: Probe | None = None) -> str:
    if len(words) != 27 or words[0] != "flight":
        raise ProbeError("flight requires 19 state words and 7 flags")
    values = [int(word, 10) for word in words[1:]]
    state, flags = values[:19], values[19:]
    if any(flag not in (0, 1) for flag in flags):
        raise ProbeError("flight flags must be 0 or 1")
    request_data = {
        "basis": {"forward": state[6:9], "right": state[9:12], "up": state[12:15]},
        "position": state[0:3], "velocity": state[3:6], "pitch": state[15], "yaw": state[16],
        "throttle": state[17], "fire_gate": state[18],
        "keys": dict(zip(("up", "down", "left", "right", "shift_left", "ctrl", "fire"), [flag != 0 for flag in flags])),
    }
    result = request(image, request_data, probe)["result"]
    b = result["basis"]
    out = result["position"] + result["velocity"] + b["forward"] + b["right"] + b["up"]
    out += [result["pitch"], result["yaw"], result["throttle"], result["fire_gate"], int(bool(result["fire_trace_before_movement"]))]
    out += result["shot"]
    return " ".join(str(value) for value in out)


def self_test(image: Path) -> int:
    cases = [
        {}, {"keys": {"up": True, "left": True}, "ticks": 3},
        {"keys": {"shift_left": True}, "ticks": 2}, {"keys": {"fire": True}},
        {"op": "math", "fn": "rotate", "a": [16384, 0, 0], "b": [0, 16384, 0], "angle": 8},
        {"op": "math", "fn": "dot", "a": [16384, 0, 0], "b": [0, 16384, 0]},
        {"op": "math", "fn": "cross", "a": [16384, 0, 0], "b": [0, 16384, 0]},
        {"op": "math", "fn": "scale", "a": [1, -2, 3], "shift": 8},
    ]
    for n, case in enumerate(cases):
        if request(image, case) != request(image, case):
            raise ProbeError(f"self-test vector {n} was not deterministic")
    print(f"PASS: {len(cases)} isolated original-routine vectors deterministic", file=sys.stderr)
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--image", type=Path, default=default_image())
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test: return self_test(args.image)
    probe = Probe(args.image)
    for line_no, line in enumerate(sys.stdin, 1):
        if not line.strip(): continue
        try:
            if line.startswith("flight "):
                print(flight_words(args.image, line.split(), probe))
            else:
                print(json.dumps(request(args.image, json.loads(line), probe), separators=(",", ":"), sort_keys=True))
        except (json.JSONDecodeError, ProbeError, ValueError) as error:
            print(f"flight probe error at line {line_no}: {error}", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
