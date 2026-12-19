"""NaN's __add__, __sub__, __mul__ and __truediv__ return nan for anything
strict sympify accepts or that has an `_op_priority` (a matrix, a set, a
tuple, a Poly), as SymPy's `_sympifyit` methods do (differential fuzzer)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions
from module_namespace import public

MATRIX_ADOPTIONS = load_adoptions("nan_matrix_adoptions.json")
from reference_outcome import expected_outcome

CASES = [
    "nan*eye(2)",
    "eye(2)*nan",
    "nan + eye(2)",
    "nan - eye(2)",
    "eye(2) - nan",
    "nan/eye(2)",
    "nan**eye(2)",
    "nan*ImmutableMatrix(eye(2))",
    "nan + Tuple(1)",
    "nan*Interval(0, 1)",
    "nan + FiniteSet(1)",
    "nan*true",
    "nan - Eq(x, 1)",
    "nan*Poly(x)",
    "nan + [1]",
    "nan*(1, 2)",
    "nan + 'x'",
    "nan + MatrixSymbol('X', 2, 2)",
    "nan*Array([1, 2])",
    "nan + x",
    "Add(nan, x, evaluate=False)",
    "Matrix(2, 2, [Rational(5, 6), tan(zoo), cos(x), 0]).exp()",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    expected = adopted_expected(MATRIX_ADOPTIONS, src, expected)
    assert run(sympy_bela, src) == expected


@pytest.mark.parametrize("kind", ["Matrix", "SparseMatrix", "ImmutableMatrix"])
def test_nan_scalar_product_checks_every_implicit_zero(kind):
    # #28454: sparse storage cannot erase undefined scalar products.
    matrix = getattr(sympy_bela, kind)(sympy_bela.eye(2))
    actual = matrix * sympy_bela.nan
    for i in range(2):
        for j in range(2):
            assert matrix[i, j] * sympy_bela.nan is sympy_bela.nan
            assert actual[i, j] is sympy_bela.nan
    assert matrix * 3 == getattr(sympy_bela, kind)([[3, 0], [0, 3]])
    item = MATRIX_ADOPTIONS["eye(2)*nan"]
    assert run(sympy, "eye(2)*nan") == item["old"]
    assert sympy.srepr(sympy.Matrix(2, 2, [sympy.nan] * 4)) == item["expected"]
