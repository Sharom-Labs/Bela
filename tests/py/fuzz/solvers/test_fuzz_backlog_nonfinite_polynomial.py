"""A factor polynomial in x need not have finite coefficients (bug 17)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from tests.py.support.verified_sympy_bugs import corrected


def equation(module, kind, coefficient):
    x = module.Symbol("x")
    factor = x if kind == "polynomial" else module.tan(x)
    return x, (coefficient - x) * factor


@pytest.mark.parametrize("kind", ["polynomial", "trig"])
def test_nonfinite_polynomial_factor_has_no_product_roots(kind):
    x, expression = equation(sympy, kind, sympy.zoo)
    wrong = ("ok", sympy.srepr(sympy.solve(expression, x)))
    expected = corrected(("solve.nonfinite-polynomial", kind), wrong)
    # These are not roots: infinity times zero and infinity minus infinity
    # are undefined, independently of either solver's candidate generation.
    for root in sympy.solve(expression, x):
        assert expression.subs(x, root) is sympy.nan
    for point in (0, 1, sympy.I):
        assert expression.subs(x, point) in (sympy.nan, sympy.zoo)
    nx, native = equation(sympy_bela, kind, sympy_bela.zoo)
    assert ("ok", sympy_bela.srepr(sympy_bela.solve(native, nx))) == expected


@pytest.mark.parametrize("kind", ["polynomial", "trig"])
@pytest.mark.parametrize("coefficient", [sympy_bela.oo, -sympy_bela.oo, sympy_bela.nan])
def test_other_nonfinite_polynomial_coefficients(kind, coefficient):
    x, expression = equation(sympy_bela, kind, coefficient)
    assert sympy_bela.solve(expression, x) == []


def test_original_floating_backlog_expression():
    def build(module):
        x = module.Symbol("x")
        r = module.Symbol("r", real=True)
        expression = (
            (module.zoo - x)
            / (3 + module.Float("-2.5"))
            * r
            * module.tan(x) ** 2
            * module.sqrt(module.sin(module.Rational(1, 3))) ** 2
        )
        return x, expression

    x, expression = build(sympy)
    wrong_roots = sympy.solve(expression, x)
    assert all(expression.subs(x, root) is sympy.nan for root in wrong_roots)
    assert sympy.sin(sympy.Rational(1, 3)).is_positive is True
    expected = corrected(
        ("solve.nonfinite-polynomial", "floating-backlog"),
        ("ok", sympy.srepr(wrong_roots)),
    )
    nx, native = build(sympy_bela)
    assert ("ok", sympy_bela.srepr(sympy_bela.solve(native, nx))) == expected


@pytest.mark.parametrize("kind", ["polynomial", "trig"])
def test_finite_polynomial_factor_keeps_its_roots(kind):
    def outcome(module):
        x, expression = equation(module, kind, 2)
        return module.srepr(module.solve(expression, x))

    assert outcome(sympy_bela) == outcome(sympy)


@pytest.mark.parametrize("kind", ["polynomial", "trig"])
def test_unchecked_nonfinite_polynomial_roots_are_unchanged(kind):
    def outcome(module):
        x, expression = equation(module, kind, module.zoo)
        return module.srepr(module.solve(expression, x, check=False))

    assert outcome(sympy_bela) == outcome(sympy)
