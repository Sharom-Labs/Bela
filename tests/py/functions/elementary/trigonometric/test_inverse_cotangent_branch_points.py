"""PR #30590 plus the imaginary-acoth zero case its change regresses."""

import mpmath as m
import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("name", ["acot", "acoth"])
@pytest.mark.parametrize("real", [False, True])
@pytest.mark.parametrize(
    "argument", ["-x", "I*x", "-I*x", "-2*x", "x-y", "y-x", "(1+I)*x"]
)
def test_substitution_at_zero_preserves_function_value(name, real, argument):
    x, y = s.symbols("x y", **({"real": True} if real else {}))
    arg = s.sympify(argument, locals={"x": x, "y": y})
    fn = getattr(s, name)
    value = fn(arg).subs({x: 0, y: 0})
    assert value == fn(0)


@pytest.mark.parametrize("name", ["acot", "acoth"])
@pytest.mark.parametrize(
    "assumptions", [{"nonzero": True}, {"positive": True}, {"negative": True}]
)
def test_known_nonzero_real_arguments_still_extract_minus(name, assumptions):
    x = s.Symbol("x", **assumptions)
    fn = getattr(s, name)
    assert fn(-x) == -fn(x)


@pytest.mark.parametrize("name", ["acot", "acoth"])
def test_known_zero_symbol(name):
    x = s.Symbol("x", zero=True)
    fn = getattr(s, name)
    assert fn(-x) == fn(0)


@pytest.mark.parametrize("sign", [1, -1])
def test_acoth_imaginary_unknown_must_keep_branch_point(sign):
    x = s.Symbol("x")
    argument = sign * s.I * x
    # Unlike pinned master, retain information needed at x=0. Master's
    # -I*acot(-x) substitutes to -I*pi/2 for acoth(-I*x), incorrectly.
    assert s.acoth(argument) == s.acoth(argument, evaluate=False)
    assert s.acoth(argument).subs(x, 0) == s.I * s.pi / 2


@pytest.mark.parametrize(
    ("name", "argument", "expected"),
    [
        ("acot", "-x", "-pi/2+x-x**3/3"),
        ("acoth", "-x", "I*pi/2-x-x**3/3"),
        ("acoth", "I*x", "-I*pi/2+I*x-I*x**3/3"),
        ("acoth", "-I*x", "I*pi/2-I*x+I*x**3/3"),
    ],
)
def test_one_sided_series_is_distinct_from_point_value(name, argument, expected):
    x = s.Symbol("x")
    ns = {"x": x, "I": s.I, "pi": s.pi}
    actual = getattr(s, name)(eval(argument, ns)).series(x, 0, 4)
    assert actual == eval(expected, ns) + s.O(x**4)


def test_acoth_imaginary_nonzero_still_rewrites():
    x = s.Symbol("x", nonzero=True)
    assert s.acoth(s.I * x) == -s.I * s.acot(x)
    assert s.acoth(-s.I * x) == s.I * s.acot(x)


@pytest.mark.parametrize("name", ["acot", "acoth"])
@pytest.mark.parametrize("coefficient", [-1, s.I, -s.I])
@pytest.mark.parametrize("point", [-2, -s.Rational(1, 2), s.Rational(1, 2), 2])
def test_nonzero_values_agree_with_independent_numerics(name, coefficient, point):
    with m.workdps(80):
        x = s.Symbol("x")
        fn = getattr(s, name)
        result = fn(coefficient * x).subs(x, point).evalf(70)
        real, imag = result.as_real_imag()
        actual = m.mpc(str(real), str(imag))
        real, imag = s.sympify(coefficient * point).as_real_imag()
        expected = getattr(m, name)(m.mpc(str(real.evalf(80)), str(imag.evalf(80))))
        assert abs(actual - expected) < m.mpf("1e-60")
