"""Master #28428: rational log derivatives and reciprocal monomials."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.integrals.prde import parametric_log_deriv, parametric_log_deriv_heu
from sympy_bela.sympy.integrals.risch import DifferentialExtension, risch_integrate


@pytest.mark.parametrize(
    "fa,fd,wa,wd,expected",
    [
        (-1, 1, 1, 1, (1, -1)),
        (-2, 5, 2, 3, (5, -3)),
        (0, 1, 0, 1, (1, 0)),
        (0, 1, -3, 7, (1, 0)),
        (3, 5, -7, 11, (35, -33)),
        (3, 5, 0, 1, None),
        (2**80 + 1, 1, 2**80, 1, (2**80, 2**80 + 1)),
    ],
)
def test_rational_log_derivative(fa, fd, wa, wd, expected):
    x = S.Symbol("x")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x)]})
    for method in (parametric_log_deriv_heu, parametric_log_deriv):
        result = method(*(S.Poly(value, x) for value in (fa, fd, wa, wd)), de)
        if expected is None:
            assert result is None
            continue
        n, m = expected
        assert result == (n, m, S.Poly(1, x))
        assert type(result[0]) is type(result[1]) is int
        assert isinstance(result[2], S.Poly)
        assert n > 0
        assert n * S.Rational(fa, fd) == m * S.Rational(wa, wd)


@pytest.mark.parametrize("case", ["bronstein", "reciprocal", "sinh", "sin"])
def test_hyperexponential_reciprocal_generator(case):
    x = S.Symbol("x")
    if case == "bronstein":
        exponent = (x**2 - 1) / x + 1 / (S.exp(x) + x)
        expression = (
            (S.exp(x) - x**2 + 2 * x) / ((S.exp(x) + x) ** 2 * x**2) * S.exp(exponent)
        )
        expected = S.exp(-x) * S.exp(exponent)
    elif case == "reciprocal":
        expression = S.exp(x + S.exp(x)) + S.exp(x - S.exp(x))
        expected = (S.exp(2 * x) * S.exp(-x + S.exp(x)) - S.exp(x - S.exp(x))) * S.exp(
            -x
        )
    elif case == "sinh":
        expression = S.exp(x) / 2 - S.exp(-x) / 2
        expected = S.exp(x) / 2 + S.exp(-x) / 2
    else:
        expression = -S.I * (S.exp(S.I * x) - S.exp(-S.I * x)) / 2
        expected = -S.exp(S.I * x) / 2 - S.exp(-S.I * x) / 2
    result = risch_integrate(expression, x)
    assert result == expected
    assert S.simplify(S.diff(result, x) - expression) == 0


def test_bronstein_special_denominator():
    from sympy_bela.sympy.integrals.rde import special_denom

    x, t = S.symbols("x t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(t, t)]})
    a = S.Poly(t**2 + 2 * x * t + x**2, t)
    b = S.Poly((1 + 1 / x**2) * t**2 + (2 * x - 1 + 2 / x) * t + x**2, t)
    rhs = S.Poly(t / x**2 - 1 + 2 / x, t)
    reduced = S.Poly(t**2 / x**2 + (2 / x - 1) * t, t)
    assert special_denom(a, b, S.Poly(1, t), rhs, S.Poly(1, t), de) == (
        a,
        reduced,
        reduced,
        S.Poly(t, t),
    )


def test_reciprocal_risch_differential_equation():
    from sympy_bela.sympy.integrals.rde import rischDE

    x, t = S.symbols("x t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(t, t)]})
    one = S.Poly(1, t)
    assert rischDE(S.Poly(1 - t, t), one, one, one, de) == (S.Poly(-1, t), S.Poly(t, t))


def test_reciprocal_polynomial_return_generators():
    from sympy_bela.sympy.integrals.risch import integrate_hyperexponential_polynomial

    x, t, z = S.symbols("x t z")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(t, t)]})
    qa, qd, elementary = integrate_hyperexponential_polynomial(
        S.Poly(t + z, t, z), de, z
    )
    assert (qa, qd, elementary) == (S.Poly(t - z, t, z), S.Poly(1, t), True)
    assert qa.gens == (t, z)
    assert qd.gens == (t,)
    assert de.t == t  # The lower-field solve must restore the extension level.
