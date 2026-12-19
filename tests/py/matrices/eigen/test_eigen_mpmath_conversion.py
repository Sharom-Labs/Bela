"""Numerical matrices use mp.convert's protocols, not Expr._to_mpmath."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "value",
    [
        "oo",
        "-oo",
        "nan",
        "zoo",
        "oo*I",
        "-oo*I",
        "1+oo*I",
        "acot(I)",
        "I",
        "1+2*I",
        "Rational(2,3)",
        "sqrt(2)",
        "pi",
    ],
)
@pytest.mark.parametrize(
    "matrix_class",
    [
        "Matrix",
        "ImmutableMatrix",
        "SparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize("operation", ["eigenvals", "eigenvects"])
@pytest.mark.parametrize("digits", [5, 30])
def test_eigen_mpmath_conversion(value, matrix_class, operation, digits):
    def run(module):
        ns = public(module)
        matrix = getattr(module, matrix_class)(
            [
                [module.Float("1.0", digits), 1],
                [0, eval(value, ns)],
            ]
        )
        try:
            result = getattr(matrix, operation)()
            if operation == "eigenvals":
                return "ok", sorted((module.srepr(k), v) for k, v in result.items())
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (value, matrix_class, operation, digits)
