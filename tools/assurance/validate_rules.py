#!/usr/bin/env bash
"""Self-executing Python script / validator."""
# ==============================================================================
# tools/assurance/validate_rules.py
# Validates simulation rule definitions against schema and assurance discipline.
# Usage: python3 tools/assurance/validate_rules.py [path-to-rule-or-dir ...]
# ==============================================================================
from pathlib import Path
import re
import sys

REPO_ROOT = Path(__file__).resolve().parent.parent.parent

REQUIRED_FIELDS = [
    "rule_id",
    "profile_id",
    "revision",
    "statement",
    "source_locator",
    "confidence",
    "input_domain",
    "observation_contract",
    "lean_definition",
    "rust_entry_point",
    "fixtures",
    "claims",
]

ALLOWED_CONFIDENCE = {"observed", "inferred", "proposed", "disputed"}
LEGACY_PROFILES = {"classic-dos", "advanced-dos"}

def parse_list(val_str: str) -> list:
    val_str = val_str.strip()
    if val_str.startswith("[") and val_str.endswith("]"):
        inner = val_str[1:-1].strip()
        if not inner:
            return []
        items = []
        for x in inner.split(","):
            x = x.strip().strip("'\"")
            if x:
                items.append(x)
        return items
    return [val_str.strip("'\"")]

def parse_yaml_simple(text: str) -> dict:
    """Lightweight stdlib parser for canonical single-document rule files."""
    data = {}
    current_key = None
    multiline_lines = []

    def flush_multiline():
        nonlocal current_key, multiline_lines
        if current_key and multiline_lines:
            data[current_key] = " ".join(multiline_lines).strip()
            multiline_lines = []
            current_key = None

    for line in text.splitlines():
        line = line.rstrip()
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue

        # Check for top-level key: value
        match = re.match(r"^([a-zA-Z0-9_]+)\s*:\s*(.*)$", line)
        if match:
            flush_multiline()
            k = match.group(1)
            v = match.group(2).strip()
            if v == ">" or v == "|":
                current_key = k
                multiline_lines = []
            elif v.startswith("[") and v.endswith("]"):
                data[k] = parse_list(v)
            elif v.startswith('"') and v.endswith('"') and len(v) >= 2:
                data[k] = v[1:-1]
            elif v.startswith("'") and v.endswith("'") and len(v) >= 2:
                data[k] = v[1:-1]
            else:
                data[k] = v
        elif current_key and (line.startswith("  ") or line.startswith("\t")):
            multiline_lines.append(stripped)
        elif line.startswith("  - ") or line.startswith("\t- "):
            # Bullet list item under current_key
            item = stripped[2:].strip().strip("'\"")
            if current_key:
                if not isinstance(data.get(current_key), list):
                    data[current_key] = []
                data[current_key].append(item)

    flush_multiline()
    return data

def load_known_claims() -> set:
    claims_path = REPO_ROOT / "assurance/claims.yaml"
    if not claims_path.exists():
        return set()
    claims = set()
    for line in claims_path.read_text().splitlines():
        line = line.strip()
        if line.startswith("- id:"):
            cid = line.split(":", 1)[1].strip()
            claims.add(cid)
    return claims

def validate_rule(path: Path, data: dict, seen_ids: dict, known_claims: set) -> list:
    errors = []
    
    # 1. Required fields
    for field in REQUIRED_FIELDS:
        if field not in data:
            errors.append(f"Missing required field: '{field}'")
        elif data[field] is None:
            errors.append(f"Field '{field}' cannot be empty")
        elif isinstance(data[field], str) and not data[field].strip():
            errors.append(f"Field '{field}' cannot be empty")

    # 2. Confidence vocabulary
    conf = data.get("confidence")
    if conf not in ALLOWED_CONFIDENCE:
        errors.append(
            f"Invalid confidence '{conf}'. Permitted values: {sorted(ALLOWED_CONFIDENCE)}"
        )

    # 3. Proposed cannot claim legacy profile
    prof = data.get("profile_id")
    if conf == "proposed" and prof in LEGACY_PROFILES:
        errors.append(
            f"Proposed rule may not claim legacy profile '{prof}'. "
            "Proposed rules are modern designs and cannot be filed as legacy properties."
        )

    # 4. Observed requires evidence manifest
    source = str(data.get("source_locator", ""))
    if conf == "observed":
        if "evidence/manifests" not in source:
            errors.append(
                f"Confidence 'observed' requires source_locator referencing evidence/manifests/*.yaml, got: '{source}'"
            )
        else:
            # Check manifest file exists if path looks concrete
            for token in source.split():
                if "evidence/manifests" in token and token.endswith(".yaml"):
                    manifest_path = REPO_ROOT / token
                    if not manifest_path.exists():
                        errors.append(f"Referenced evidence manifest not found: {token}")

    # 5. Inferred requires secondary source and digest
    if conf == "inferred":
        has_hash = bool(re.search(r"[0-9a-fA-F]{8,}", source))
        has_source = any(s in source for s in ["netwarsgl", "nsxe", "ghidra", "static"])
        if not (has_hash and has_source):
            errors.append(
                f"Confidence 'inferred' requires source_locator naming secondary source and digest, got: '{source}'"
            )

    # 6. Globally unique rule_id
    rid = data.get("rule_id")
    if rid:
        if rid in seen_ids:
            errors.append(
                f"Duplicate rule_id '{rid}' (already declared in {seen_ids[rid]})"
            )
        else:
            seen_ids[rid] = str(path)

    # 7. Claims must exist in assurance/claims.yaml
    claims = data.get("claims", [])
    if isinstance(claims, str):
        claims = parse_list(claims)
    if known_claims:
        for c in claims:
            if c not in known_claims:
                errors.append(
                    f"Claim '{c}' does not exist in assurance/claims.yaml"
                )

    # 8. Fixtures must exist in tests/fixtures
    fixtures = data.get("fixtures", [])
    if isinstance(fixtures, str):
        fixtures = parse_list(fixtures)
    fixtures_dir = REPO_ROOT / "tests/fixtures"
    if fixtures_dir.exists():
        for f in fixtures:
            f_path = fixtures_dir / f"{f}.json"
            if not f_path.exists():
                errors.append(
                    f"Fixture '{f}' not found in tests/fixtures/{f}.json"
                )

    return errors

def main() -> None:
    args = sys.argv[1:]
    if not args:
        args = ["spec/rules/"]

    files_to_check = []
    for arg in args:
        p = Path(arg)
        if not p.is_absolute():
            p = REPO_ROOT / p if (REPO_ROOT / p).exists() else p
        if p.is_dir():
            files_to_check.extend(sorted(p.rglob("*.yaml")))
        elif p.is_file():
            files_to_check.append(p)
        else:
            print(f"Error: target not found: {arg}", file=sys.stderr)
            sys.exit(1)

    # Ignore schema.yaml if present in rule files
    files_to_check = [f for f in files_to_check if f.name != "schema.yaml"]

    if not files_to_check:
        print("No rule files to validate.")
        sys.exit(0)

    known_claims = load_known_claims()
    seen_ids = {}
    total_errors = 0

    for file_path in files_to_check:
        try:
            content = file_path.read_text()
            data = parse_yaml_simple(content)
            errors = validate_rule(file_path, data, seen_ids, known_claims)
            if errors:
                total_errors += len(errors)
                print(f"Validation failed for {file_path}:", file=sys.stderr)
                for err in errors:
                    print(f"  - {err}", file=sys.stderr)
        except Exception as e:
            total_errors += 1
            print(f"Error parsing {file_path}: {e}", file=sys.stderr)

    if total_errors > 0:
        print(f"\nRule validation FAILED with {total_errors} error(s).", file=sys.stderr)
        sys.exit(1)

    print(f"All {len(files_to_check)} rule(s) validated successfully.")
    sys.exit(0)

if __name__ == "__main__":
    main()
