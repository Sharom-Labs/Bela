"""T0774: reviewed srepr orders for two exact Ferrari quartics.

The radicals are unchanged. Abbreviate repeated literal subtrees to expose
just the term and set order. See docs/known-differences.md.
"""

from itertools import combinations

import mpmath as mp
from sympy_bela import sympy as sp
from module_namespace import public

ROOTS_SOURCE = "roots(x**4 + x + 1)"
SOLVESET_SOURCE = (
    "solveset((3)*x**4 + (-3)*x**3 + (-3)*x**2 + (2)*x**1 + (4)*x**0, x, S.Complexes)"
)


def _half_root(radicand):
    return f"Pow(Add({radicand}), Rational(1, 2))"


def _term(sign, radical, *, imaginary=False):
    minus = "Integer(-1), " if sign < 0 else ""
    unit = "I, " if imaginary else ""
    return f"Mul({minus}Rational(1, 2), {unit}{radical})"


def _srepr_add(*terms):
    return "Add(" + ", ".join(terms) + ")"


def roots_display(*, legacy=False):
    z = "Add(Rational(1, 16), Mul(Rational(1, 144), Pow(Integer(687), Rational(1, 2)), I))"
    u = f"Pow({z}, Rational(1, 3))"
    reciprocal = f"Mul(Rational(2, 3), Pow({z}, Rational(-1, 3)))"
    w_arg = f"{reciprocal}, Mul(Integer(2), {u})"
    w = _half_root(w_arg)
    inner = f"Pow(Add({w_arg}), Rational(-1, 2))"

    def imaginary_radical(sign):
        minus = "Integer(-1), " if sign < 0 else ""
        first = f"Mul(Integer(-1), Integer(2), {u})"
        second = f"Mul({minus}Integer(2), {inner})"
        if not legacy:
            # `inner` is known to be real, which orders it first.
            first, second = second, first
        return _half_root(
            f"{first}, {second}, "
            f"Mul(Integer(-1), Rational(2, 3), Pow({z}, Rational(-1, 3)))"
        )

    rows = []
    for sign in (-1, 1):
        r = imaginary_radical(-sign)
        top = _term(sign, w)
        for bottom_sign in (1, -1):
            bottom = _term(bottom_sign, r)
            pair = (bottom, top) if legacy and bottom_sign == 1 else (top, bottom)
            rows.append((_srepr_add(*pair), 1))
    return "dict", rows


def solveset_display():
    z = "Add(Rational(17, 54), Mul(Rational(1, 216), Pow(Integer(2235), Rational(1, 2)), I))"
    reciprocal = f"Mul(Rational(19, 18), Pow({z}, Rational(-1, 3)))"
    twice_u = f"Mul(Integer(2), Pow({z}, Rational(1, 3)))"
    w_arg = f"Rational(11, 12), {reciprocal}, {twice_u}"
    w = _half_root(w_arg)
    inv_w = f"Pow(Add({w_arg}), Rational(-1, 2))"
    shift = "Rational(1, 4)"
    out = []
    for sign in (1, -1):
        coeff = "Integer(-1), " if sign < 0 else ""
        # `inv_w` is known to be real, which orders it first.
        r = _half_root(
            f"Rational(-11, 6), Mul({coeff}Rational(1, 12), {inv_w}), "
            f"{reciprocal}, {twice_u}"
        )
        top = _term(sign, w)
        start = (shift, top) if sign > 0 else (top, shift)
        for imaginary_sign in (-1, 1):
            out.append(_srepr_add(*start, _term(imaginary_sign, r, imaginary=True)))
    return "FiniteSet(" + ", ".join(out) + ")"


def assert_verified_roots(coefficients, roots):
    """Four distinct small residuals and a one-to-one independent root match."""
    assert len(roots) == 4
    with mp.workdps(200):
        expected = list(mp.polyroots(coefficients, maxsteps=200, extraprec=60))
        actual = []
        for root in roots:
            re, im = root.evalf(160).as_real_imag()
            value = mp.mpc(str(re), str(im))
            assert abs(mp.polyval(coefficients, value)) < mp.mpf("1e-155")
            actual.append(value)
        assert min(abs(a - b) for a, b in combinations(actual, 2)) > mp.mpf("0.1")
        for value in actual:
            nearest = min(range(len(expected)), key=lambda i: abs(value - expected[i]))
            assert abs(value - expected.pop(nearest)) < mp.mpf("1e-155")


def assert_roots_adoption(got):
    assert got == roots_display()
    names = public(sp)
    assert_verified_roots([1, 0, 0, 1, 1], [eval(root, names) for root, _ in got[1]])


def assert_solveset_adoption(got):
    assert got == solveset_display()
    assert_verified_roots([3, -3, -3, 2, 4], list(eval(got, public(sp))))
