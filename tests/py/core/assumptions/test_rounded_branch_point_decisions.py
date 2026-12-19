"""Sign and zero decisions never trust a rounded evalf zero or infinity.

evalf rounds function arguments, so near a branch point or singularity
(``acosh(1 + 10**-30)``, ``atanh(1 - 10**-30)``) it used to return an exact
0 or oo. Assumptions, ``Eq`` and ``ask`` must agree with the sign on the
corresponding side of the branch point, or stay undecided.
"""

from hypothesis import given, settings
from hypothesis import strategies as st
from sympy_bela import sympy as sp

T = sp.Rational(1, 10**30)


def at_branch_points(t):
    return {
        "acosh": sp.acosh(1 + t),
        "asec": sp.asec(1 + t),
        "acos": sp.acos(1 - t),
        "asin": sp.asin(-1 + t) + sp.pi / 2,
        "atanh+": sp.atanh(1 - t),
        "atanh-": sp.atanh(-1 + t),
        "acoth": sp.acoth(1 + t),
        "li+": sp.li(1 + t),
        "li-": sp.li(1 - t),
        "loggamma1": sp.loggamma(1 + t),
        "loggamma2": sp.loggamma(2 + t),
        "elliptic_e": sp.elliptic_e(1 - t) - 1,
        "elliptic_k": sp.elliptic_k(1 - t),
        "erfinv": sp.erfinv(1 - t),
        "log": sp.log(1 + t),
    }


# For 0 < t <= 10**-20. In particular li approaches -infinity
# on both sides of its pole, and Gamma decreases near 1 and increases near 2.
NEGATIVE = {"atanh-", "li+", "li-", "loggamma1"}


def consistent(decision, truth):
    """An undecided answer is fine; a decided one must be true."""
    return decision is None or decision is truth


def check_decisions(f, sign):
    assert consistent(f.is_zero, False)
    assert consistent(f.is_positive, sign > 0)
    assert consistent(f.is_negative, sign < 0)
    assert consistent(sp.ask(sp.Q.zero(f)), False)
    assert consistent(sp.ask(sp.Q.positive(f)), sign > 0)
    assert consistent(sp.ask(sp.Q.negative(f)), sign < 0)
    eq = sp.Eq(f, 0)
    assert eq is not sp.true
    gt = f > 0
    assert gt is not (sp.false if sign > 0 else sp.true)


def test_acosh_just_above_one_is_not_zero():
    f = sp.acosh(1 + T)
    assert f.is_zero is not True
    assert sp.Eq(f, 0) is not sp.true
    assert (f > 0) is not sp.false
    assert sp.simplify(sp.loggamma(1 + T)) != 0
    assert sp.Matrix([[1, f], [0, f]]).rank() == 2
    x = sp.Symbol("x")
    assert sp.solve(x * f - 1, x) != []


def test_evalf_resolves_branch_points():
    # The conditioning guard evaluates the argument with the bits lost to
    # the distance from the branch point (true values from mpmath, dps 80).
    assert abs(sp.acosh(1 + T).evalf(15) - sp.Float("1.41421356237310e-15")) < 1e-28
    assert abs(sp.atanh(1 - T).evalf(15) - sp.Float("34.8853499851907")) < 1e-12
    assert abs(sp.li(1 + T).evalf(15) - sp.Float("-68.5003371249198")) < 1e-12
    assert abs(sp.elliptic_k(1 - T).evalf(15) - sp.Float("35.9250707560306")) < 1e-12
    assert sp.loggamma(1 + T).evalf(15) < 0
    assert (sp.elliptic_e(1 - T) - 1).evalf(15) > 0


@settings(max_examples=10, deadline=None)
@given(st.integers(20, 60), st.sampled_from(sorted(at_branch_points(T))))
def test_no_decision_contradicts_the_sign(k, name):
    f = at_branch_points(sp.Rational(1, 10**k))[name]
    check_decisions(f, -1 if name in NEGATIVE else 1)
