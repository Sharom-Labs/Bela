"""The closed-form root formulas use Python's operators.

``roots_cubic``, ``roots_quadratic`` and ``roots_quartic`` write their
arithmetic as ``b - a**2/3`` and so on: each binary operation dispatches
on its own, left to right, so an ``AccumBounds`` coefficient keeps
``Add(expr, bounds)`` nested and unevaluated where one evaluated ``Add`` of
all the terms would merge the bounds.
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from bounds_operator_compositions import expected_composition
from module_namespace import public

CASES = [
    # eigenvalues of matrices with bounds entries (fuzz 1095:9295,
    # 1203:2374, 1216:377)
    "sorted(Matrix(3, 3, [0, GoldenRatio, cos(oo), 1, 2, 0, 1, acot(e), -y]).eigenvals().items(), key=str)",
    "sorted(Matrix(3, 3, [-1, 0, x, 1, 0, 0, 1, -1, tan(-oo)]).eigenvals().items(), key=str)",
    "sorted(Matrix(3, 3, [sin(oo), x, 0, 2, 1, 1, 5, 0, -1]).eigenvals().items(), key=str)",
    "sorted(Matrix(2, 2, [cos(oo), x, 1, 2]).eigenvals().items(), key=str)",
    "sorted(Matrix(2, 2, [cos(oo), 0, 0, x]).eigenvals().items(), key=str)",
    # the formulas directly
    "roots(Poly(x**3 + (y + AccumBounds(-1, 1))*x + 1, x, domain='EX'))",
    "roots(Poly(x**3 + (y + AccumBounds(-1, 1))*x**2 + x + 2, x, domain='EX'))",
    "roots(Poly(x**3 + x**2 + AccumBounds(0, 1)*x + y, x, domain='EX'))",
    "roots(Poly(x**3 + AccumBounds(1, 2), x, domain='EX'))",
    "roots(Poly(x**2 + (y + AccumBounds(-1, 1))*x + 1, x, domain='EX'))",
    "roots(Poly(AccumBounds(1, 2)*x**2 + y*x + 1, x, domain='EX'))",
    "roots(Poly(x**2 + AccumBounds(1, 2), x, domain='EX'))",
    "roots(Poly(x**4 + y*x**3 + AccumBounds(-1, 1)*x + 1, x, domain='EX'))",
    "roots(Poly(x**4 + (y + AccumBounds(-1, 1))*x**2 + 1, x, domain='EX'))",
    "roots(Poly(x**3 + Float(1.5)*x + Float(-0.5), x))",
    "roots(Poly(x**3 + 2*x**2 + 3*x + 4, x))",
    "roots(Poly(x**4 + 2*x**3 + 3*x + 5, x))",
    "roots(Poly(x**3 - 3*x + 1, x), trig=True)",
]


def run(module, source):
    ns = public(module)
    ns.update(
        x=module.Symbol("x"),
        y=module.Symbol("y"),
        e=module.Symbol("e", even=True),
    )
    try:
        value = eval(source, ns)
        if isinstance(value, dict):
            return "ok", sorted((module.srepr(k), v) for k, v in value.items())
        if isinstance(value, list):
            return "ok", [
                tuple(module.srepr(a) for a in v)
                if isinstance(v, tuple)
                else module.srepr(v)
                for v in value
            ]
        return "ok", module.srepr(value)
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__


@pytest.mark.parametrize("source", CASES)
def test_roots_operator_dispatch(source, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_roots_operator_dispatch", source),
        lambda: run(sympy, source),
    )
    spec = {"kind": "roots", "source": source}
    assert run(sympy_bela, source) == expected_composition(spec, expected), source
