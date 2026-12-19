"""A whole Piecewise rewrite inherits the existing nonfinite field guard."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from support.references.relational_nonfinite_reference import reference_safety_subset
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome
from just.fuzzing._fuzz_run import _clear

DATA = json.loads(
    (
        Path(__file__).resolve().parent / "data/relational_nonfinite_composed.json"
    ).read_text()
)
CASES = DATA["cases"]


@pytest.mark.parametrize("name", CASES)
def test_complete_literal_original_and_actual_minimum(name):
    row = CASES[name]
    native = outcome(row["case"], R)
    _clear(S)
    old = outcome(row["case"], S)
    assert old == row["old"]
    assert tuple(native) == corrected(("relational.nonfinite-composed", name), old)
    assert native == row["expected"]


@pytest.mark.parametrize("name", CASES)
def test_constructors_remain_identical(name):
    row = CASES[name]
    case = dict(row["case"], op="srepr")
    assert outcome(case, R) == outcome(case, S) == row["construction"]
    with reference_safety_subset():
        assert outcome(case, S) == row["construction"]


@pytest.mark.parametrize("name", CASES)
def test_admitted_nonfinite_specialization_exposes_the_unsafe_cancellation(name):
    before_expected = "Integer(1)" if name == "original" else "true"
    old_after_expected = "nan" if name == "original" else "false"
    for lib in (S, R):
        expr = build(CASES[name]["case"]["desc"], lib)
        point = {}
        for symbol in expr.free_symbols:
            if str(symbol) == "x":
                # No finiteness restriction excludes this existing API value.
                assert symbol.is_finite is None
                point[symbol] = lib.zoo
            else:
                point[symbol] = lib.Integer(1)
        assert lib.srepr(expr.subs(point, simultaneous=True)) == before_expected
        after = lib.simplify(expr).subs(point, simultaneous=True)
        assert lib.srepr(after) == (old_after_expected if lib is S else before_expected)
    # This is an exact nonfinite equality-protocol witness, not an Arb sample
    # at infinity or a theorem about arbitrary complex-infinity orderings.


@pytest.mark.parametrize("name", CASES)
@pytest.mark.parametrize("x", [-2, 1, 3])
def test_finite_specializations_remain_unchanged(name, x):
    results = []
    for lib in (S, R):
        expr = build(CASES[name]["case"]["desc"], lib)
        point = {
            symbol: lib.Integer(x if str(symbol) == "x" else 1)
            for symbol in expr.free_symbols
        }
        before = expr.subs(point, simultaneous=True)
        after = lib.simplify(expr).subs(point, simultaneous=True)
        assert lib.srepr(before) == lib.srepr(after)
        results.append(lib.srepr(before))
    assert results[0] == results[1]
