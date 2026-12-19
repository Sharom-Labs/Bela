"""Parameter-only functions still impose real continuity constraints."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_relational_display


@pytest.mark.parametrize(
    "source",
    [
        "x+log(q)",
        "x+log(q,2,evaluate=False)",
        "x+asin(q)",
        "x+acos(q)",
        "x+acosh(q)",
        "x+atanh(q)",
        "x+asech(q)",
        "x+asec(q)",
        "x+acsc(q)",
        "x+acoth(q)",
        "x+atan(q)",
        "x+acot(q)",
        "x+log(q**2+1)",
        "sin(x)+gamma(q)",
        "sin(x)+Function('g')(q)",
    ],
)
@pytest.mark.parametrize("domain", ["S.Reals", "Interval(-2,2)"])
def test_parameter_continuity_constraints(source, domain, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"], ns["q"] = module.symbols("x q", real=True)
        continuous_domain = import_module(
            module.__name__ + ".calculus.util"
        ).continuous_domain
        try:
            result = continuous_domain(eval(source, ns), ns["x"], eval(domain, ns))
        except (NotImplementedError, TypeError) as error:
            return "error", type(error).__name__, str(error)
        return "ok", module.srepr(result)

    expected = sympy_reference.expected_value(
        ("parameter_continuity_constraints", source, domain), lambda: run(sympy)
    )
    assert_relational_display(run(sympy_bela), expected)


@pytest.mark.parametrize(
    "condition",
    [
        "acoth(log(q/pi))<=tan(x*y)",  # Campaign 4, seed 401, case 227804.
        "log(q)<tan(x*y)",
        "atanh(q)<tan(x)",
        "asech(q)<sin(x)",
    ],
)
@pytest.mark.parametrize("operation", ["intervals", "integrate"])
def test_piecewise_with_parameter_constraints(condition, operation, sympy_reference):
    def run(module):
        ns = public(module)
        x, y = module.symbols("x y")
        ns.update(x=x, y=y, q=module.Symbol("q", rational=True))
        piecewise = module.Piecewise(
            (module.Float("1e-20", 30), eval(condition, ns)),
            (module.sqrt(module.E - y + 4), True),
        )
        if operation == "intervals":
            return repr(piecewise._intervals(x))
        return module.srepr(module.integrate(piecewise, x))

    expected = sympy_reference.expected_value(
        ("piecewise_parameter_constraints", condition, operation), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected
