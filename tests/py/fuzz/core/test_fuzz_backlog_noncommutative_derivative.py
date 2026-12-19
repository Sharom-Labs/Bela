"""Five whole legacy outcomes follow the existing uniform #28893 policy.

These are deliberate conservative differences, not five new mathematical
counterexamples: even valid scalar-like special cases remain unevaluated.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy as S
import sympy_bela.sympy as R
from core_adoption_expectations import adopted_expected, load_adoptions
from support.references.noncommutative_power_reference import (
    reference_noncommutative_power,
)

from just.fuzzing._fuzz_ops import outcome

DATA = load_adoptions("data/noncommutative_derivative_backlog.json")
CASES = DATA["cases"]


@pytest.mark.parametrize("ident", CASES)
def test_original_and_actual_minimum_match_literal_adopted_policy(ident):
    row = CASES[ident]
    old = outcome(row["case"], S)
    assert old == row["old"]
    assert old != row["expected"]
    assert outcome(row["case"], R) == adopted_expected(CASES, ident, old)


@pytest.mark.parametrize("ident", CASES)
def test_constructors_are_not_retargeted(ident):
    case = dict(CASES[ident]["case"], op="srepr")
    assert outcome(case, S) == outcome(case, R)


@pytest.mark.parametrize("expression", ["x**2", "sin(x)**x", "exp(x)", "(x+1)**(-2)"])
def test_commutative_controls_are_unchanged(expression):
    def run(lib):
        x = lib.Symbol("x")
        return lib.srepr(lib.diff(lib.sympify(expression), x))

    old = run(S)
    with reference_noncommutative_power():
        assert run(S) == old
    assert run(R) == old


def test_uniform_policy_includes_valid_constant_base_special_cases():
    def make(lib):
        x = lib.Symbol("x")
        b = lib.Symbol("B", commutative=False)
        return x, b, b**x

    x, b, expr = make(S)
    assert S.diff(expr, x) == expr * S.log(b)
    with reference_noncommutative_power():
        assert S.diff(expr, x) == S.Derivative(expr, x, evaluate=False)
    x, _, expr = make(R)
    assert R.diff(expr, x) == R.Derivative(expr, x, evaluate=False)
