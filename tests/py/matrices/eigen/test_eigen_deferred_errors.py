"""An eigenvalue fallback must not lose or leak an earlier evalf failure."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "matrix_class",
    [
        "Matrix",
        "ImmutableMatrix",
        "SparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize("digits", [5, 15, 30, 60])
@pytest.mark.parametrize("operation", ["eigenvals", "eigenvects"])
def test_eigen_deferred_error_and_recovery(matrix_class, digits, operation):
    def run(module):
        matrix = getattr(module, matrix_class)(
            [
                [1, 1, module.besselj(0, module.nan)],
                [0, -1, -1],
                [0, module.Float("0.5", digits), 0],
            ]
        )
        results = []
        for _ in range(2):
            try:
                getattr(matrix, operation)()
                results.append(("ok",))
            except Exception as error:  # noqa: BLE001 - compare the error
                results.append(("err", type(error).__name__, str(error)))
            # Previously the deferred ValueError escaped here instead.
            results.append(module.srepr(module.Integer(0) + 1))
            x = module.Symbol("x")
            other = module.Matrix([[0, x], [0, module.bessely(2**64 + 1, 1)]])
            try:
                other.T * other
                results.append(("ok",))
            except Exception as error:  # noqa: BLE001 - compare the error
                results.append(("err", type(error).__name__, str(error)))
        return results

    # The entry has no value in bela, so the matrix has no eigenvalues to give.
    undecided = "cannot decide whether a pivot or divisor is zero"
    expected = [
        ("err", "ValueError", undecided)
        if "inf or nan to int" in outcome[-1]
        else outcome
        for outcome in run(sympy)
    ]
    assert run(sympy_bela) == expected, (matrix_class, digits, operation)
