"""Unabridged matrix regressions from pinned master 33ba4758383a.

Function bodies (including every assertion) are upstream; only imports
use bela. See test_master_original_provenance.py for AST fingerprints.
"""

from sympy_bela.sympy import Matrix, factor_nc, symbols


def test_inverse_GE_noncommutative():
    A, B, C, D = symbols("A, B, C, D", commutative=False)
    M = Matrix([[A, B], [C, D]])

    # Appealing to convenient authority,
    # https://en.wikipedia.org/wiki/Schur_complement
    S = D - C * A ** (-1) * B
    M_inv_expected = Matrix(
        [
            [
                A ** (-1) + A ** (-1) * B * S ** (-1) * C * A ** (-1),
                -(A ** (-1)) * B * S ** (-1),
            ],
            [-(S ** (-1)) * C * A ** (-1), S ** (-1)],
        ]
    )

    M_inv = M.inverse_GE()
    assert M_inv == M_inv_expected

    # This result also agrees with Block inverse, upon expansion:
    assert M_inv == M.inverse_BLOCK().expand()

    # SymPy noncommutative simplification calls can currently
    # verify that M * M_inv == I and M_inv * M == I
    # for only 3 of 4 entries each, so we check those:
    M_M_inv = (M * M_inv).expand().applyfunc(factor_nc)
    assert M_M_inv[0, 0] == 1
    assert M_M_inv[0, 1] == 0
    # assert M_M_inv[1, 0] == 0
    assert M_M_inv[1, 1] == 1

    M_inv_M = (M_inv * M).expand().applyfunc(factor_nc)
    assert M_inv_M[0, 0] == 1
    # assert M_inv_M[0, 1] == 0
    assert M_inv_M[1, 0] == 0
    assert M_inv_M[1, 1] == 1
