"""Real SymPy timings must execute its own, unmodified expectations."""

import json
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CHILD = ROOT / "just" / "coverage/_conformance_speed_child.py"


class ReferenceEngineTests(unittest.TestCase):
    def test_reviewed_adoptions_only_apply_to_native_engine(self):
        # These functions deliberately diverge from 1.14. Running the native
        # expectations on real SymPy made the full slowdown guard exclude
        # these passing reference cases rather than compare their timings.
        cases = [
            ("functions/elementary/tests/test_hyperbolic.py", "test_asech"),
            ("solvers/tests/test_solveset.py", "test_nonlinsolve_abs"),
            ("series/tests/test_sequences.py", "test_SeqAdd"),
            ("series/tests/test_sequences.py", "test_SeqMul"),
        ]
        for engine in ("sympy", "sympy_bela"):
            for rel, name in cases:
                with self.subTest(engine=engine, test=name):
                    result = subprocess.run(
                        [
                            sys.executable,
                            str(CHILD),
                            "--engine",
                            engine,
                            "--min-time",
                            "0",
                            "--max-repeats",
                            "1",
                            "--timeout",
                            "60",
                            rel,
                            name,
                        ],
                        cwd=ROOT,
                        capture_output=True,
                        text=True,
                        timeout=90,
                        check=True,
                    )
                    outcomes = [
                        json.loads(line.removeprefix("RESULTS "))
                        for line in result.stdout.splitlines()
                        if line.startswith("RESULTS ")
                    ]
                    self.assertEqual(
                        outcomes, [{name: "pass"}], result.stdout + result.stderr
                    )
                    self.assertIn('SPEED {"test": "' + name + '"', result.stdout)


if __name__ == "__main__":
    unittest.main()
