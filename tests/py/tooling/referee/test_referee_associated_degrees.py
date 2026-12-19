"""Analytic continuations outside the certified polynomial branch are unknown."""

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
THIRD = S.Rational(1, 3)


def held(name, degree, parameter=THIRD):
    return getattr(S, name)(degree, parameter, x, evaluate=False)


@pytest.mark.parametrize("name", ["assoc_laguerre", "gegenbauer"])
def test_finite_continuations_do_not_publish_false_findings(name):
    with precision(384):
        out = Checker(time.monotonic() + 4, 0).value(S.S.One, held(name, S.S.Half))
    assert out["status"] == "unknown", out


def test_zero_parameter_preserves_valid_negative_laguerre_extension():
    with precision(384):
        value = Evaluator({n: acb(-1), x: acb(arb(1) / 4)})(
            held("assoc_laguerre", n, S.S.Zero)
        )
        assert (value - acb(arb(1) / 4).exp()).contains(0)


def test_negative_gegenbauer_branch_is_conservatively_uncertified():
    # Do not choose among polynomial/analytic negative-degree extensions.
    with precision(384), pytest.raises(Uncertified):
        Evaluator({n: acb(-1), x: acb(arb(1) / 4)})(held("gegenbauer", n))
