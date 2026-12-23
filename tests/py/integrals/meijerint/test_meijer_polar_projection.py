"""Meijer result projection preserves lifts protected by fractional powers."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from integral_answers import assert_same_or_as_good
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "(x+y+1)*sqrt(x)",
        "(x+y)*sqrt(x)",
        "(x+1)*sqrt(x)",
        "(x-1)*sqrt(x)",
        "(x+y+1)/sqrt(x)",
        "(x+1)*x**Rational(1,3)",
        "(x+1)*x**Rational(2,3)",
        "(x-1)*x**Rational(1,3)",
    ],
)
@pytest.mark.parametrize("method", ["integrate", "meijerint_indefinite"])
def test_meijer_result_polar_projection(source, method, sympy_reference):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xy", module.symbols("x y")))
        try:
            f = eval(source, ns)
            function = (
                module.integrate
                if method == "integrate"
                else importlib.import_module(
                    module.__name__ + ".integrals.meijerint"
                ).meijerint_indefinite
            )
            return "ok", module.srepr(function(f, ns["x"]))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    expected = sympy_reference.expected_value(
        (
            "test_meijer_result_polar_projection",
            source,
            method,
        ),
        lambda: outcome(sympy),
    )
    expected = verified_sympy_bugs.corrected(
        ("test_meijer_result_polar_projection", source, method), expected
    )
    actual = outcome(sympy_bela)
    expected = verified_sympy_bugs.replaced(
        ("test_meijer_result_polar_projection", source, method), expected, actual
    )
    if method == "integrate":
        ns = public(sympy_bela)
        ns.update(zip("xy", sympy_bela.symbols("x y")))
        assert_same_or_as_good(eval(source, ns), ns["x"], actual, expected)
    else:
        assert actual == expected


@pytest.mark.parametrize(
    "source",
    [
        "x*sqrt(x-y-1)",
        "x*sqrt(x-y)",
        "x*(x-y-1)**Rational(1,3)",
    ],
)
def test_affine_power_rewrite_lifts_coefficients(source, sympy_reference):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xy", module.symbols("x y")))
        function = importlib.import_module(
            module.__name__ + ".integrals.meijerint"
        )._rewrite1
        a, p, terms, condition = function(eval(source, ns), ns["x"])
        return (
            module.srepr(a),
            module.srepr(p),
            [tuple(module.srepr(v) for v in term) for term in terms],
            module.srepr(condition),
        )

    expected = sympy_reference.expected_value(
        (
            "test_affine_power_rewrite_lifts_coefficients",
            source,
        ),
        lambda: outcome(sympy),
    )
    assert outcome(sympy_bela) == expected
