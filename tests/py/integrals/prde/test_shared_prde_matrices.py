"""prde.poly_linear_constraints and constant_system keep PolyMatrix rings and shapes."""

import sympy_bela.sympy as S
from sympy_bela.sympy.integrals.prde import constant_system, poly_linear_constraints
from sympy_bela.sympy.integrals.risch import DifferentialExtension
from sympy_bela.sympy.polys.polymatrix import PolyMatrix


def test_constraint_matrix_domain_and_empty_shape():
    t = S.Symbol("t")
    polys = [S.Poly(t**2 + t, t), S.Poly(t**2 + 1, t)]
    denominator = S.Poly(t + 1, t)
    reduced, matrix = poly_linear_constraints(polys, denominator)
    assert isinstance(matrix, PolyMatrix)
    assert matrix.shape == (1, 2)
    assert matrix.gens == (t,)
    assert str(matrix.ring) == "QQ[t]"
    assert list(matrix) == [S.Poly(0, t, domain="QQ"), S.Poly(2, t, domain="QQ")]
    assert reduced == (S.Poly(t, t), S.Poly(t - 1, t))


def test_constant_system_accepts_owned_nominal_matrices():
    x, t = S.symbols("x t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x)]})
    matrix = PolyMatrix([[1, 0], [0, 1]], t)
    rhs = PolyMatrix([[1], [0]], t)
    result = constant_system(matrix, rhs, de)
    assert result[0].shape == (2, 2)
    assert result[1].shape == (2, 1)
    assert all(isinstance(item, PolyMatrix) for item in result)
