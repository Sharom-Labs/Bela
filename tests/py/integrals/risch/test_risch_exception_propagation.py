"""Integral catches Risch NotImplementedError, not actual algebra failures."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good
from module_namespace import public
from regular_rational_adoptions import regular_rational_expected
from support.adoptions.risch_adoptions import BOUND_INTEGRAL_EXPECTATIONS


@pytest.mark.parametrize(
    "source",
    [
        '1/(12*x*(p+Float("3.14159")+(Float("2.0e+10")+x)))',
        '1/((y+Float("1.0",60))*x*(x+1))',
        '(1/x)/(x+y)*Float("3.14159",60)',
        '(Float("-0.0",30)+1)/c+(1-q)/(p+2*x)',
        'x-(y+Float("3.14159"))/x',
        "exp(x/log(x))",
        "1/(exp(x)+k**oo)",
        "1/(x*(x+1))",
        "1/((y+1)*x*(x+1))",
        "exp(x)",
        "sin(x)",
        "x**2",
    ],
)
@pytest.mark.parametrize("operation", ["integrate(f,x)", "Integral(f,x).doit()"])
def test_risch_exception_propagation(source, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            p=module.Symbol("p", positive=True),
            c=module.Symbol("c", complex=True, finite=True),
            q=module.Symbol("q", rational=True),
            k=module.Symbol("k", integer=True),
        )
        try:
            ns["f"] = eval(source, ns)
            return "ok", module.srepr(eval(operation, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    def integrand():
        x, y = sympy_bela.symbols("x y")
        ns = {**public(sympy_bela), "x": x, "y": y}
        ns.update(
            p=sympy_bela.Symbol("p", positive=True),
            c=sympy_bela.Symbol("c", complex=True, finite=True),
            q=sympy_bela.Symbol("q", rational=True),
            k=sympy_bela.Symbol("k", integer=True),
        )
        return eval(source, ns), x

    expected = sympy_reference.expected_value(
        (
            "test_risch_exception_propagation",
            source,
            operation,
        ),
        lambda: run(sympy),
    )
    if source in BOUND_INTEGRAL_EXPECTATIONS:
        # Master #30180 fixes the primitive-bound TypeError; preserve both
        # original operations and pin the complete nonelementary result.
        assert expected == ("err", "TypeError")
        expected = BOUND_INTEGRAL_EXPECTATIONS[source]
    expected = regular_rational_expected(
        ("risch_exception_propagation", source, operation), expected
    )
    actual = run(sympy_bela)
    if actual[0] == expected[0] == "ok":
        assert_same_or_as_good(*integrand(), actual, expected)
    else:
        assert actual == expected, (source, operation)
