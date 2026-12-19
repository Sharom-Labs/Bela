"""PolyMatrix operations: polynomial results keep their rings and generators."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "PolyMatrix([[x, 1], [0, x + 1]], x).transpose()",
    "-PolyMatrix([[x, 1], [0, x + 1]], x)",
    "PolyMatrix([[x]], x) + PolyMatrix([[1]], x)",
    "PolyMatrix([[x]], x) - PolyMatrix([[1]], x)",
    "PolyMatrix([[x]], x) * PolyMatrix([[x + 1]], x)",
    "PolyMatrix([[x, 1]], x) * 2",
    "PolyMatrix([[x, 1]], x) / 2",
    "PolyMatrix([[x]], x).row_join(PolyMatrix([[1]], x))",
    "PolyMatrix([[x]], x).col_join(PolyMatrix([[1]], x))",
    "PolyMatrix([[x, 1], [0, 0]], x).rref()",
    "PolyMatrix([[x, 1], [0, 0]], x).nullspace()",
    "PolyMatrix([[x, 1], [0, 0]], x).rank()",
    "PolyMatrix([[x, 1], [0, x + 1]], x)[:, :1]",
    "PolyMatrix.eye(2, [x])",
    "PolyMatrix.zeros(0, 2, [x])",
    "PolyMatrix([[x, y]], ring=QQ[x][y]).transpose().ring",
    "PolyMatrix([[x, y]], ring=QQ[x][y]).transpose().domain",
    "PolyMatrix([[x, y]], ring=QQ[x][y]).transpose().gens",
    "PolyMatrix([[Poly(x, x), Poly(1, x)]]).to_Matrix()",
]


def run(library, source):
    module = import_module(f"{library.__name__}.polys.polymatrix")
    namespace = {
        "PolyMatrix": module.PolyMatrix,
        "Poly": library.Poly,
        "QQ": library.QQ,
        "x": library.Symbol("x"),
        "y": library.Symbol("y"),
    }
    try:
        return repr(eval(source, namespace))
    except Exception as error:  # noqa: BLE001 - exception parity is part of the contract
        return type(error).__name__, str(error)


@pytest.mark.parametrize("source", CASES)
def test_polynomial_matrix_operations(source):
    assert run(sympy_bela, source) == run(sympy, source)


def test_polymatrix_determinant_of_polynomial_entries():
    # Stored from SymPy 1.14.0.
    x = sympy_bela.Symbol("x")
    value = import_module("sympy_bela.sympy.polys.polymatrix").PolyMatrix([[x, 1], [0, x + 1]], x)
    assert str(value.to_Matrix().det()) == "x**2 + x"
