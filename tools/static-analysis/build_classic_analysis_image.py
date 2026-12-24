#!/usr/bin/env python3
"""Wrap the validated static v2.06 module in an explicitly DERIVED DOS MZ image.

The relocation list and SS/SP/CS/IP come from the packed stream's trailer.
No original file is changed and no game code is executed. The synthesized
header permits a measured 16-bit Ghidra import; it is not a captured process.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import tempfile

PACKED_SHA = "cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967"
RAW_SHA = "79f5a7663f7804b507032c2ad26cd3cce6d40b407e66926b5bba4113aa89464b"
ANALYSIS_SHA = "eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def build(packed, raw):
    if digest(packed) != PACKED_SHA or digest(raw) != RAW_SHA:
        raise ValueError("input identity mismatch; only the validated DOS v2.06 pair is supported")
    cursor = 0x330 + 44992
    relocation_start = cursor
    relocations = []
    while packed[cursor]:
        count = packed[cursor]
        segment = struct.unpack_from("<H", packed, cursor + 1)[0]
        cursor += 3
        for _ in range(count):
            offset = struct.unpack_from("<H", packed, cursor)[0]
            cursor += 2
            if segment * 16 + offset + 2 > len(raw):
                raise ValueError("relocation outside module")
            relocations.append((offset, segment))
    cursor += 1
    ss, sp, cs, ip = struct.unpack_from("<4H", packed, cursor)
    if cursor + 8 != len(packed) or cs * 16 + ip >= len(raw):
        raise ValueError("unexpected trailer or entry")
    header_size = ((64 + len(relocations) * 4 + 15) // 16) * 16
    size = header_size + len(raw)
    minimum = max(0, (ss * 16 + sp + 15) // 16 - (len(raw) + 15) // 16)
    header = bytearray(header_size)
    struct.pack_into("<14H", header, 0, 0x5A4D, size % 512, (size + 511) // 512,
                     len(relocations), header_size // 16, minimum, 0xFFFF,
                     ss, sp, 0, ip, cs, 64, 0)
    for i, pair in enumerate(relocations):
        struct.pack_into("<HH", header, 64 + i * 4, *pair)
    result = header + raw
    if digest(result) != ANALYSIS_SHA:
        raise ValueError("derived analysis image identity mismatch")
    provenance = {
        "authority": "static artifact derivation; not a DOS runtime memory dump",
        "packed_exe_sha256": PACKED_SHA,
        "compression_offset": 0x330,
        "compressed_input_bytes_consumed": 44992,
        "raw_sha256": RAW_SHA,
        "raw_bytes": len(raw),
        "relocation_table_file_offset": relocation_start,
        "relocations": [{"offset": o, "segment": s} for o, s in relocations],
        "registers_from_static_trailer": dict(ss=ss, sp=sp, cs=cs, ip=ip),
        "analysis_mz_header_bytes": header_size,
        "derived_analysis_exe_sha256": ANALYSIS_SHA,
        "limitations": [
            "The MZ header is synthesized for static analysis; only its module is decompressed game bytes.",
            "A verified loader import does not establish execution, timing, device behavior or gameplay compatibility.",
        ],
    }
    return result, provenance


def atomic_write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp = tempfile.mkstemp(prefix=".netwars-analysis-", dir=path.parent)
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(data)
        os.replace(tmp, path)
    finally:
        if os.path.exists(tmp):
            os.unlink(tmp)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--packed", required=True, type=Path)
    parser.add_argument("--raw", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    metadata = args.output.with_suffix(".provenance.json")
    inputs = {args.packed.resolve(), args.raw.resolve()}
    if args.output.resolve() in inputs or metadata.resolve() in inputs:
        parser.error("output must not overwrite an input")
    try:
        image, provenance = build(args.packed.read_bytes(), args.raw.read_bytes())
    except ValueError as exc:
        parser.error(str(exc))
    provenance["packed_path"] = str(args.packed.resolve())
    provenance["raw_path"] = str(args.raw.resolve())
    provenance["analysis_path"] = str(args.output.resolve())
    atomic_write(args.output, image)
    atomic_write(metadata, (json.dumps(provenance, indent=2) + "\n").encode())
    print(json.dumps(provenance, indent=2))


if __name__ == "__main__":
    main()
