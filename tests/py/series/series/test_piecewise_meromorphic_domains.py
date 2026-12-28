"""Meromorphy checks use the condition's set, not individual endpoints."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from verified_sympy_bugs import corrected


@pytest.mark.parametrize(
    "condition",
    [
        "x < p",
        "x >= p",
        "Eq(x,p)",
        "Ne(x,p)",
        "Or(x<1,x>0)",
        "And(x>0,x<2)",
        "Ne(x,0)",
    ],
)
@pytest.mark.parametrize("parameter", ["positive", "negative", "general", "numeric"])
@pytest.mark.parametrize(
    "operation",
    [
        "e.is_meromorphic(x,0)",
        "limit(e,x,0)",
        "e.nseries(x,0,3)",
    ],
)
def test_piecewise_real_domain_boundaries(
    condition, parameter, operation, sympy_reference
):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        ns["p"] = (
            module.Integer(2)
            if parameter == "numeric"
            else module.Symbol(
                "p", **({} if parameter == "general" else {parameter: True})
            )
        )
        try:
            cond = eval(condition, ns)
            ns["e"] = module.cos(module.Piecewise((1, cond), (0, True)))
            result = eval(operation, ns)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_piecewise_real_domain_boundaries",
            condition,
            parameter,
            operation,
        ),
        lambda: run(sympy),
    )
    if condition == "And(x>0,x<2)" and operation != "e.is_meromorphic(x,0)":
        # The first arm holds next to zero on the right, though not at zero.
        series = operation == "e.nseries(x,0,3)"
        assert expected == (
            ("err", "NotImplementedError") if series else ("ok", "Integer(1)")
        )
        x = sympy_bela.Symbol("x")
        correct = sympy_bela.cos(1)
        if series:
            correct += sympy_bela.Order(x**3, (x, 0))
        assert run(sympy_bela) == ("ok", sympy_bela.srepr(correct))
        return
    if operation == "limit(e,x,0)" and condition == "Ne(x,0)":
        # Every punctured point has value cos(1), independent of unused p.
        assert run(sympy_bela) == corrected(
            ("limit.piecewise-punctured-cos", parameter), expected
        )
        return
    if (
        operation == "limit(e,x,0)"
        and parameter in ("positive", "negative")
        and condition in ("x < p", "x >= p", "Eq(x,p)", "Ne(x,p)")
    ):
        # The sign of p decides which arm holds next to zero.
        assert expected == ("err", "NotImplementedError")
        first = {
            "x < p": parameter == "positive",
            "x >= p": parameter == "negative",
            "Eq(x,p)": False,
            "Ne(x,p)": True,
        }[condition]
        correct = sympy_bela.cos(1) if first else sympy_bela.Integer(1)
        assert run(sympy_bela) == ("ok", sympy_bela.srepr(correct))
        return
    # These nine expansions now follow the punctured-germ definition, beyond
    # the reference's supported nseries cases. Pin its actual refusal (not a
    # false scalar answer), and check an independent exact asymptotic series.
    supported_punctured = {
        ("Ne(x,p)", "positive"),
        ("Ne(x,p)", "negative"),
        ("Eq(x,p)", "positive"),
        ("Eq(x,p)", "negative"),
        ("Eq(x,p)", "numeric"),
        ("Ne(x,0)", "positive"),
        ("Ne(x,0)", "negative"),
        ("Ne(x,0)", "general"),
        ("Ne(x,0)", "numeric"),
    }
    if (
        operation == "e.nseries(x,0,3)"
        and (condition, parameter) in supported_punctured
    ):
        assert expected == ("err", "NotImplementedError")
        # A sufficiently small punctured neighbourhood excludes the one
        # exceptional point. It is cos(1) for Ne, and cos(0)=1 for Eq.
        x = sympy_bela.Symbol("x")
        constant = (
            sympy_bela.Integer(1) if condition == "Eq(x,p)" else sympy_bela.cos(1)
        )
        correct = constant + sympy_bela.Order(x**3, (x, 0))
        assert run(sympy_bela) == ("ok", sympy_bela.srepr(correct))
    else:
        assert run(sympy_bela) == expected, (condition, parameter, operation)


@pytest.mark.parametrize("unequal", [False, True])
def test_direct_nseries_retains_the_arm_at_the_expansion_point(unequal):
    x = sympy_bela.Symbol("x")
    condition = sympy_bela.Ne(x, 0) if unequal else sympy_bela.Eq(x, 0)
    piece = sympy_bela.Piecewise((0, condition), (1 if unequal else x, True))
    assert piece.nseries(x, 0, 3) == piece


@pytest.mark.parametrize("multiply", [False, True])
def test_arithmetic_nseries_is_only_local_after_discarding_an_arm(multiply):
    x, y, w = sympy_bela.symbols("x y w")
    if multiply:
        piece = sympy_bela.Piecewise(
            (1, sympy_bela.Eq(x, sympy_bela.Rational(1, 2))), (x, True)
        )
        expr, polynomial = 2 * piece, 2 * x
    else:
        piece = sympy_bela.Piecewise(
            (y, sympy_bela.Ne(x, sympy_bela.Rational(1, 2))), (1, True)
        )
        expr, polynomial = w - piece, w - y
    assert expr.nseries(x, 0, 3) == polynomial + sympy_bela.Order(x**3, (x, 0))
