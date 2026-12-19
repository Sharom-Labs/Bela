"""AccumBounds comparisons with a non-real-known expression raise
``TypeError("Invalid comparison of %s %s" % (type(other), other))``: the
class's full module path, as Python prints the type."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "solve(Piecewise((0, Le(r, AccumBounds(-1, 1))), (p, True)), x)",
    "AccumBounds(-1, 1) < x + 1",
    "AccumBounds(-1, 1) <= I",
    "AccumBounds(-1, 1) > sin(x)",
    "AccumBounds(-1, 1) >= Dummy('d')",
    "AccumBounds(-1, 1) < x*y",
    "AccumBounds(-1, 1) < x**2",
    "Le(r, AccumBounds(-1, 1))",
]


@pytest.mark.parametrize("source", CASES)
def test_accumbounds_compare(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            r=module.Symbol("r"),
            p=module.Symbol("p"),
        )
        try:
            return "ok", str(eval(source, ns))
        except Exception as e:  # noqa: BLE001 - compare the error
            return "err", type(e).__name__, str(e)

    expected = sympy_reference.expected_value(
        ("test_accumbounds_compare", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == tuple(expected)
