"""A nested power is a monomial only when branch-aware Pow proves it."""

import module_namespace
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good, without_claims
from reference_cache import source_digest


@pytest.mark.parametrize(
    ("function", "outer"),
    [
        ("exp", 1),
        ("exp", -1),
        ("erf", 1),
        ("erf", -1),
        ("erfc", 1),
        ("erfc", -1),
    ],
)
@pytest.mark.parametrize("assumption", ["general", "real", "positive"])
def test_meijer_nested_square_root(function, outer, assumption, sympy_reference):
    def run(module):
        options = {} if assumption == "general" else {assumption: True}
        x = module.Symbol("x", **options)
        try:
            arg = (x**2) ** module.Rational(outer, 2)
            result = module.integrate(getattr(module, function)(arg), x)
            return "ok", without_claims(module.srepr(result))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        [["nested", function, outer, assumption], source_digest(module_namespace)],
        lambda: run(sympy),
        is_error=lambda value: value[0] == "err",
    )
    x = sympy_bela.Symbol(
        "x", **({} if assumption == "general" else {assumption: True})
    )
    integrand = getattr(sympy_bela, function)((x**2) ** sympy_bela.Rational(outer, 2))
    assert_same_or_as_good(integrand, x, run(sympy_bela), expected)


@pytest.mark.parametrize(
    "source",
    [
        "sin((x*x)**z)",
        "cos((x*x)**z)",
        "sinc((x*x)**z)",
        "sin((1/x)**(-S(1)/2))",
        "cos((1/x)**(-S(1)/2))",
        "sinc((1/x)**(S(1)/2))",
    ],
)
def test_meijer_keeps_unproved_nested_power_branches(source, sympy_reference):
    from module_namespace import public

    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), z=module.Symbol("z"))
        try:
            answer = module.integrate(eval(source, ns), ns["x"])
            return "ok", without_claims(module.srepr(answer))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        [["unproved", source], source_digest(module_namespace)],
        lambda: run(sympy),
        is_error=lambda value: value[0] == "err",
    )
    assert run(sympy_bela) == expected
