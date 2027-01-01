"""`(b**e).subs(exp(a), new)`: a power of `new`, by the exponent of the one
over that of the other."""

import pytest
from hypothesis import given
from hypothesis import strategies as st
from sympy_bela.sympy import Rational, Symbol, exp, log, pi, solve, sqrt, symbols

t = symbols("t", positive=True)
r = Symbol("r", real=True)

exponents = st.fractions(min_value=-3, max_value=3, max_denominator=4).filter(bool)


@given(
    base=st.sampled_from([2, 3, 4, pi, Rational(1, 3), sqrt(2)]),
    ours=exponents,
    replaced=exponents,
)
def test_the_value_stays(base, ours, replaced):
    ours, replaced = Rational(ours), Rational(replaced)
    power, old = base ** (ours * r), exp(replaced * r)
    found = power.subs(old, t)
    assert found.has(t)
    assert abs(found.subs(t, old).subs(r, Rational(3, 2)).n() - power.subs(r, Rational(3, 2)).n()) < 1e-9


@pytest.mark.parametrize(
    "equation, root",
    [
        (4**r - 2 * exp(r), log(2) / (2 * log(2) - 1)),
        (3**r - 2 * exp(r / 2), log(2) / (log(3) - Rational(1, 2))),
        (2**r - 2 * exp(r / 2), log(2) / (log(2) - Rational(1, 2))),
    ],
)
def test_an_equation_with_two_bases(equation, root):
    (found,) = solve(equation, r)
    assert abs(found.n() - root.n()) < 1e-12
