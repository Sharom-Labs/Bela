"""EX/EXRAW element arithmetic is Python's operators on the expressions.

``ExpressionDomain.Expression.__add__`` computes ``f.ex + g.ex`` and EXRAW
uses ``a + b`` directly, so an ``AccumBounds`` operand takes over through
its reflected operators (``AccumBounds(-1, 1) - GoldenRatio`` is a shifted
bound, not an ``Add``). Characteristic polynomials of matrices with bounds
entries exercise both domains.
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

MATRICES = [
    "[0, GoldenRatio, cos(oo), 1, 2, 0, 1, acot(e), -y]",
    "[cos(oo), GoldenRatio, 1, 2]",
    "[sin(oo), pi, 1, x]",
    "[0, E, cos(oo), 1, 2, 0, 1, 3, -y]",
    "[AccumBounds(0, 1), 1, sqrt(2), x]",
    "[Float(1.5), 2, Float(-1.5), x]",
]

OPERATIONS = [
    "M.charpoly().all_coeffs()",
    "M.to_DM().charpoly()",
    "M.det()",
    "M.det(method='berkowitz')",
    "Poly(M.charpoly().as_expr(), M.charpoly().gen, domain='EX').monic().all_coeffs()",
]


HELD_DETERMINANT = ("M.det()", "M.det(method='berkowitz')")


def run(module, source, operation):
    ns = public(module)
    ns.update(
        x=module.Symbol("x"),
        y=module.Symbol("y"),
        e=module.Symbol("e", even=True),
    )
    try:
        entries = eval(source, ns)
        n = 2 if len(entries) == 4 else 3
        ns["M"] = module.Matrix(n, n, entries)
        value = eval(operation, ns)
        if isinstance(value, (list, tuple)):
            return "ok", [module.srepr(v) for v in value]
        return "ok", module.srepr(value)
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__


@pytest.mark.parametrize("source", MATRICES)
@pytest.mark.parametrize("operation", OPERATIONS)
def test_ex_operator_dispatch(source, operation, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_ex_operator_dispatch", source, operation),
        lambda: run(sympy, source, operation),
    )
    if source == MATRICES[0] and operation in HELD_DETERMINANT:
        # docs/known-differences/accumulation-bounds-with-bounds-for-ends.md: the
        # product with acot(e) isn't known to be real, so it stays a term.
        expected = (
            "ok",
            "Add(Mul(GoldenRatio, Symbol('y')), Mul(acot(Symbol('e', even=True)), "
            "AccumulationBounds(Integer(-1), Integer(1))), "
            "AccumulationBounds(Integer(-2), Integer(2)))",
        )
    assert run(sympy_bela, source, operation) == expected, (source, operation)
