"""#30752: finite log arguments must also be known to exclude zero."""

import pytest
import sympy
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    "assumptions,expected",
    [
        ({"integer": True}, None),
        ({"nonnegative": True}, None),
        ({"finite": True}, None),
        ({"real": True}, None),
        ({"complex": True}, None),
        ({}, None),
        ({"zero": True}, False),
        ({"infinite": True, "extended_positive": True}, False),
        ({"infinite": True}, False),
        ({"positive": True}, True),
        ({"negative": True}, True),
        ({"finite": True, "nonzero": True}, True),
        ({"finite": True, "zero": False, "real": False}, True),
    ],
)
@pytest.mark.parametrize("evaluate", [False, True])
def test_log_finiteness_requires_nonzero(assumptions, expected, evaluate):
    # Includes every new original master assertion (integer, nonnegative,
    # zero, infinite positive, positive, negative, finite nonzero).
    a = s.Symbol("a", **assumptions)
    assert s.log(a, evaluate=evaluate).is_finite is expected


def test_original_114_deviation_is_a_real_zero_counterexample():
    for assumptions in ({"integer": True}, {"nonnegative": True}):
        old = sympy.Symbol("a", **assumptions)
        a = s.Symbol("a", **assumptions)
        assert sympy.log(old).is_finite is True  # 1.14 bug, not our target.
        assert s.log(a).is_finite is None
        assert s.log(a).subs(a, 0) is s.zoo
        assert s.log(a).subs(a, 0).is_finite is False
        assert s.log(a).subs(a, 1) == 0
        assert s.log(a).subs(a, 1).is_finite is True


def test_exact_zero_and_nonzero_controls():
    assert s.log(0, evaluate=False).is_finite is False
    assert s.log(1, evaluate=False).is_finite is True
    assert s.log(2).is_finite is True
    assert s.log(-2).is_finite is True
    assert s.log(s.I).is_finite is True
    assert s.log(s.oo, evaluate=False).is_finite is False
