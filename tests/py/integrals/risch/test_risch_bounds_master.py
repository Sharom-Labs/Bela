"""Master #30180: decidable log derivatives and primitive degree bounds."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.integrals.prde import parametric_log_deriv_heu
from sympy_bela.sympy.integrals.risch import (
    DifferentialExtension,
    NonElementaryIntegral,
    risch_integrate,
)


@pytest.mark.parametrize("case", ["offset", "proper", "complex", "nonproportional"])
def test_base_constant_residue_equations(case):
    x = S.Symbol("x")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x)]})
    if case == "offset":
        fa, fd, wa, wd = -x, x + 1, 1, 1
        expected = (1, -1, x + 1)
    elif case == "proper":
        fa, fd, wa, wd = 1, x, 1, 1
        expected = (1, 0, x)
    elif case == "complex":
        fa, fd, wa, wd = 1, x**2 + 1, 1, 1
        expected = None
    else:
        fa, fd, wa, wd = x**2, 1, x + 1, 1
        expected = None
    result = parametric_log_deriv_heu(*(S.Poly(v, x) for v in (fa, fd, wa, wd)), de)
    assert result == expected
    if result is not None:
        n, m, v = result
        assert isinstance(n, S.Integer) and isinstance(m, S.Integer)
        assert not isinstance(v, S.Poly)
        assert S.cancel(n * fa / fd - S.diff(v, x) / v - m * wa / wd) == 0


def test_undecidable_log_derivative_is_not_no_solution():
    x, t = S.symbols("x t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(1 / x, t)]})
    with pytest.raises(NotImplementedError, match="heuristic failed") as caught:
        parametric_log_deriv_heu(
            S.Poly(1, t), S.Poly(t + 1, t), S.Poly(1, t), S.Poly(1, t), de
        )
    assert str(caught.value) == (
        "parametric_log_deriv_heu() heuristic failed: the full parametric logarithmic "
        "derivative problem (using the structure theorems) is not yet implemented."
    )


@pytest.mark.parametrize("case", range(5))
def test_primitive_limited_degree_bound(case):
    x = S.Symbol("x")
    primitives = [
        S.exp(1 / S.log(x)) / S.log(x),
        (1 + 1 / S.log(x)) * S.exp(1 / S.log(x)),
        S.exp(x / S.log(x)),
        S.exp(1 / S.log(x)) / (x * S.log(x)),
        S.exp(1 / (x * S.log(x))),
    ]
    integrand = S.cancel(S.diff(primitives[case], x))
    result = risch_integrate(integrand, x)
    # Exact complete master form, independently checked with the pinned methods.
    expected = (
        (S.log(x) + 1) * S.exp(1 / S.log(x)) / S.log(x)
        if case == 1
        else primitives[case]
    )
    assert result == expected
    assert not result.has(NonElementaryIntegral)
    assert S.cancel(S.diff(result, x) - integrand) == 0


@pytest.mark.parametrize("case", range(3))
def test_partial_primitive_residual_contract(case):
    x = S.Symbol("x")
    integrand = [
        S.log(x) * S.log(S.log(x)),
        S.log(S.log(x)) ** 2 + S.log(S.log(x)) / S.log(x),
        S.log(S.log(x)) / S.log(x),
    ][case]
    elementary, residual = risch_integrate(integrand, x, separate_integral=True)
    assert isinstance(residual, NonElementaryIntegral)
    assert (
        S.cancel(S.together(S.diff(elementary, x) + residual.function - integrand)) == 0
    )


def test_zero_degree_no_cancel_returns_polynomial():
    from sympy_bela.sympy.integrals.rde import no_cancel_equal

    x, t = S.symbols("x t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(t**2 + 1, t)]})
    result = no_cancel_equal(S.Poly(t, t), S.Poly(t, t), 5, de)
    assert isinstance(result, S.Poly)
    assert result == S.Poly(1, t)


@pytest.mark.parametrize(
    "alpha,expected", [("2/x", 2), ("1/(2*x)", 0), ("1/(x**2+1)", 0)]
)
def test_limited_bound_requires_integer_coefficient(alpha, expected):
    from sympy_bela.sympy.integrals.rde import bound_degree

    x, t = S.symbols("x t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(1 / x, t)]})
    result = bound_degree(S.Poly(t, t), S.Poly(-S.sympify(alpha), t), S.Poly(1, t), de)
    assert result == expected
    assert (type(result) is int) is (alpha != "2/x")


@pytest.mark.parametrize("power,expected,literal", [(0, 3, False), (6, 5, True)])
def test_base_bound_preserves_selected_operand_kind(power, expected, literal):
    from sympy_bela.sympy.integrals.rde import bound_degree

    x = S.Symbol("x")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x)]})
    result = bound_degree(S.Poly(x**2, x), S.Poly(-3 * x, x), S.Poly(x**power, x), de)
    assert result == expected
    assert (type(result) is int) is literal
