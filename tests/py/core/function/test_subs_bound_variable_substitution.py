"""Subs._eval_subs replaces a bound variable only by an `_atomic` value."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "subs",
    [
        "Subs(Derivative(g(x), x), x, 1)",
        "Subs(g(x) + x, x, y)",
        "Subs(Derivative(g(x, y), x), (x, y), (1, x))",
    ],
)
@pytest.mark.parametrize(
    "new",
    [
        "0",
        "1",
        "pi",
        "oo",
        "I",
        "Rational(1, 2)",
        "z",
        "g(z)",
        "Derivative(g(z), z)",
        "z + 1",
        "y",
    ],
)
def test_subs_bound_variable(subs, new):
    def run(module):
        ns = vars(module).copy()
        ns.update(zip("xyz", module.symbols("x y z")))
        ns["g"] = module.Function("g")
        try:
            return module.srepr(eval(subs, ns).subs(ns["x"], eval(new, ns)))
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)


def test_delta_derivative_definite_integral():
    def run(module):
        x = module.Symbol("x")
        g = module.Function("g")
        return module.srepr(
            module.integrate(
                -g(x) * module.diff(module.DiracDelta(x - 1), x), (x, 0, 3)
            )
        )

    assert run(sympy_bela) == run(sympy)


# Substitution respects bindings (SymPy master #30781).
def test_lambda_substitution_preserves_binding():
    x, y, z = sympy_bela.symbols("x y z")
    f = sympy_bela.Lambda(x, x + y)
    result = f.subs(y, x)
    assert result.free_symbols == {x}
    assert result(2) == x + 2
    assert f.subs(y, z) == sympy_bela.Lambda(x, x + z)
    assert f.subs(x, z) == f
    assert result.subs(y, x) == result
    result = f.subs({y: x, z: 1}, simultaneous=True)
    assert result.free_symbols == {x}
    assert result(2) == x + 2


def test_substitution_distinguishes_nested_shadowed_bindings():
    x, y, z = sympy_bela.symbols("x y z")
    f = sympy_bela.Lambda(x, sympy_bela.Lambda(y, x + sympy_bela.Lambda(x, x + 1)))
    assert f.subs(y, x) == f
    f = sympy_bela.Lambda(x, sympy_bela.Lambda(y, x + z + sympy_bela.Lambda(x, x + 1)))
    result = f.subs(z, x)
    assert result.free_symbols == {x}
    assert result(2)(3).dummy_eq(x + 2 + sympy_bela.Lambda(x, x + 1))
    assert result(2)(3).subs(sympy_bela.Lambda(x, x + 1), 4) == x + 6
    f = sympy_bela.Lambda(x, sympy_bela.Lambda(y, y + z))
    result = f.subs(z, y)
    assert result.free_symbols == {y}
    assert result(2)(3) == y + 3
    f = sympy_bela.Lambda(x, sympy_bela.Lambda(y, x + y))
    assert f.subs(y, z) == f


def test_nonsymbol_replacements_and_integral_scope():
    x, y, z = sympy_bela.symbols("x y z")
    result = sympy_bela.Lambda(x, x + y + z).subs(y, z + x)
    assert result.free_symbols == {x, z}
    assert result(2) == x + 2 * z + 2
    result = sympy_bela.Lambda(x, x + y + z).subs(y + z, x)
    assert result.free_symbols == {x}
    assert result(2) == x + 2
    result = sympy_bela.Lambda(x, y + sympy_bela.Integral(z, (x, 1, 2))).subs(z, x)
    integral = next(iter(result.atoms(sympy_bela.Integral)))
    assert result.free_symbols == {x, y}
    assert result.variables[0] != integral.variables[0]
    assert result(5).doit() == x + y


def test_imageset_substitution_does_not_capture_free_replacement():
    x, y = sympy_bela.symbols("x y")
    i = sympy_bela.Dummy(integer=True)
    q = sympy_bela.imageset(
        x, x + sympy_bela.I * y / x, sympy_bela.S.Integers
    ).intersection(sympy_bela.S.Reals)
    result = q.subs(y, sympy_bela.I * i * x).intersection(sympy_bela.S.Integers)
    assert result.free_symbols == {x, i}
    assert str(result).replace(str(i), "i") == (
        "Intersection(ImageSet(Lambda(_x, -i*x/_x + _x), Integers), Integers)"
    )


def test_simultaneous_substitution_of_function_classes():
    s = sympy_bela
    x, y = s.symbols("x y")
    f, g, h = map(s.Function, ("f", "g", "h"))
    assert f(x).subs({f: g}, simultaneous=True) == g(x)
    assert f(g(x)).subs({f: g, g: h, x: y}, simultaneous=True) == g(h(y))
    assert f(x).subs({f: g, x: f(y)}, simultaneous=True) == g(f(y))
    assert f(g(x)).subs({f: s.sin, g: f}, simultaneous=True) == s.sin(f(x))
    assert s.Derivative(f(x), x).subs({f: g}, simultaneous=True) == s.Derivative(
        g(x), x
    )
    assert f(x, y).subs({f: s.sin}, simultaneous=True) == f(x, y)
