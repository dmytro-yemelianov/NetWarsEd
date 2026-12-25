#!/usr/bin/env python3
"""Print the licences of every third-party crate linked into the released clients."""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CLIENTS = (["--manifest-path", "modern/Cargo.toml"],
           ["--manifest-path", "crates/netwars-client/Cargo.toml", "--features", "gui"])


def linked_crates(arguments: list[str], target: str) -> dict[str, dict]:
    metadata = json.loads(subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target, *arguments],
        cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout)
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    seen, queue = set(), [metadata["resolve"]["root"]]
    while queue:
        current = queue.pop()
        if current in seen:
            continue
        seen.add(current)
        queue += [dep["pkg"] for dep in nodes[current]["deps"]
                  if any(kind["kind"] is None for kind in dep["dep_kinds"])]
    return {name: packages[name] for name in seen if packages[name]["source"]}


def main(targets: list[str]) -> None:
    crates = {}
    for target in targets:
        for arguments in CLIENTS:
            crates |= linked_crates(arguments, target)
    texts: dict[str, list[str]] = {}
    print("Third-party software in the NetWarsEd clients\n")
    for package in sorted(crates.values(), key=lambda p: (p["name"], p["version"])):
        name = f'{package["name"]} {package["version"]}'
        print(f'{name}: {package["license"] or "see its licence file"}  {package["repository"] or ""}'.rstrip())
        folder = Path(package["manifest_path"]).parent
        for path in sorted(folder.iterdir()):
            if path.is_file() and path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")):
                texts.setdefault(path.read_text(errors="replace").strip(), []).append(name)
    for text, names in texts.items():
        print(f'\n{"=" * 78}\n{", ".join(dict.fromkeys(names))}\n{"-" * 78}\n{text}')


if __name__ == "__main__":
    main(sys.argv[1:])
