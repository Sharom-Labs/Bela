"""Numerical matrices use mp.convert's protocols, not Expr._to_mpmath."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

# The second eigenvalue where SymPy has a PrecisionExhausted error.
EXHAUSTED = {"1+2*I": 1 + 2j, "sqrt(2)": 2**0.5, "pi": 3.141592653589793}


def check_eigenvalues(matrix, operation, second):
    if operation == "eigenvals":
        pairs = matrix.eigenvals().items()
    else:
        pairs = [(value, count) for value, count, _ in matrix.eigenvects()]
        for value, _, (vector,) in matrix.eigenvects():
            residual = matrix * vector - value * vector
            assert all(abs(complex(v)) < 1e-14 for v in residual)
            assert max(abs(complex(v)) for v in vector) > 0.5
    (one, count), (other, other_count) = pairs
    assert (count, other_count) == (1, 1)
    assert abs(complex(one) - 1) < 1e-14
    assert abs(complex(other) - second) < 1e-14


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
    def made(module):
        return getattr(module, matrix_class)(
            [
                [module.Float("1.0", digits), 1],
                [0, eval(value, public(module))],
            ]
        )

    def run(module):
        matrix = made(module)
        try:
            result = getattr(matrix, operation)()
            if operation == "eigenvals":
                return "ok", sorted((module.srepr(k), v) for k, v in result.items())
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = run(sympy)
    if digits == 30 and value in EXHAUSTED:
        assert expected[:2] == ("err", "PrecisionExhausted")
        check_eigenvalues(made(sympy_bela), operation, EXHAUSTED[value])
        return
    assert run(sympy_bela) == expected, (value, matrix_class, operation, digits)
