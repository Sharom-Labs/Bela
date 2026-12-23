"""Numerical-to-exact conversion preserves shift overflow through GCD callers."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_rounds_exact, assert_same_or_as_good
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Float('0.1')**Integer(18446744073709551617)",
        "-Float('0.5')**Integer(18446744073709551617)",
        "Float(2)**Integer(18446744073709551617)",
        "Float('0.125')",
        "Float('1.5')",
        "Rational(2,3)",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "QQ.convert(RR(a),RR)",
        "Poly(a*x+1,x).to_exact()",
        "Poly(a*x+1,x).gcd(Poly(x+1,x))",
        "Poly(a*x*y+1,x,y).gcd(Poly(x+y,x,y))",
        "factor(a+x)",
        "cancel(a*(1/(x+1)+1))",
    ],
)
def test_exact_conversion_overflow(source, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), y=module.Symbol("y"))
        try:
            ns["a"] = eval(source, ns)
            result = eval(operation, ns)
            return "ok", str(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            if isinstance(error, OverflowError):
                return "err", type(error).__name__, str(error)
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_exact_conversion_overflow",
            source,
            operation,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, operation)


@pytest.mark.parametrize(
    "source",
    [
        "Float('1.0')+Integer(18446744073709551617)",
        "Float('1.0')-Integer(18446744073709551617)",
        "Float('1.0')+Integer(2)**65",
        "Integer(2)",
    ],
)
def test_heurisch_exact_conversion_overflow(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), y=module.Symbol("y"))
        try:
            ns["a"] = eval(source, ns)
            return "ok", module.srepr(eval("integrate(Ei(a+x)*(x+y*x),x)", ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_heurisch_exact_conversion_overflow",
            source,
        ),
        lambda: run(sympy),
    )
    actual = run(sympy_bela)
    if actual != expected and expected[0] == "ok":
        x, y = sympy_bela.symbols("x y")
        integrand = sympy_bela.Ei(sympy_bela.sympify(source) + x) * (x + y * x)
        assert_same_or_as_good(integrand, x, actual, expected)
    elif actual[0] == "ok" and expected == ("err", "OverflowError"):
        x, y = sympy_bela.symbols("x y")
        shift = eval(source, public(sympy_bela))
        integrand = sympy_bela.Ei(shift + x) * (x + y * x)
        assert_rounds_exact(integrand, x, sympy_bela.sympify(actual[1]))
    else:
        assert actual == expected, source
