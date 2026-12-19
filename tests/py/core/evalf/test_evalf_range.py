"""Values past the exponent range of bela's floats (i64 exponents, where
mpmath's are unbounded): bela may leave them unevaluated, but must never
take an underflowed 0 (or an overflowed inf) for the value."""

from time import monotonic

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

HUGE = 2**64 + 1

# Expressions on which bela agrees with SymPy exactly.
AGREE = [
    "exp(-HUGE) > 0",
    "exp(-HUGE).is_zero",
    "(exp(HUGE) + 1).is_zero",
    "expand(exp(airyai(HUGE)))",
    "airyai(HUGE).is_positive",
    # Numerical integration still counts the far tails as 0.
    "Integral(exp(-x**2/2), (x, -oo, oo)).evalf()",
    "Integral(erfc(x), (x, 0, oo)).evalf()",
]

# Where SymPy has a tiny nonzero value, bela answers SymPy's or None.
NOT_ZERO = [
    "airyai(HUGE)",
    "erfc(Float('2.0e+10'))",
    "erfc(Float('1e20'))",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), HUGE=HUGE)
    return eval(src, ns)


@pytest.mark.parametrize("src", AGREE)
def test_agrees(src):
    assert str(run(sympy_bela, src)) == str(run(sympy, src))


@pytest.mark.parametrize("src", NOT_ZERO)
def test_underflow_is_not_zero(src):
    e = run(sympy_bela, src)
    assert run(sympy, src).is_zero is False
    assert e.is_zero in (False, None)
    assert e.evalf() != 0


def test_formatting_a_very_wide_float_exponent():
    value = sympy_bela.exp(-sympy_bela.exp(sympy_bela.exp(9))).evalf()
    start = monotonic()
    text = str(value)
    # The decimal exponent alone is thousands of digits. Keep the displayed
    # value while avoiding several seconds of repeated wide multiplications.
    assert text.startswith("9.37951683466910e-57865599413755")
    assert len(text) == 3537
    assert monotonic() - start < 1.0


def test_ordering_terms_past_the_range():
    # Ordering the terms took apart a power past the Mpf range (a panic);
    # SymPy orders it by a value bela can't represent, so only the terms
    # are compared.
    x = sympy_bela.Symbol("x")
    e = sympy_bela.log(sympy_bela.Float("-2.5", 30)) ** (HUGE) + sympy_bela.Rational(3, 4)
    r = sympy_bela.series(e, x, 1, 4)
    assert set(map(sympy_bela.srepr, r.args)) == set(map(sympy_bela.srepr, e.args))
