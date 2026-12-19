"""Large arguments keep harmonic/digamma held and evaluate asymptotically.

Auto-evaluation used to build the exact rational harmonic(n - 1) for
digamma(n) (multi-megabit for n = 10**7), and polygamma at a far-left
argument recursed |z| times; both ran in Rust where nothing could
interrupt them. References are mpmath values at 50 digits.
"""

import time

import pytest
import sympy_bela.sympy as sympy_bela

CASES = [
    ("harmonic(10**6)", "14.3927267228657236313811274932"),
    ("digamma(10**7)", "16.1180956009583189547926068495"),
    ("digamma(Rational(372800000, 24))", "16.5584987782389230563235981988"),
    ("zeta(2, 10**6)", "0.00000100000050000016666666666663333"),
]


@pytest.mark.parametrize(("source", "reference"), CASES)
def test_large_argument_evalf_is_fast_and_right(source, reference):
    start = time.perf_counter()
    value = sympy_bela.sympify(source).evalf(25)
    assert time.perf_counter() - start < 1.0, source
    assert abs(value - sympy_bela.Float(reference, 30)) <= abs(value) * sympy_bela.Float("1e-22")


def test_far_left_polygamma_is_fast():
    # cot(pi*z) at |z| ~ 3e7 amplifies the argument's rounding by ~1e8, so
    # the tolerance here is about speed and the formula, not conditioning.
    start = time.perf_counter()
    value = sympy_bela.trigamma(sympy_bela.Rational(-172500000000, 5451)).evalf(25)
    assert time.perf_counter() - start < 1.0
    reference = sympy_bela.Float("11.42395440531889154638226", 30)
    assert abs(value - reference) <= reference * sympy_bela.Float("1e-6")


def test_large_integer_arguments_stay_held():
    assert isinstance(sympy_bela.harmonic(10**6), sympy_bela.harmonic)
    assert sympy_bela.digamma(10**7).func == sympy_bela.polygamma
    # Below the size limit the exact value is still built.
    assert sympy_bela.harmonic(10) == sympy_bela.Rational(7381, 2520)
