import pathlib
import subprocess
import sys
import tempfile
import textwrap

VALIDATOR = "tools/assurance/validate_rules.py"

def run(rule_text: str) -> subprocess.CompletedProcess:
    with tempfile.TemporaryDirectory() as d:
        p = pathlib.Path(d) / "r.yaml"
        p.write_text(textwrap.dedent(rule_text))
        return subprocess.run(
            [sys.executable, VALIDATOR, str(p)],
            capture_output=True,
            text=True,
        )

VALID = """
    rule_id: NW-R-0001
    profile_id: modern
    revision: 1
    statement: "A ship may fire only when its cooldown has reached zero."
    source_locator: "our decision; no original measurement"
    confidence: proposed
    input_domain: "any well-formed GameState and JointInput"
    observation_contract: "FireRejected{Cooldown} event, or ProjectileSpawned"
    lean_definition: NetWars.weaponPhase
    rust_entry_point: netwars_kernel::step::weapon_phase
    fixtures: [fire_at_cooldown_boundary, hold_fire]
    claims: [NW-M-002]
    known_deviations: []
"""

def test_valid_rule_is_accepted():
    r = run(VALID)
    assert r.returncode == 0, f"stdout: {r.stdout}, stderr: {r.stderr}"

def test_missing_field_is_rejected():
    bad = VALID.replace('source_locator: "our decision; no original measurement"\n', "")
    r = run(bad)
    assert r.returncode != 0
    assert "source_locator" in r.stdout + r.stderr

def test_unknown_confidence_value_is_rejected():
    r = run(VALID.replace("confidence: proposed", "confidence: verified"))
    assert r.returncode != 0
    assert "confidence" in r.stdout + r.stderr

def test_proposed_rule_may_not_claim_a_legacy_profile():
    r = run(VALID.replace("profile_id: modern", "profile_id: classic-dos"))
    assert r.returncode != 0
    assert "proposed" in (r.stdout + r.stderr).lower()

def test_observed_rule_requires_oracle_evidence():
    r = run(
        VALID.replace("confidence: proposed", "confidence: observed")
        .replace("profile_id: modern", "profile_id: classic-dos")
    )
    assert r.returncode != 0, "observed without an evidence manifest must fail"

def test_duplicate_rule_ids_are_rejected():
    with tempfile.TemporaryDirectory() as d:
        p1 = pathlib.Path(d) / "r1.yaml"
        p2 = pathlib.Path(d) / "r2.yaml"
        p1.write_text(textwrap.dedent(VALID))
        p2.write_text(textwrap.dedent(VALID))
        r = subprocess.run(
            [sys.executable, VALIDATOR, str(p1), str(p2)],
            capture_output=True,
            text=True,
        )
        assert r.returncode != 0
        assert "duplicate" in (r.stdout + r.stderr).lower()

if __name__ == "__main__":
    tests = [
        test_valid_rule_is_accepted,
        test_missing_field_is_rejected,
        test_unknown_confidence_value_is_rejected,
        test_proposed_rule_may_not_claim_a_legacy_profile,
        test_observed_rule_requires_oracle_evidence,
        test_duplicate_rule_ids_are_rejected,
    ]
    for test in tests:
        print(f"Running {test.__name__}...")
        test()
        print(f"  {test.__name__} PASSED")
    print("All validator tests passed.")

