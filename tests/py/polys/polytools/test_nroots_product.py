"""Independent root/error checks for the product-denominator iteration."""

import pytest
import sympy as reference
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.polys import NoConvergence

x = reference.Symbol("x")
ROOT_SETS = [
    [-4, -2, -1, 1, 2, 4],
    [reference.I, -reference.I, 1 + reference.I, 1 - reference.I],
    [1, 1 + reference.Rational(1, 10000), -2, -2 + reference.Rational(1, 10000)],
    [-100, -1, reference.Rational(1, 100), 2, 15],
    [reference.Rational(2, 3), reference.Rational(3, 5), -reference.Rational(7, 11)],
    [2 + reference.I, -1 + 2 * reference.I, 3 - reference.I],
]


@pytest.mark.parametrize("digits", [15, 35])
@pytest.mark.parametrize("roots", ROOT_SETS)
def test_known_root_multisets_and_normalized_residuals(roots, digits):
    polynomial = reference.Poly(reference.prod(x - r for r in roots).expand(), x)
    native_x = sympy_bela.Symbol("x")
    native = sympy_bela.Poly(sympy_bela.sympify(str(polynomial.as_expr())), native_x)
    actual = [reference.sympify(str(r)) for r in native.nroots(n=digits, maxsteps=1000)]
    assert len(actual) == len(roots)
    remaining = list(roots)
    tolerance = reference.Float(10, 60) ** (-digits + 2)
    for result in actual:
        closest = min(remaining, key=lambda r: abs((result - r).evalf(60)))
        assert abs(((result - closest) / (1 + abs(closest))).evalf(60)) < tolerance
        remaining.remove(closest)
        # Check backward error independently, normalized for coefficient and
        # root scale; matching expected roots alone could miss a bad residual.
        residual = abs(polynomial.as_expr().subs(x, result).evalf(60))
        scale = sum(
            abs(c) * max(1, abs(result)) ** (polynomial.degree() - i)
            for i, c in enumerate(polynomial.all_coeffs())
        )
        assert (residual / scale).evalf(60) < tolerance
    assert not remaining


def test_zero_steps_retains_no_convergence_error():
    x = sympy_bela.Symbol("x")
    with pytest.raises(NoConvergence, match="maxsteps > 0"):
        sympy_bela.nroots(x**5 - x - 1, maxsteps=0)


@pytest.mark.slow
def test_dense_all_real_roots_round_in_order_within_the_work_budget():
    from math import cos, pi
    from time import perf_counter

    x = sympy_bela.Symbol("x")
    # The degree-64 Chebyshev roots have an independent closed form, with one
    # root strictly between each pair of adjacent mesh endpoints.
    p = sympy_bela.Poly(sympy_bela.chebyshevt(64, x), x)
    start = perf_counter()
    got = p.nroots(n=6, maxsteps=100)
    elapsed = perf_counter() - start
    expected = [-cos(pi * (2 * j + 1) / 128) for j in range(64)]
    assert len(got) == len(expected)
    for root, want in zip(got, expected, strict=True):
        assert root.is_real
        assert abs(float(root) - want) < 6e-8
    assert elapsed < 0.5
