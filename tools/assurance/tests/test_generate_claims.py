import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import generate_claims as g

BINDING = '''
  - id: NW-X-001
    statement: "Example."
    formal_proof:
      theorem: "NetWars.X"
      axioms: ["propext"]
    implementation:
      rust_test: "crates/demo/tests/unit.rs::works"
'''
TEST = ("demo", "unit", "works")


class ClaimStatus(unittest.TestCase):
    def status(self, proofs, passed, text=BINDING):
        return g.evaluate(g.parse_bindings(text)[0], proofs, passed)

    def test_passes_only_with_all_evidence(self):
        self.assertEqual(self.status({"NetWars.X": {"propext"}}, {TEST}), "pass")
        self.assertEqual(self.status({"NetWars.X": {"propext"}}, set()), "fail")
        self.assertEqual(self.status({}, {TEST}), "fail")

    def test_sorry_and_undeclared_axioms_fail(self):
        proofs = g.parse_axioms("'NetWars.X' depends on axioms: [propext,\n sorryAx]")
        self.assertEqual(self.status(proofs, {TEST}), "fail")

    def test_declared_status_never_becomes_pass(self):
        text = BINDING.replace("      axioms", "      status: unsupported\n      axioms")
        self.assertEqual(self.status({"NetWars.X": set()}, {TEST}, text), "unsupported")
        self.assertEqual(self.status({}, set(), text), "fail")

    def test_binding_cannot_assert_pass_or_omit_evidence(self):
        with self.assertRaises(ValueError):
            g.parse_bindings(BINDING.replace("      axioms", "      status: pass\n      axioms"))
        with self.assertRaises(ValueError):
            g.parse_bindings('\n  - id: NW-X-002\n    statement: "Empty."\n')

    def test_manifest_must_be_clean_and_current(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "seen.txt").write_text("dos")
            record = {"mismatches": 0, "files": {
                "observations": {"seen.txt": hashlib.sha256(b"dos").hexdigest()}}}
            manifest = root / "manifest.json"

            def problems(value):
                manifest.write_text(json.dumps(value))
                return g.manifest_problems(manifest, root)

            self.assertEqual(problems(record), [])
            self.assertTrue(problems({**record, "mismatches": 1}))
            self.assertTrue(problems({**record, "files": {"observations": {}}}))
            self.assertTrue(problems({"files": record["files"]}))
            (root / "seen.txt").write_text("edited")
            self.assertTrue(problems(record))
            (root / "seen.txt").unlink()
            self.assertTrue(problems(record))
            manifest.unlink()
            self.assertTrue(g.manifest_problems(manifest, root))


if __name__ == "__main__":
    unittest.main()
