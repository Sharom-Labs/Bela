"""Matrices with Float entries: inverses over ``RR[x]``, characteristic
polynomials over ``RR`` and ``RR[x]`` (SymPy's block decomposition and
Berkowitz steps, so the floating-point results agree) and eigenvalues:
against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "exp(Matrix([[1, 2], [3, 4], [5, 6]]))",
    "Matrix(22, 22, lambda i, j: (i + 2*j) % 7 + (5 if i == j else 0)).inv(method='BLOCK') == Matrix(22, 22, lambda i, j: (i + 2*j) % 7 + (5 if i == j else 0)).inv()",
    "Matrix([[1, 2], [3, 4]]).inv(method='BLOCK')",
    "Matrix([[1, 2], [3, 4]]).eigenvals(simplify=True)",
    "Matrix([[1, 2], [3, 4]]).eigenvals(simplify=True, multiple=True)",
    "Matrix([[x, 1], [1, x]]).eigenvals(simplify=True)",
    "Matrix([[1.5, 2], [3, 4]]).eigenvals(simplify=True)",
    "Matrix(1, 1, [x + Float('3.14159')]).inv()",
    "Matrix(2, 2, [0, Float('1.0'), 1, x])**-1",
    "Matrix([[x, 1.5], [1, 2]]).inv()",
    "Matrix([[x, 1.5, 0], [1, 2, y], [0.25, 0, 1]]).inv()",
    "Matrix([[x, 1.5], [2*x, 3.0]]).inv()",
    "Matrix(1, 1, [Float('0.5')]).charpoly(Symbol('lamda')).as_expr()",
    "Matrix([[1.5, 2], [3, 4]]).charpoly().as_expr()",
    "Matrix([[1.5, 2, 0], [3, 4, 1], [0, 0.5, 2]]).charpoly().as_expr()",
    "Matrix([[0.1, 0.2, 0, 0], [0.3, 0.7, 0, 0], [0, 0, 0.1, 0.2], [0, 0, 0.3, 0.7]]).charpoly().as_expr()",
    "Matrix([[0.1, 0, 0, 0.3], [0, 0.7, 0, 0], [0.2, 0, 0.1, 0], [0, 0.9, 0, 0.7]]).charpoly().as_expr()",
    "Matrix([[x, 2.5], [3, 4]]).charpoly().as_expr()",
    "Matrix([[1.0, 2], [3, x]]).eigenvals()",
    "Matrix([[1, 2], [3, 4.0]]).det()",
    "Matrix([[1, 2], [3, 4.0]]).inv()",
    "sorted(Matrix(1, 1, [Float('-2.5')]).eigenvals().items(), key=str)",
    "Matrix([[1.5, 2], [3, 4]]).eigenvals()",
    "Matrix([[1, 2], [3, 4.0]]).eigenvects()",
    "sorted(Matrix(1, 1, [Float('2.0e+10', 60)]).eigenvals().items(), key=str)",
    "Matrix([[0, -1.0], [1, 0]]).eigenvals()",
    "Matrix([[0, -1.0], [1, 0]]).eigenvects()",
    "Matrix([[1.5, 2, 3], [4, 5.25, 6], [7, 8, 9.125]]).eigenvects()",
    "Matrix([[1.5, sqrt(2), 0, 1], [pi, 5.25, 6, 0], [0, 1, 0.5, 2], [1, 0, 3, 4]]).eigenvects()",
    "Matrix([[1.0, I], [-I, 2]]).eigenvals()",
    "Matrix([[1.0, 0], [0, 1.0]]).eigenvals(multiple=True)",
    "Matrix([[0.0, 0], [0, 0.0]]).eigenvals()",
    "Matrix([[2.0, 1], [0, 2.0]]).eigenvects()",
    "Matrix([[Float('0.1', 30), 1], [2, 3]]).eigenvals()",
    "Matrix(6, 6, lambda i, j: Float((i+1)*(j+2) % 7) / 3).eigenvals()",
    "Matrix([[2.0, 0], [0, 3]]).jordan_form()",
    "Matrix([[1, 2], [3, 4.0]]).exp()",
    "Matrix([[2.0, 1], [0, 2]]).jordan_form()",
    "Matrix([[0.5, 0.25], [0.25, 0.5]]).diagonalize()",
    "Matrix([[x, 1.5], [0, 2]]).jordan_form()",
    "Matrix([[x, 1.5], [1, 2]]).eigenvects()",
    "Matrix([[1.0, 2], [3, x]]).eigenvects()",
    "Matrix([[Float('0.1', 30), 1], [0, 3]]).jordan_form()",
    "Matrix([[0, 1.0], [-1, 0]]).exp()",
    "Matrix([[1.5, 1], [0, 1.5]]).exp()",
    "Matrix([[2.0, 0], [0, 3]]).jordan_form(chop=True)",
    "Matrix([[1, 2], [3, 4.0]]).is_diagonalizable()",
    "Matrix([[1.0, 2], [2, 1.0]]).is_indefinite",
    "Matrix([[1.0, 0.5], [0.5, 1.0]]).is_positive_definite",
    "Matrix([[1.0, 1j], [-1j, 2]]).inv()",
    "Matrix([[sqrt(2), 1], [1, 2]]).eigenvects()",
    "Matrix([[1, I], [-I, 1]]).eigenvects()",
    "Matrix([[1, 2*I], [3, 4]]).eigenvects()",
    "Matrix([[x, sin(y)], [sin(y), x]]).eigenvects()",
    "Matrix([[exp(x), 1], [0, exp(x)]]).eigenvects()",
    "Matrix([[sqrt(3), 1, 0], [1, sqrt(3), 0], [0, 0, 2]]).eigenvects()",
    "Matrix([[1, I], [-I, 1]]).is_diagonalizable()",
    "Matrix([[sqrt(2), 1], [1, 2]]).diagonalize()",
    "Matrix([[x, 1], [0, sqrt(2)]]).eigenvects()",
    "Matrix([[pi, 1], [0, E]]).eigenvects()",
    "Matrix([[1, 2], [3, 4]]).eigenvects()",
    "Matrix([[sqrt(2), 1], [1, 2]]).charpoly()",
    "Matrix([[sqrt(2), 1], [1, 2]]).charpoly().as_expr()",
    "Matrix([[x, sin(y)], [cos(y), x]]).charpoly()",
    "Matrix([[sin(x)**2, cos(x)**2], [1, 1]]).charpoly()",
    "Matrix([[1, sqrt(3), 0], [sqrt(3), 2, 1], [0, 1, pi]]).charpoly()",
    "Matrix([[sqrt(2), 1], [1, 2]]).eigenvals()",
    "Matrix([[exp(x), 1], [0, exp(x)]]).eigenvals()",
    "Matrix([[3, 0], [0, 4]]).norm(2)",
    "Matrix([[x, 0], [0, y]]).singular_values()",
    "Matrix([[1, 2], [3, 4]]).norm(2)",
    "Matrix([[1, 2], [3, 4]]).condition_number()",
    "Matrix([[sqrt(2), 1], [1, 2]]).det(method='berkowitz')",
    "Matrix([[sqrt(2), 1], [1, 2]]).eigenvects()",
    "Matrix([[sqrt(2), 1], [1, 2]]).jordan_form()",
    # PurePoly(cp, x, domain=K) keeps the RealField's precision.
    "Matrix([[2, Float('-2.5', 30)], [0, 0]]).charpoly(Symbol('lamda')).as_expr()",
    "Matrix([[Float('2.0', 30), 1], [0, 0]]).charpoly()",
]


def test_dense_float_product_preserves_dot_order_and_precision():
    Matrix, Float = sympy_bela.Matrix, sympy_bela.Float
    large = Float("1e20", 15)
    # Adding 1 before subtracting the large term would lose it at 15 digits.
    weights = Matrix([[large, -large, Float("1.5")]])
    assert weights * Matrix([1, 1, 1]) == Matrix([[Float("1.5")]])
    mixed_precision = Matrix([[Float("0.5", 40), 1]]) * Matrix([3, 2])
    assert mixed_precision == Matrix([[Float("3.5", 40)]])
    assert Matrix([[Float("0.5"), -1]]) * Matrix([2, 1]) == Matrix([[0]])


def test_float_weights_times_symbolic_vector():
    x, y = sympy_bela.symbols("x y")
    Matrix, Float = sympy_bela.Matrix, sympy_bela.Float
    result = Matrix([[Float("0.25"), Float("-1.5")]]) * Matrix([x, y])
    assert result[0].args == (
        sympy_bela.Mul(Float("0.25"), x),
        sympy_bela.Mul(Float("-1.5"), y),
    )


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


# SymPy's search for the eigenvalue ends before it reaches the digits of the entry.
LONG_FLOAT = "sorted(Matrix(1, 1, [Float('2.0e+10', 60)]).eigenvals().items(), key=str)"


@pytest.mark.parametrize("src", CASES)
def test_float_matrices(src):
    expected = run(sympy, src)
    if src == LONG_FLOAT:
        assert expected.startswith("ERR PrecisionExhausted")
        expected = "[(Float('20000000000.0', precision=53), 1)]"
    assert run(sympy_bela, src) == expected
