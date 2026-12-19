"""#30866: reject numerical NaN residuals, not valid Piecewise branches."""

import pytest
from sympy_bela.sympy import (
    Abs,
    Eq,
    Float,
    Ne,
    Piecewise,
    Rational,
    S,
    checksol,
    integrate,
    log,
    solve,
    symbols,
)


def test_complete_original_issue_26503():
    # Every assertion of the pinned-master original; native imports only.
    x = symbols("x")
    a, b = symbols("a b")
    assert checksol(b**x * log(a) - b**x * log(b), {b: 0 ** (1 / x)}) is False
    assert solve([b**x * log(a) - b**x * log(b)], exclude=(x,)) == [{a: b}]
    assert integrate((a**x) / (b**x), x) == Piecewise(
        (a**x / (b**x * log(a) - b**x * log(b)), Ne(a, b)), (x, True)
    )
    pw = Piecewise((x - 1, x > 0), (S.NaN, True))
    assert checksol(pw, x, 1) is True


@pytest.mark.parametrize("a", [2, 3, Rational(3, 2)])
def test_invalid_logarithmic_candidate_never_becomes_a_zero(a):
    x, b = symbols("x b")
    assert checksol(b**x * (log(a) - log(b)), {b: 0 ** (1 / x)}) is False


@pytest.mark.parametrize("value", [1, 2, 3])
def test_piecewise_nan_in_an_unselected_branch_does_not_reject_a_root(value):
    x = symbols("x")
    pw = Piecewise((x - value, x > 0), (S.NaN, True))
    assert checksol(pw, x, value) is True
    assert checksol(pw, x, value, numerical=False) is True
    assert checksol(pw, x, 0) is False


def test_numerical_tolerance_and_exact_controls_are_unchanged():
    x = symbols("x")
    assert checksol(x, x, Float("1e-12")) is True
    assert checksol(x, x, Float("1e-6")) is False
    assert checksol(x, x, S.NaN) is False
    assert checksol(x, x, S.Infinity) is False
    assert checksol(Eq(x, 0), x, 0) is True
    assert checksol(Abs(x) - 1, x, -1) is True
