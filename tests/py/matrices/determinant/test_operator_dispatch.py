"""Matrix scalar algorithms must use Python operators, not Add/Mul constructors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from verified_sympy_bugs import corrected


@pytest.mark.parametrize(
    "source",
    [
        "tan(oo)",
        "tan(-oo)",
        "sec(oo)",
        "csc(-oo)",
        "AccumBounds(-oo,oo)",
        "AccumBounds(0,oo)",
        "AccumBounds(-1,1)",
        "oo",
        "-oo",
        "zoo",
        "nan",
        "I*oo",
        'Float("-0.0",30)',
        'Float("1.25",30)',
        "Integer(2)",
    ],
)
@pytest.mark.parametrize(
    "matrix",
    [
        "Matrix([[x,0],[0,b]])",
        "Matrix([[b,0],[zoo,0]])",
        "Matrix([[2,0,0],[1,b,2],[x,x,0]])",
        "Matrix([[x,0,x],[0,0,b],[0,-1,x]])",
        "Matrix([[x,b],[b,1]])",
        "Matrix([[b,1,x],[1,x,0],[0,2,3]])",
    ],
)
@pytest.mark.parametrize("method", ["bareiss", "berkowitz"])
def test_det_operator_dispatch(source, matrix, method):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            ns["b"] = eval(source, ns)
            result = eval(matrix, ns).det(method=method)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == corrected(
        ("bounds.scalar-matrix-det", source, matrix, method), run(sympy)
    ), (source, matrix, method)


@pytest.mark.parametrize(
    "source",
    ["sec(oo)", "sec(-oo)", "tan(oo)", "tan(-oo)", "Integer(2)", 'Float("1.25",30)'],
)
def test_rref_operator_dispatch(source):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        ns["b"] = eval(source, ns)
        try:
            matrix = eval("Matrix([[b,-1,0],[2,-1,1],[-1,x,0]])", ns)
            result, pivots = matrix.rref()
            return "ok", module.srepr(result), pivots
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == corrected(("bounds.scalar-matrix-rref", source), run(sympy)), (
        source
    )
