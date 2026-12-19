"""exptrigsimp rebuilds a product as ``Mul(*[k**newd[k] for k in newd])``.

The operator sends a bounds base through ``AccumBounds.__pow__`` even for
exponent 1 (Min/Max bounds when the order of the ends is unknown), which
then decides ``simplify``'s choice (fuzz 1167:10935).
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

SOURCES = [
    "exp(cos(-oo) + k + (-1/x + n))",
    "exp(cos(oo) + k)",
    "exp(sin(oo) + x)*y",
    "AccumBounds(exp(k - 1), exp(k + 1))*x",
    "AccumBounds(exp(r), exp(r + 1))*exp(x)",
    "AccumBounds(1, 2)*exp(x)",
    "AccumBounds(-1, 1)*exp(x)*(1 + exp(x))",
    "AccumBounds(0, 1)**2*exp(x)",
]


@pytest.mark.parametrize("source", SOURCES)
@pytest.mark.parametrize("operation", ["exptrigsimp", "simplify"])
def test_exptrigsimp_bounds_powers(source, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            r=module.Symbol("r", real=True),
            k=module.Symbol("k", integer=True),
            n=module.Symbol("n", negative=True),
        )
        try:
            value = eval(source, ns)
            return "ok", module.srepr(getattr(module, operation)(value))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_exptrigsimp_bounds_powers", source, operation),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, operation)
