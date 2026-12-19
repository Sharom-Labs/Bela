"""Expressions holding an AccumulationBounds, against SymPy: it is no
number (so Abs(AccumBounds(...)) isn't either, and relationals are made
canonical accordingly), and it adds to a sum as its __radd__ does."""

import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Abs(AccumBounds(-oo, oo)).is_number",
    "Abs(AccumBounds(1, 2)).is_number",
    "(1 + AccumBounds(1, 2)).is_number",
    "sin(1).is_number",
    "Gt(1, Abs(cot(oo))).canonical",
    "Piecewise((0, Gt(1, Abs(cot(oo)))), (x, True))",
    "Piecewise((0, Gt(1, Abs(cot(oo)))), (x, True)).evalf(15)",
    "floor(1 + x + AccumBounds(-1, 2))",
    "floor(x + S.Half + AccumBounds(-oo, oo))",
    "factor(floor(1 + x + tan(-oo)))",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"))
    v = eval(src, ns)
    return repr(v) if isinstance(v, bool) else M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize(
    "src",
    [
        "Mul(" + ",".join(args) + ")"
        for numeric in ("0", "2", "-2", "oo", "-oo", "nan", "I")
        for args in itertools.permutations(("AccumBounds(-1,1)", "zoo", numeric))
    ]
    + [
        "Mul(zoo,x,AccumBounds(-1,1))",
        "Mul(x,AccumBounds(-1,1),zoo)",
        "x*AccumBounds(-1,1)*zoo",
        "zoo*x*AccumBounds(-1,1)",
        "Mul(AccumBounds(-1,1),zoo,AccumBounds(-1,1),x)",
        "Mul(zoo,AccumBounds(-1,1),I,I)",
        "Mul(zoo,AccumBounds(-1,1),I,I,x)",
        "Mul(zoo,AccumBounds(-1,1),I,-I,x)",
        "Mul(zoo,AccumBounds(-1,1),sqrt(2),sqrt(2),x)",
        "Mul(zoo,AccumBounds(-1,1),x,1/x)",
        "Mul(zoo,AccumBounds(-1,1),x,x)",
    ],
)
def test_infinite_coefficient_flatten_order(src):
    def snapshot(M):
        ns = public(M)
        ns["x"] = M.Symbol("x")
        value = eval(src, ns)
        return M.srepr(value), str(value), tuple(M.srepr(a) for a in value.args)

    assert snapshot(sympy_bela) == snapshot(sympy)
