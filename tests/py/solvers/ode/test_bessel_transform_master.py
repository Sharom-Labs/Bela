"""Master #28450: preserve its full bugfix scope, reject its Abs(A) regression."""

import pytest
import sympy_bela.sympy as s


# All three inputs and exact expectations of pinned test_issue_28438.
def test_original_three_default_solutions():
    x, k = s.symbols("x k")
    y = s.Function("y")
    c1, c2 = s.symbols("C1 C2")
    for power, order, argument in [
        (k, 1 / (k + 2), 2 * x ** (k / 2 + 1) / (k + 2)),
        (s.Integer(3), s.Rational(1, 5), 2 * x ** s.Rational(5, 2) / 5),
        (s.Integer(2), s.Rational(1, 4), x**2 / 2),
    ]:
        equation = s.Eq(s.diff(y(x), x, 2) + x**power * y(x), 0)
        expected = s.Eq(
            y(x),
            s.sqrt(x)
            * (c1 * s.besselj(order, argument) + c2 * s.bessely(order, argument)),
        )
        assert s.dsolve(equation, y(x)) == expected


@pytest.mark.parametrize(
    "coefficient",
    [s.Integer(1), s.Integer(-1), s.I, s.Symbol("amplitude", nonzero=True)],
)
@pytest.mark.parametrize(
    "power",
    [s.Integer(3), s.Rational(1, 2), s.Integer(-4), s.Symbol("degree", positive=True)],
)
def test_actual_returned_bessel_equation_and_wronskian(coefficient, power):
    x = s.Symbol("coordinate", positive=True)
    y = s.Function("unknown")
    equation = s.Eq(s.diff(y(x), x, 2) + coefficient * x**power * y(x), 0)
    actual = s.dsolve(equation, y(x), hint="2nd_linear_bessel_transform")
    c1, c2 = s.symbols("C1 C2")
    order = 1 / (power + 2)
    argument = 2 * s.sqrt(coefficient) * x ** (power / 2 + 1) / (power + 2)
    # For negative half order and numerical A, constantsimp absorbs the
    # nonzero, coordinate-independent J monodromy phase into C1. A symbolic
    # parameter's phase is retained. Do not normalize the actual solution.
    j_argument = -argument if power == -4 and coefficient.is_number else argument
    expected = s.Eq(
        y(x),
        s.sqrt(x)
        * (c1 * s.besselj(order, j_argument) + c2 * s.bessely(order, argument)),
    )
    assert actual == expected
    if power != -4:  # -4 keeps the established, equivalent old default branch form.
        assert s.dsolve(equation, y(x)) == expected
    # Certify the transformation from the ACTUAL returned functions. No
    # expected expression is substituted for a computed solver result.
    basis = next(iter(actual.rhs.atoms(s.bessely)))
    nu, z = basis.args
    dz = s.diff(z, x)
    assert s.simplify(dz**2 - coefficient * x**power) == 0
    assert s.simplify(s.diff(z, x, 2) + dz / x - dz**2 / z) == 0
    assert s.simplify(nu**2 * dz**2 / z**2 - 1 / (4 * x**2)) == 0
    assert s.simplify(2 * x * dz / (s.pi * z) - (power + 2) / s.pi) == 0
    assert actual.rhs.diff(c1) != 0
    assert actual.rhs.diff(c2) != 0


@pytest.mark.parametrize(
    "power,kind", [(s.Symbol("k"), "Symbol"), (s.Rational(1, 2), "Half")]
)
def test_explicit_ordinary_series_does_not_fabricate_an_integer_index(power, kind):
    x = s.Symbol("x")
    y = s.Function("y")
    with pytest.raises(
        TypeError, match=f"'{kind}' object cannot be interpreted as an integer"
    ):
        s.dsolve(
            s.Eq(s.diff(y(x), x, 2) + x**power * y(x), 0),
            y(x),
            hint="2nd_power_series_ordinary",
        )


def test_rejects_nonhomogeneous_and_euler_cases():
    x = s.Symbol("x")
    y = s.Function("y")
    for equation in [
        s.diff(y(x), x, 2) - x**3 * y(x) - 10,
        s.diff(y(x), x, 2) + y(x) / x**2,
    ]:
        assert "2nd_linear_bessel_transform" not in s.classify_ode(equation, y(x))


def test_native_solver_class_metadata():
    from sympy_bela.sympy.solvers.ode.single import SecondLinearBesselTransform, solver_map

    assert SecondLinearBesselTransform.hint == "2nd_linear_bessel_transform"
    assert SecondLinearBesselTransform.order == [2]
    assert not SecondLinearBesselTransform.has_integral
    assert solver_map[SecondLinearBesselTransform.hint] is SecondLinearBesselTransform
    assert "sqrt(A)" in SecondLinearBesselTransform.__doc__
