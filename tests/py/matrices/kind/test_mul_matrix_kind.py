"""The kind of products of numbers and matrices (``Mul._kind_dispatcher``)
and ``MatrixElement`` of such a product, compared with SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "(2*exp(A)).kind",
    "(2*sqrt(Determinant(B))*exp(A)).kind",
    "(x*exp(B)).kind",
    "(2*A).kind",
    "(exp(A)*exp(A)).kind",
    "(x*y).kind",
    "Mul(2, exp(A), evaluate=False).kind",
    "ask(Q.real(2*exp(A)))",
    "MatrixElement(2*exp(A), 0, 0)",
    "MatrixElement(2*exp(A), 3, 3)",
    "MatrixElement(2*x, 0, 0)",
]


@pytest.mark.parametrize("source", CASES)
def test_mul_matrix_kind(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"], ns["y"] = module.symbols("x y")
        ns["A"] = module.MatrixSymbol("A", 1, 1)
        ns["B"] = module.MatrixSymbol("B", 3, 3)
        try:
            return "ok", str(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        ("test_mul_matrix_kind", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected, source
