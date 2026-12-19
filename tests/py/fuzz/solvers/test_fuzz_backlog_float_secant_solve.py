"""A Float coefficient does not turn a removable secant pole into a root."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import text

FIXTURE = json.loads(
    (Path(__file__).parent / "data/float_secant_solve.json").read_text()
)
CASES = FIXTURE["cases"]


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_complete_raw_and_reviewed_solution_lists(row):
    reference = build(row["case"]["desc"], S)
    native = build(row["case"]["desc"], R)
    raw = ("ok", text(S.solve(reference, S.Symbol("x")), S))
    actual = ("ok", text(R.solve(native, R.Symbol("x")), R))
    assert raw == tuple(row["sympy"])
    assert actual == tuple(row["reviewed"])
    assert corrected(("solve.float-secant-cancellation", row["id"]), raw) == actual
    assert R.solve(native, R.Symbol("x")) == [-R.Symbol("y")]


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_exact_field_definition_and_only_generic_root(row):
    x, y = S.symbols("x y")
    expression = build(row["case"]["desc"], S)
    assert S.sec(x).rewrite(S.cos) == 1 / S.cos(x)
    # This identity is restricted to cos(x)!=0, the original expression's
    # domain. Do not pretend that a pole itself is a root. Use the actual
    # stored Float coefficient, not an invented exact decimal coefficient.
    coefficient = S.Rational(S.Float("-0.4"))
    assert coefficient != 0
    exact = expression.xreplace({f: S.Rational(f) for f in expression.atoms(S.Float)})
    reduced = exact.xreplace({S.sec(x): 1 / S.cos(x)})
    assert S.expand(reduced - coefficient * (x + y)) == 0
    assert S.expand(reduced.subs(x, -y)) == 0
    assert S.diff(reduced, x) == coefficient
    # The generic candidate is defined on the original domain; e.g. y=0
    # gives x=0 and cos(0)=1. Parameter values at a pole are not added roots.
    for lib in (S, R):
        expr = build(row["case"]["desc"], lib)
        assert expr.subs({lib.Symbol("x"): 0, lib.Symbol("y"): 0}).is_zero is True
        assert lib.cos(0) == 1
        assert expr.subs({lib.Symbol("x"): lib.pi / 2, lib.Symbol("y"): 0}) == lib.nan


def test_true_cosine_zeros_are_not_removed():
    # The shrinker also tried replacing sec(x) by 1. That is a DIFFERENT
    # equation with genuine cosine zeros, and is not part of this correction.
    outcomes = []
    for lib in (S, R):
        x, y = lib.symbols("x y")
        expression = 1 / (lib.Float("-2.5") / ((x + y) * lib.cos(x)))
        assert expression.subs({x: lib.pi / 2, y: 0}).is_zero is True
        outcomes.append(("ok", text(lib.solve(expression, x), lib)))
    assert outcomes[0] == outcomes[1]
    assert (
        corrected(("solve.float-secant-cancellation", "genuine-cosine"), outcomes[0])
        == outcomes[0]
    )
