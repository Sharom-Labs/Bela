"""A solution whose value isn't real, or has another sign, is none for a
symbol that is declared real or positive."""

import pytest
from sympy_bela.sympy import (
    Contains,
    CRootOf,
    FiniteSet,
    I,
    Interval,
    LambertW,
    Rational,
    S,
    Symbol,
    cbrt,
    exp,
    im,
    log,
    oo,
    re,
    solve,
    solveset,
    sqrt,
    symbols,
    tanh,
)

x = symbols("x")
r = Symbol("r", real=True)
p = Symbol("p", positive=True)
q = Symbol("q", negative=True)


@pytest.mark.parametrize(
    "equation, values",
    [
        (r**4 + r + 1, []),
        (r**4 - r - 1, [-0.724491959000516, 1.22074408460576]),
        (p**3 + 3 * p + 1, []),
        (p**4 - 5 * p + 1, [0.200322, 1.637306]),
        (q**3 - 3 * q - 1, [-1.532089, -0.347296]),
        (p**2 / 2 + p / 2 - 1 - 1 / cbrt(p), [1.499353]),
        (p * log(p) + 3, []),
        (r ** sqrt(2) + 1, []),
        (p**p - Rational(1, 3), []),
    ],
)
def test_values(equation, values):
    found = sorted(complex(s.n()).real for s in solve(equation))
    assert found == pytest.approx(values, abs=1e-5)


@pytest.mark.parametrize(("value", "component"), [(1, re), (1 + I, im)])
def test_solve_rejects_nonreal_values_for_complex_components(value, component):
    assert solve([x - value, component(x) - 2], x) == []
    assert solve([x - (1 + I), component(x) - 1], x) == [{x: 1 + I, re(x): 1, im(x): 1}]


def test_a_symbol_without_assumptions_keeps_them():
    assert len(solve(x**4 + x + 1)) == 4
    assert solve(x * log(x) + 3) == [exp(LambertW(-3))]


@pytest.mark.parametrize(
    "zero",
    [
        # (2 + I)*(2 - I) = 5, and the cube root of -1 is exp(I*pi/3).
        log(2 + I) + log(2 - I) - log(5),
        (-1) ** Rational(1, 3) - Rational(1, 2) - sqrt(3) * I / 2,
    ],
)
def test_a_zero_that_rounding_hides_is_real(zero):
    nonnegative = Symbol("s", nonnegative=True)
    assert solve(r - zero, r) == [zero]
    assert solve(nonnegative - zero, nonnegative) == [zero]
    assert Interval(-1, 1).contains(zero) != False
    assert Contains(zero, S.Reals) != False


def test_membership():
    root = CRootOf(x**7 + x**4 - 3 * x - 1, 3)
    for number in (root**3, exp(LambertW(-3))):
        assert Interval.open(0, oo).contains(number) == False
        assert Interval(-9, 9).contains(number) == False
    assert (
        Interval(0, 2).contains((-1) ** Rational(1, 3) + (-1) ** Rational(-1, 3))
        == True
    )
    equation = x**2 + x - 3 - 1 / cbrt(x)
    assert solveset(equation, x, Interval.open(0, oo)) == FiniteSet(
        CRootOf(x**7 + x**4 - 3 * x - 1, 2) ** 3
    )


@pytest.mark.parametrize(
    "equation",
    [
        log(x**2) + tanh(x) / 2,
        1 + x**x * exp(-x / 2) / x,
        tanh(x) / log(log(x)) - Rational(1, 3),
    ],
)
def test_powers_with_the_unknown_in_the_exponent(equation):
    with pytest.raises(NotImplementedError):
        solve(equation, x)
    assert solve(log(x**2) - 2 * I, x) == [-exp(I), exp(I)]


@pytest.mark.parametrize("sign", [1, -1])
def test_hyperbolic_tangent_respects_symbolic_sign_before_inverting(sign):
    y = symbols("y", **({"positive": True} if sign > 0 else {"negative": True}))
    a = symbols("a", positive=True)
    assert solve(tanh(y) + sign * a, y) == []
    assert solve(tanh(y) - sign * Rational(1, 2), y)


@pytest.mark.parametrize("assumption", [{"real": True}, {"integer": True}, {}])
def test_principal_square_root_has_its_generic_inverse(assumption):
    k = Symbol("k", **assumption)
    assert solve(k - sqrt(x), x) == [k**2]
    assert solve([k - sqrt(x)], [x]) == [(k**2,)]
    assert solve(k - sqrt(x), x, dict=True) == [{x: k**2}]
    # A parameter known to be out of range still has no root.
    assert solve(-1 - sqrt(x), x) == []
    assert solve(Symbol("n", negative=True) - sqrt(x), x) == []


def test_zero_root_of_a_symbolic_power_keeps_its_exponent():
    # 0**(1/a) is 0 for a positive a, and has no finite value for a = 0 or a < 0.
    x, a = symbols("x a")
    assert solve(x**a, x) == [0 ** (1 / a)]
    assert solve(x**a * (x - 1), x) == [1, 0 ** (1 / a)]
    (root,) = solve(x**a, x)
    assert root.subs(a, 3) == 0
    assert not root.subs(a, -3).is_finite
    assert not root.subs(a, 0).is_finite


@pytest.mark.parametrize(("base", "slope"), [(Rational(3, 2), 4), (Rational(5, 3), 2)])
def test_lambert_solve_preserves_a_positive_rational_base(base, slope):
    t = Symbol("t", real=True)
    equation = base**t - slope * t
    roots = sorted(solve(equation, t), key=float)
    assert len(roots) == 2
    assert 0 < float(roots[0]) < 1 < float(roots[1])
    assert all(abs(complex(equation.subs(t, root).evalf(50))) < 1e-40 for root in roots)


def test_lambert_solve_with_rational_base_and_shifted_affine_terms():
    t = Symbol("t", real=True)
    base = Rational(3, 2)
    equation = 3 * base ** (2 * t + 1) - 20 * t + 1
    roots = sorted(solve(equation, t), key=float)
    assert len(roots) == 2
    assert 0 < float(roots[0]) < 1 < float(roots[1])
    assert all(abs(complex(equation.subs(t, root).evalf(50))) < 1e-40 for root in roots)
    assert solve(base**t - t / 2, t) == []
