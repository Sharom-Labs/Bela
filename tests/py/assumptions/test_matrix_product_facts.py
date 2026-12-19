"""Matrix predicates must agree with concrete counterexamples to closure."""

from sympy_bela.sympy import (
    Determinant,
    I,
    Identity,
    Matrix,
    MatrixSymbol,
    Q,
    Rational,
    ZeroMatrix,
    ask,
    diag,
    refine,
    symbols,
)


def test_refine_uses_actual_matrix_inverses():
    a = MatrixSymbol("A", 2, 2)
    u = Matrix([[0, I], [1, 0]])
    reflection = Matrix([[0, 1], [1, 0]])
    assert u.inv() == u.H != u.conjugate()
    assert refine(a.inverse(), Q.unitary(a)) == a.adjoint()
    assert refine(a.adjoint() * a, Q.unitary(a)) == Identity(2)
    assert (u.conjugate() * u) != Identity(2).as_explicit()
    assert (
        refine(a.conjugate() * a, Q.unitary(a)).subs(a, u).doit() == u.conjugate() * u
    )
    assert reflection.T * reflection == Identity(2).as_explicit()
    assert refine(a.inverse(), Q.orthogonal(a)) == a.T
    assert refine(Determinant(a), Q.orthogonal(a)).subs(a, reflection).doit() == -1


def test_matrix_product_inferences_respect_shape_and_zero():
    a, b = (MatrixSymbol(s, 2, 2) for s in "AB")
    r, t = MatrixSymbol("R", 2, 3), MatrixSymbol("T", 3, 2)
    x = symbols("x")
    sa, sb = Matrix([[1, 1], [1, 2]]), diag(2, 1)
    pa, pb = Matrix([[1, 2], [2, 5]]), Matrix([[10, -3], [-3, 1]])
    rr = Matrix([[1, 0, 0], [0, 1, 0]])
    tt = Matrix([[0, 0], [0, 1], [1, 0]])
    full = Q.fullrank(r) & Q.fullrank(t)
    zero = ZeroMatrix(2, 2).as_explicit()
    imag_identity = I * Identity(2).as_explicit()
    assert sa.T == sa and sb.T == sb and sa.det() != 0
    for m in [pa, pb]:
        assert m.T == m and m[0, 0] > 0 and m.det() > 0
    assert rr.rank() == tt.rank() == 2
    assert imag_identity.det() != 0
    for query, facts, witness in [
        (Q.symmetric(a * b), Q.symmetric(a) & Q.symmetric(b), (sa * sb).is_symmetric()),
        (
            Q.positive_definite(a * b),
            Q.positive_definite(a) & Q.positive_definite(b),
            (pa * pb)[1, 1] > 0,
        ),
        (Q.invertible(x * a), Q.invertible(a), (0 * sa).det() != 0),
        (Q.fullrank(r * t), full, (rr * tt).rank() == 2),
        (Q.fullrank(t * r), full, (tt * rr).rank() == 3),
        (Q.positive_definite(r.T * r), Q.fullrank(r), (rr.T * rr).det() != 0),
        (
            Q.positive_definite(a.T * a),
            Q.invertible(a),
            (imag_identity.T * imag_identity)[0, 0] > 0,
        ),
    ]:
        assert not witness
        assert ask(query, facts) is not True, (query, facts)
    assert (rr * tt).det() == 0 and (rr * rr.T).det() == 1
    assert ask(Q.invertible(r * t), full) is None
    assert zero == I * zero == zero.H
    assert ask(Q.real_elements(x * a), Q.real_elements(a) & Q.imaginary(x)) is not False
    assert ask(Q.real_elements(2 * a), ~Q.real_elements(a)) is False
    assert ask(Q.hermitian(I * a), Q.hermitian(a)) is not False
    assert ask(Q.fullrank(t * r), full) is False
    assert ask(Q.fullrank(a * r), Q.invertible(a) & Q.fullrank(r)) is True
    assert ask(Q.invertible(2 * a), Q.invertible(a)) is True
    assert ask(Q.positive_definite(a.adjoint() * a), Q.invertible(a)) is True
    real_invertible = Q.invertible(a) & Q.real_elements(a)
    assert ask(Q.positive_definite(a.T * a), real_invertible) is True


def test_orthogonal_is_not_necessarily_unitary_or_positive_definite():
    a = MatrixSymbol("A", 2, 2)
    m = Matrix([[Rational(5, 4), 3 * I / 4], [-3 * I / 4, Rational(5, 4)]])
    eye = Identity(2).as_explicit()
    assert m.T * m == eye and m.H * m != eye
    assert ask(Q.unitary(a), Q.orthogonal(a)) is None
    assert ask(Q.unitary(a), Q.orthogonal(a) & Q.real_elements(a)) is True
    assert ask(Q.positive_definite(a), Q.orthogonal(a)) is None
    assert ask(Q.invertible(a), Q.orthogonal(a)) is True
