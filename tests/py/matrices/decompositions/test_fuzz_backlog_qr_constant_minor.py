"""Exact constant complex minors must not require a fictitious sample symbol."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy as S
import sympy_bela.sympy as R

pytest.importorskip("flint")
from just.referee._referee import Evaluator, acb, arb, precision


def constant_matrix(lib, angle):
    # Original1794828879:57; project shrinker reduces angle12 to2.
    # The original catalan(-7) entry is exactly zero.
    return lib.Matrix([[lib.cos(angle), 0, 5], [-1, -2 * lib.I, 0], [1, 12, 5]])


def balls(matrix, evaluator):
    return [
        [evaluator(matrix[i, j]) for j in range(matrix.cols)]
        for i in range(matrix.rows)
    ]


@pytest.mark.parametrize("angle", [2, 12])
def test_constant_complex_qr_complete_factors_match_definition_and_reference(angle):
    a = constant_matrix(S, angle)
    reference_q, reference_r = a.QRdecomposition()
    native_q, native_r = constant_matrix(R, angle).QRdecomposition()
    q, r = [S.sympify(R.srepr(m)) for m in (native_q, native_r)]
    assert q.shape == r.shape == (3, 3)
    # Direct minors of successive original columns: -1, -12+2I,
    # -60+10I*(1-cos(angle)). Their rational components prove nonzero;
    # no transcendental approximation is needed for independence.
    assert S.re(S.expand(a.det())) == -60
    with precision(384):
        evaluator = Evaluator({})
        av, qv, rv, sqv, srv = [
            balls(m, evaluator) for m in (a, q, r, reference_q, reference_r)
        ]
        for matrix in (qv, rv, sqv, srv):
            for row in matrix:
                for value in row:
                    assert value.is_finite()
                    assert value.real.rad() < arb(2) ** -300
                    assert value.imag.rad() < arb(2) ** -300
        for i in range(3):
            for j in range(3):
                # Full reconstruction and Hermitian orthonormality, not just
                # compatible dimensions, one norm, or one expression signature.
                residual = sum((qv[i][k] * rv[k][j] for k in range(3)), acb(0))
                gram = sum((qv[k][i].conjugate() * qv[k][j] for k in range(3)), acb(0))
                assert (residual - av[i][j]).contains(0)
                assert (gram - int(i == j)).contains(0)
                assert (qv[i][j] - sqv[i][j]).contains(0)
                assert (rv[i][j] - srv[i][j]).contains(0)
