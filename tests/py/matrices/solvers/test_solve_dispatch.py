"""Source solve dispatch and raw Laplace/Cramer forms used by mechanics."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "method",
    ["GJ", "GE", "LU", "CH", "QR", "LDL", "PINV", "CRAMER", "ADJ", "DM", "unknown"],
)
@pytest.mark.parametrize(
    "entries,rhs",
    [
        ([[2, 1], [1, 3]], [[1], [2]]),
        ([[1, 0], [0, 0]], [[1], [0]]),
        ([[1, 0], [0, 1], [1, 1]], [[1], [2], [3]]),
    ],
)
def test_solve_dispatch(method, entries, rhs):
    def run(M):
        try:
            out = M.Matrix(entries).solve(M.Matrix(rhs), method=method)
        except (TypeError, ValueError, NotImplementedError, IndexError) as error:
            return type(error).__name__, str(error)
        # An underdetermined pseudoinverse introduces fresh arbitrary Dummies;
        # compare after substituting its arbitrary constants with one common
        # ordinary symbol, leaving the actual linear solution unchanged.
        dummies = out.atoms(M.Dummy)
        if dummies:
            out = out.xreplace(dict.fromkeys(dummies, M.Symbol("arbitrary")))
        return M.srepr(out), str(out)

    actual, expected = run(sympy_bela), run(sympy)
    if "nan" in expected[1]:
        # Intentional difference: docs/known-differences/elimination-divides-by-zeros-in-another-form.md
        assert actual[0] == "NonInvertibleMatrixError"
        return
    if method == "QR" and entries == [[1, 0], [0, 0]]:
        # SymPy gives one entry for the two unknowns of a singular system.
        assert actual[0] == "NonInvertibleMatrixError"
        return
    assert actual == expected


def test_cramer_callback_dispatch():
    def run(M):
        class Custom(M.MutableDenseMatrix):
            pass

        A = Custom([[2, 1], [1, 3]])
        b = M.Matrix([1, 2])
        out = A.solve(b, method="CRAMER")
        return M.srepr(out), str(out), type(out) is Custom

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("size", [3, 6, 10])
def test_sparse_laplace_cramer(size):
    def run(M):
        x = M.Symbol("x")
        A = M.eye(size)
        # Keep the sparse block pattern that made a factorial, unmemoized
        # first-row expansion unsuitable for the bicycle descriptor system.
        A[size - 2, size - 2] = x
        A[size - 1, size - 2] = 1
        A[size - 2, size - 1] = 2
        rhs = M.Matrix(range(1, size + 1))
        out = A.solve(rhs, method="CRAMER")
        return M.srepr(A.det(method="laplace")), M.srepr(out), str(out)

    assert run(sympy_bela) == run(sympy)
