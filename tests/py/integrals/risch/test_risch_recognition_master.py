"""Master #30180: Laurent principal parts and rational recognition."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.integrals.risch import (
    DifferentialExtension,
    laurent_series,
    recognize_derivative,
    recognize_log_derivative,
)


def test_laurent_principal_parts():
    x, t = S.symbols("x t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(1, t)]})
    a, d = S.Poly(36, t), S.Poly((t - 2) * (t**2 - 1) ** 2, t)
    result = laurent_series(a, d, S.Poly(t**2 - 1, t), 2, de)
    assert result == (
        S.Poly(-4 * t**3 - 8 * t**2 - 8 * t - 16, t),
        S.Poly(t**4 - 2 * t**2 + 1, t),
        [
            S.Poly(-3 * t**3 - 6 * t**2, t, domain="QQ"),
            S.Poly(-2 * t**6 - 6 * t**5 + 8 * t**3, t, domain="QQ"),
        ],
    )
    principal = result[0].as_expr() / result[1].as_expr()
    assert (
        S.cancel(principal - (-9 / (t - 1) ** 2 - 3 / (t + 1) ** 2 - 4 / (t + 1))) == 0
    )
    assert laurent_series(a, d, S.Poly(t - 2, t), 1, de)[:2] == (
        S.Poly(4, t),
        S.Poly(t - 2, t),
    )
    assert laurent_series(a, d, S.Poly(1, t), 1, de) == (S.Poly(0, t), S.Poly(1, t), [])


@pytest.mark.parametrize(
    "a,d,expected",
    [
        (-1, "x**2", True),
        (1, "x**3", True),
        (1, "x**4", True),
        ("x**2", "x**3", False),
        ("x", "(x**2+1)**3", True),
        (1, "x**2", True),
        (1, "x", False),
        ("x+1", "x**2", False),
        ("x", "(x**2+1)**2", True),
        (1, "(x**2+1)**2", False),
        ("-2*x", "(x**2-1)**2", True),
    ],
)
def test_rational_derivative_residues(a, d, expected):
    x = S.Symbol("x")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x)]})
    assert (
        recognize_derivative(S.Poly(S.sympify(a), x), S.Poly(S.sympify(d), x), de)
        is expected
    )


def test_nonconstant_derivative_poles():
    x, t = S.symbols("x t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(1 / x, t)]})
    assert recognize_derivative(S.Poly(1, t), S.Poly(t + x, t), de) is False
    with pytest.raises(
        NotImplementedError, match="nonconstant poles of order greater than 1"
    ):
        recognize_derivative(S.Poly(-1 - 1 / x, t), S.Poly((t + x) ** 2, t), de)


@pytest.mark.parametrize(
    "a,d,expected",
    [
        (1, "x**2+1", False),
        (1, "x**2-2", False),
        (1, "x**2+x", True),
        ("2*x+2", "x**2+2*x+2", True),
        (1, "2*x", False),
    ],
)
def test_logarithmic_all_roots(a, d, expected):
    x = S.Symbol("x")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x)]})
    assert (
        recognize_log_derivative(S.Poly(S.sympify(a), x), S.Poly(S.sympify(d), x), de)
        is expected
    )


def test_logarithmic_nonconstant_roots():
    x, t = S.symbols("x t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(1 / x, t)]})
    assert recognize_log_derivative(S.Poly(t + 1, t), S.Poly(t + x, t), de) is False
    assert recognize_log_derivative(S.Poly(2, t), S.Poly(t**2 - 1, t), de) is False
    assert recognize_log_derivative(S.Poly(1 + 1 / x, t), S.Poly(t + x, t), de) is True
