"""Keep QR projection denominators factored until the quotient is formed."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "matrix_class",
    ["Matrix", "ImmutableMatrix", "SparseMatrix", "ImmutableSparseMatrix"],
)
@pytest.mark.parametrize("case", ["one_row", "complex_column", "shrunk_upper_triangle"])
def test_projection_cancels_hermitian_norm(matrix_class, case):
    def outcome(module):
        x, z = module.symbols("x z")
        n = module.Symbol("n", negative=True)
        if case == "one_row":
            entries = [[x + 1, 1]]
        elif case == "shrunk_upper_triangle":
            entries = [[x - 1, 1], [0, 1]]
        else:
            entries = [[0, n], [x + z, module.I]]
        q, r = getattr(module, matrix_class)(entries).QRdecomposition()
        return module.srepr(q), module.srepr(r)

    assert outcome(sympy_bela) == outcome(sympy)


def test_projection_fix_retains_adopted_nonfinite_arithmetic():
    # #28454: QR must not hide implicit 0*nan by skipping part of an R row.
    _, r = sympy_bela.Matrix([[sympy_bela.nan, 0], [-1, 1]]).QRdecomposition()
    assert sympy_bela.srepr(r[1, 0]) == sympy.srepr(sympy.S.Zero * sympy.S.NaN)
