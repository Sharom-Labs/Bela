"""`MatrixExpr.applyfunc` and the `ElementwiseApplyFunction` constructor
(table operations) with the host's callables, compared with live SymPy."""

import importlib
import re

import pytest
import sympy as sp
import sympy_bela.sympy as sr

CASES = [
    "MatrixSymbol('X', 2, 2).applyfunc(lambda e: e**2)",
    "MatrixSymbol('X', 2, 2).applyfunc(Function('f'))",
    "MatrixSymbol('X', 1, 1).applyfunc(lambda e: 2*e)",
    "MatrixSymbol('X', 1, 1).applyfunc(lambda e: e.T)",
    "MatrixSymbol('X', 2, 2).applyfunc(sin).applyfunc(cos).doit()",
    "MatrixSymbol('X', 2, 2).applyfunc(lambda e: 1/0)",
    "ElementwiseApplyFunction(sin, Matrix([[1, 2]]))",
    "ElementwiseApplyFunction(sin, x)",
    "ElementwiseApplyFunction(lambda e: e + 1, MatrixSymbol('X', 2, 3)).function",
    "type(ElementwiseApplyFunction(sin, MatrixSymbol('X', 2, 3))).__name__",
]


def run(lib, src):
    ns = dict(vars(lib))
    ns["ElementwiseApplyFunction"] = importlib.import_module(
        lib.__name__ + ".matrices.expressions.applyfunc"
    ).ElementwiseApplyFunction
    ns["x"] = lib.Symbol("x")
    try:
        r = eval(src, ns)
        return f"{type(r).__name__} " + re.sub(r"_Dummy_\d+", "_d", repr(r))
    except Exception as e:  # noqa: BLE001 - compared
        return f"{type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_applyfunc(src):
    assert run(sr, src) == run(sp, src)
