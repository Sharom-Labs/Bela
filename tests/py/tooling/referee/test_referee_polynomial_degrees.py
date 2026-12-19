"""Polynomial-domain guards must precede Arb analytic continuations."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import time

import pytest
import sympy as S

pytest.importorskip("flint")
from just.fuzzing._fuzz_self_check_math import Checker
from just.referee._referee import Evaluator, Uncertified, acb, arb, precision

n, x = S.symbols("degree x")


def held(name, degree):
    if name == "laguerre":
        return S.laguerre(degree, x, evaluate=False)
    return S.jacobi(degree, S.Rational(1, 3), S.Rational(2, 3), x, evaluate=False)


@pytest.mark.parametrize("name,degree", [("laguerre", S.S.Half), ("jacobi", -S.S.One)])
def test_invalid_points_do_not_become_self_check_findings(name, degree):
    with precision(384):
        out = Checker(time.monotonic() + 4, 0).value(S.S.One, held(name, degree))
    assert out["status"] == "unknown", out


@pytest.mark.parametrize(
    "degree,coefficient", [(-1, S.S.One), (-3, S.Rational(49, 32))]
)
def test_negative_integer_laguerre_extension_remains_valid(degree, coefficient):
    # L_-m(t)=exp(t)L_(m-1)(-t), so L_-1(1/4)=exp(1/4).
    with precision(384):
        value = Evaluator({n: acb(degree), x: acb(arb(1) / 4)})(held("laguerre", n))
        expected = acb(arb(1) / 4).exp() * (
            arb(int(coefficient.p)) / arb(int(coefficient.q))
        )
        assert value.is_finite() and (value - expected).contains(0)


def test_large_negative_laguerre_continuation_is_a_budget_skip():
    with precision(384), pytest.raises(Uncertified, match="budget"):
        Evaluator({n: acb(-1001), x: acb(arb(1) / 4)})(held("laguerre", n))
