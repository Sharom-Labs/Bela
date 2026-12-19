"""``Mod`` of explicit matrices (``MatrixBase._eval_Mod``, a matrix
divisor) and ``is_hermitian`` with adjoints of noncommutative entries,
against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "Mod(Matrix([-1, 1, 2]), 3)",
    "Mod(Matrix([10, 20, -15]), 4)",
    "Mod(Matrix([[1, 2]]), 2)",
    "Mod(ImmutableSparseMatrix([[5, 2]]), 3)",
    "Mod(Matrix([x, 2*x]), x)",
    "Mod(Matrix([1, 2]), 0)",
    "Mod(Matrix([1, 2]), oo)",
    "Mod(3, Matrix([[2]]))",
    "Mod(3, Matrix([1, 2]))",
    "Mod(3, MatrixSymbol('X', 2, 2))",
    "Matrix([[b]]).is_hermitian",
    "Matrix([[b, c], [Dagger(c), b]]).is_hermitian",
    "Matrix([[b, c], [c, b]]).is_hermitian",
    "Matrix([[b, c], [transpose(c), b]]).is_hermitian",
    "Matrix([[1, I], [-I, 1]]).is_hermitian",
    "Matrix([[x, I], [-I, 1]]).is_hermitian",
    "Matrix([[c]]).is_hermitian",
]


def run(mod, expr):
    ns = {}
    exec(  # noqa: S102
        f"from {mod} import *\n"
        f"from {mod}.physics.quantum.operator import HermitianOperator, Operator, Dagger",
        ns,
    )
    ns.update(
        x=ns["Symbol"]("x"),
        b=ns["HermitianOperator"]("b"),
        c=ns["Operator"]("c"),
    )
    try:
        e = eval(expr, ns)
    except Exception as ex:  # noqa: BLE001
        return ("err", type(ex).__name__, str(ex))
    return ("ok", str(e), type(e).__name__)


@pytest.mark.parametrize("expr", CASES)
def test_matches_sympy(expr, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_matrix_mod_hermitian", expr), lambda: run(sympy.__name__, expr)
    )
    assert run(sympy_bela.__name__, expr) == expected
