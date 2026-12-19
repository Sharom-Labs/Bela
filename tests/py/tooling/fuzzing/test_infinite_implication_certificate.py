import json
from pathlib import Path

import pytest

from just.fuzzing._fuzz_raw_boolean import substitution_equivalence


def test_substitution_keeps_implication_guard_at_infinity():
    m = pytest.importorskip("sympy")
    x, z = m.symbols("x z")
    seed = Path("tests/py/fuzz/document_seeds/subs-infinite-implication.json")
    case = json.loads(seed.read_text())
    guard = m.Ne(x + 10, x + m.Rational(1, 3), evaluate=False)
    held = m.ITE(m.Not(z), m.Implies(x, guard), m.false)
    proof = substitution_equivalence(m, case["desc"], case["arg"], held)
    assert proof["kind"] == "proven-by-exact-check"
    assert held.xreplace({x: m.oo, z: m.false}) is m.false
    proof = substitution_equivalence(m, case["desc"], case["arg"], m.Not(z))
    assert proof["counterexample"]["returned"] is True
    assert substitution_equivalence(m, case["desc"], case["arg"], z) is None
