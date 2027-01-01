"""Numerical roots of polynomials with close roots, against the exact roots
that the polynomials are built from."""

import pytest
from sympy_bela.sympy import I, Poly, Rational, expand, im, nroots, re, symbols

x = symbols("x")
HALF = Rational(1, 2)


@pytest.mark.parametrize(
    "roots",
    [
        [1, 1 + Rational(1, 10**10)],
        [1, 1 + Rational(1, 10**12)],
        [-HALF - Rational(1, 2 * 10**15), -HALF],
        [1, 1 + Rational(1, 10**9), 1 + Rational(2, 10**9), 7],
        [1 - I / 10**10, 1 + I / 10**10],
    ],
    ids=str,
)
@pytest.mark.parametrize("digits", [15, 20, 40])
def test_close_roots(roots, digits):
    f = 1
    for r in roots:
        f = expand(f * (x - r))
    found = nroots(Poly(f, x), n=digits)
    assert len(found) == len(roots)
    for value, root in zip(found, roots):
        for part in (re, im):
            error = Rational(str(part(value))) - part(root)
            assert abs(error) < Rational(1, 10 ** (digits - 2))
        assert (im(root) == 0) == (im(value) == 0)
