"""`_tsolve` passes `_filtered_gens` (a set) to `bivariate_type(lhs - rhs, *g)`
in the set's iteration order, and returns `list({...})` of the inversion: both
orders follow the set table (fuzz: `y + 3*(4*x + zoo)*(x**4)**y`)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "y + 3*(4*x + log(r, 1))*(x**4)**y",
    "y + 3*(4*x + 2*p + log(r, 1))*(x**4)**y",
    "y + (x + zoo)*(x**2)**y",
    "(x**2 - 2*x + 1).subs(x, log(x) + 3*x)",
    "(x**2 - 2*x + 1).subs(x, (log(x) + 3*x)**2 - 1)",
    "(x**2 - 2*x - 2).subs(x, log(x) + 3*x)",
    "x**y - 2",
    "(x**3)**y + x - 1",
]


@pytest.mark.parametrize("source", CASES)
def test_tsolve_filtered_gens_order(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            p=module.Symbol("p", positive=True),
            r=module.Symbol("r", real=True),
        )
        try:
            return "ok", [
                module.srepr(s) for s in module.solve(eval(source, ns), ns["x"])
            ]
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_tsolve_filtered_gens_order", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected, source
