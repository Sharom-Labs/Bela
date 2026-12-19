"""Unabridged matrix regressions from pinned master 33ba4758383a.

Function bodies (including every assertion) are upstream; only imports
use bela. See test_master_original_provenance.py for AST fingerprints.
"""

from pytest import raises
from sympy_bela.sympy import (
    QQ,
    ZZ,
    Matrix,
    Rational,
    Symbol,
    matrix_multiply_elementwise,
    nan,
    ones,
    oo,
    zoo,
)
from sympy_bela.sympy.abc import x
from sympy_bela.sympy.matrices.exceptions import ShapeError
from sympy_bela.sympy.polys.domains import EXRAW
from sympy_bela.sympy.polys.matrices.exceptions import DMDomainError, DMShapeError
from sympy_bela.sympy.polys.matrices.sdm import SDM


def test_multiplication():
    a = Matrix(
        (
            (1, 2),
            (3, 1),
            (0, 6),
        )
    )

    b = Matrix(
        (
            (1, 2),
            (3, 0),
        )
    )

    raises(ShapeError, lambda: b * a)
    raises(TypeError, lambda: a * {})

    c = a * b
    assert c[0, 0] == 7
    assert c[0, 1] == 2
    assert c[1, 0] == 6
    assert c[1, 1] == 6
    assert c[2, 0] == 18
    assert c[2, 1] == 0

    c = a @ b
    assert c[0, 0] == 7
    assert c[0, 1] == 2
    assert c[1, 0] == 6
    assert c[1, 1] == 6
    assert c[2, 0] == 18
    assert c[2, 1] == 0

    h = matrix_multiply_elementwise(a, c)
    assert h == a.multiply_elementwise(c)
    assert h[0, 0] == 7
    assert h[0, 1] == 4
    assert h[1, 0] == 18
    assert h[1, 1] == 6
    assert h[2, 0] == 0
    assert h[2, 1] == 0
    raises(ShapeError, lambda: matrix_multiply_elementwise(a, b))

    c = b * Symbol("x")
    assert isinstance(c, Matrix)
    assert c[0, 0] == x
    assert c[0, 1] == 2 * x
    assert c[1, 0] == 3 * x
    assert c[1, 1] == 0

    c2 = x * b
    assert c == c2

    c = 5 * b
    assert isinstance(c, Matrix)
    assert c[0, 0] == 5
    assert c[0, 1] == 2 * 5
    assert c[1, 0] == 3 * 5
    assert c[1, 1] == 0

    c = Matrix([oo])
    assert c * 0 == Matrix([nan])
    assert 0 * c == Matrix([nan])

    c = Matrix([[oo, 0], [5, oo]])
    assert c * 0 == Matrix([[nan, 0], [0, nan]])
    assert 0 * c == Matrix([[nan, 0], [0, nan]])

    M = Matrix([[oo, 0], [0, oo]])
    assert M**2 == M

    M = Matrix([[oo, oo], [0, 0]])
    assert M**2 == Matrix([[nan, nan], [nan, nan]])

    M = Matrix([[0]])
    assert M * oo == Matrix([[nan]])
    assert oo * M == Matrix([[nan]])

    M = Matrix([[5, 0], [0, oo]])
    assert M * zoo == Matrix([[zoo, nan], [nan, zoo]])

    M = Matrix([0, 1, 2])
    assert M * 3 == Matrix([0, 3, 6])

    M = Matrix([0, 1, zoo])
    assert M / 0 == Matrix([nan, zoo, zoo])

    # SymPy issue 22353
    A = Matrix(ones(3, 1))
    _h = -Rational(1, 2)
    B = Matrix([_h, _h, _h])
    assert A.multiply_elementwise(B) == Matrix([[_h], [_h], [_h]])


def test_SDM_mul_elementwise():
    A = SDM({0: {0: ZZ(2), 1: ZZ(2)}}, (2, 2), ZZ)
    B = SDM({0: {0: ZZ(4)}, 1: {0: ZZ(3)}}, (2, 2), ZZ)
    C = SDM({0: {0: ZZ(8)}}, (2, 2), ZZ)
    assert A.mul_elementwise(B) == C
    assert B.mul_elementwise(A) == C

    D = SDM({}, (1, 1), EXRAW)
    E = SDM({0: {0: oo}}, (1, 1), EXRAW)
    F = SDM({0: {1: 1}}, (2, 2), EXRAW)
    G = SDM({0: {1: 1}, 1: {0: oo}}, (2, 2), EXRAW)

    assert D.mul_elementwise(E) == SDM({0: {0: nan}}, (1, 1), EXRAW)
    assert F.mul_elementwise(G) == SDM({0: {1: 1}, 1: {0: nan}}, (2, 2), EXRAW)

    Aq = A.convert_to(QQ)
    A1 = SDM({0: {0: ZZ(1)}}, (1, 1), ZZ)

    raises(DMDomainError, lambda: Aq.mul_elementwise(B))
    raises(DMShapeError, lambda: A1.mul_elementwise(B))


def test_SDM_scalar_mul_exraw():
    A1 = SDM({}, (1, 1), EXRAW)
    expected1 = SDM({0: {0: nan}}, (1, 1), EXRAW)
    assert A1.mul(oo) == expected1
    assert A1.rmul(oo) == expected1

    A2 = SDM({0: {1: EXRAW(5)}}, (1, 2), EXRAW)
    expected2 = SDM({0: {0: nan, 1: zoo}}, (1, 2), EXRAW)
    assert A2.mul(zoo) == expected2

    A3 = SDM({0: {0: ZZ(1), 1: ZZ(2)}}, (1, 2), ZZ)
    expected3 = SDM({0: {0: ZZ(3), 1: ZZ(6)}}, (1, 2), ZZ)
    scalar = ZZ(3)
    assert A3.mul(scalar) == expected3
    assert A3.rmul(scalar) == expected3
