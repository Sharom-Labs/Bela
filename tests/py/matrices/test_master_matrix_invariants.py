"""Independent checks of the adopted matrix fixes, not an oracle retarget."""

from random import Random

import pytest
import sympy as old
import sympy_bela.sympy as s

CLASSES = [s.Matrix, s.SparseMatrix, s.ImmutableMatrix, s.ImmutableSparseMatrix]


@pytest.mark.parametrize("cls", CLASSES)
def test_empty_diagonal_shape_and_retained_offset_errors(cls):
    # #28405: adopt the empty diagonal, not the unrelated offset extension.
    assert cls([]).diagonal() == cls(1, 0, [])
    assert cls([]).diagonal().shape == (1, 0)
    for rows, cols in [(0, 3), (3, 0), (0, 0)]:
        assert cls(rows, cols, []).diagonal().shape == (1, 0)
    with pytest.raises(ValueError, match=r"The 3 diagonal is out of range \[-2, 2\]"):
        cls.eye(3).diagonal(3)
    with pytest.raises(ValueError, match=r"The -3 diagonal is out of range \[-2, 2\]"):
        cls.eye(3).diagonal(-3)
    with pytest.raises(ValueError) as exc:
        old.Matrix([]).diagonal()
    assert str(exc.value) == "\nThe 0 diagonal is out of range [1, -1]"


def test_qr_symbolic_rank_reconstruction_seeded():
    # #29040: residual norm must be proved nonzero before normalization.
    a, b, k = s.symbols("a b k", real=True)
    A = s.Matrix([[a, k * a], [b, k * b]])
    Q, R = A.QRdecomposition()
    assert Q.shape == (2, 1) and R.shape == (1, 2)
    assert Q.applyfunc(s.simplify) == s.Matrix([a, b]) / s.sqrt(a * a + b * b)
    # At a=1 the norm is strictly positive, so this symbolic identity
    # does not require the simplifier to cancel an unknown sqrt conjugate.
    assert (Q.H * Q).subs(a, 1).applyfunc(s.simplify) == s.eye(1)
    rng = Random(29040)
    for _ in range(16):
        av, bv = rng.randint(1, 5), rng.randint(-5, 5)
        sub = {a: av, b: bv, k: rng.randint(-5, 5)}
        q, r, m = (v.subs(sub) for v in (Q, R, A))
        assert q.cols == m.rank() == 1
        assert (q * r - m).applyfunc(s.simplify) == s.zeros(2)
        assert (q.H * q).applyfunc(s.simplify) == s.eye(1)
    # A zero residual can precede another independent column.
    B = s.Matrix([[a, k * a, 0], [b, k * b, 0], [0, 0, 1]])
    q, r = B.QRdecomposition()
    assert q.cols == B.rank() == 2
    assert (q * r - B).applyfunc(s.simplify) == s.zeros(3)
    assert (q.H * q).subs(a, 1).applyfunc(s.simplify) == s.eye(2)


@pytest.mark.parametrize("cls", CLASSES)
def test_vector_pinv_exact_and_moore_penrose_seeded(cls):
    # #30780: no artificial pivot poles, including complex entries.
    x, y = s.symbols("x y")
    den = x * s.conjugate(x) + y * s.conjugate(y)
    row = cls([[x, y]])
    expected = cls([s.conjugate(x) / den, s.conjugate(y) / den])
    assert row.pinv() == expected
    assert row.T.pinv() == expected.T
    assert cls.zeros(1, 2).pinv() == cls.zeros(2, 1)
    rng = Random(30780)
    samples = [(0, 1), (1, 0), (s.I, 0), (0, s.I)]
    samples += [
        (
            rng.randint(1, 4) + s.I * rng.randint(-3, 3),
            rng.randint(-3, 3) + s.I * rng.randint(-3, 3),
        )
        for _ in range(12)
    ]
    for xv, yv in samples:
        for m, p in [(row, expected), (row.T, expected.T)]:
            m, p = m.subs({x: xv, y: yv}), p.subs({x: xv, y: yv})
            assert p == m.pinv()
            assert (m * p * m - m).applyfunc(s.simplify) == cls.zeros(*m.shape)
            assert (p * m * p - p).applyfunc(s.simplify) == cls.zeros(*p.shape)
            assert (m * p - (m * p).H).applyfunc(s.simplify) == cls.zeros(m.rows)
            assert (p * m - (p * m).H).applyfunc(s.simplify) == cls.zeros(m.cols)


def test_rational_float_eigenvalues_and_old_float_keys():
    # #29633: exactify BEFORE choosing numerical eigensolver.
    for cls in CLASSES:
        m = cls([[1.0, 0.0], [0.0, 2.0]])
        assert m.eigenvals(rational=True) == {s.Integer(1): 1, s.Integer(2): 1}
        assert all(not v.has(s.Float) for v in m.eigenvals(rational=True))
        assert m.eigenvals(rational=False) == {s.Float(1): 1, s.Float(2): 1}
    assert old.Matrix([[1.0, 0.0], [0.0, 2.0]]).eigenvals(rational=True) == {
        old.Float(1): 1,
        old.Float(2): 1,
    }
    m = s.Matrix([[1.0, 0.5], [0.5, 1.0]])
    assert m.eigenvals(rational=True) == {s.Rational(1, 2): 1, s.Rational(3, 2): 1}
    assert m.charpoly().degree() == 2


@pytest.mark.parametrize("cls", CLASSES)
def test_zero_infinity_scalar_and_hadamard_seeded(cls):
    # #28454: compare every entry with scalar arithmetic, implicit zeros too.
    values = [s.S.Zero, s.S.One, -s.S.One, s.oo, -s.oo, s.zoo, s.nan]
    rng = Random(28454)
    matrices = [cls([[0, 0], [0, 0]]), cls([[s.oo, 0], [0, s.oo]])]
    matrices += [cls(2, 3, [rng.choice(values) for _ in range(6)]) for _ in range(12)]
    for m in matrices:
        for c in values:
            assert m * c == cls(m.rows, m.cols, [v * c for v in m])
            if c is s.nan:
                # NaN's scalar-left dispatch absorbs matrices in both 1.14
                # and master; this adoption does not alter that contract.
                assert c * m is s.nan
                assert m.__rmul__(c) == cls(m.rows, m.cols, [c * v for v in m])
            else:
                assert c * m == cls(m.rows, m.cols, [c * v for v in m])
        n = cls(m.rows, m.cols, [rng.choice(values) for _ in m])
        assert m.multiply_elementwise(n) == cls(
            m.rows, m.cols, [a * b for a, b in zip(m, n)]
        )
    assert old.Matrix([old.oo]) * 0 == old.zeros(1)
    assert old.Matrix([0]) * old.oo == old.zeros(1)


def test_sdm_exraw_dense_reconstruction_seeded():
    from sympy_bela.sympy.polys.domains import EXRAW
    from sympy_bela.sympy.polys.matrices.sdm import SDM

    rng = Random(877878)
    values = [s.S.Zero, s.S.One, s.oo, -s.oo, s.zoo, s.nan]

    def sparse(vals):
        return SDM(
            {
                i: {j: vals[3 * i + j] for j in range(3) if vals[3 * i + j] != 0}
                for i in range(2)
                if any(vals[3 * i + j] != 0 for j in range(3))
            },
            (2, 3),
            EXRAW,
        )

    for _ in range(12):
        a, b = ([rng.choice(values) for _ in range(6)] for _ in range(2))
        A, B = sparse(a), sparse(b)
        assert A.mul_elementwise(B) == sparse([x * y for x, y in zip(a, b)])
        for c in values:
            assert A.mul(c) == sparse([x * c for x in a])
            assert A.rmul(c) == sparse([c * x for x in a])


def test_noncommutative_inverse_block_substitutions_seeded():
    # #28294: symbols are replaced by noncommuting 2x2 rational blocks.
    # Both products are checked in full, not only the simplifiable entries
    # of the original symbolic Schur test.
    A, B, C, D = s.symbols("A B C D", commutative=False)
    symbolic = s.Matrix([[A, B], [C, D]]).inverse_GE()
    rng = Random(28294)
    checked = 0
    for _ in range(30):
        blocks = [
            s.Matrix(2, 2, [rng.randint(-3, 3) for _ in range(4)]) for _ in range(4)
        ]
        a, b, c, d = blocks
        m = a.row_join(b).col_join(c.row_join(d))
        if a.det() == 0 or m.det() == 0 or a * b == b * a:
            continue

        # Evaluate the free-algebra expression recursively, avoiding scalar
        # substitution's commutativity assumptions for matrix-valued symbols.
        def evaluate(expr, blocks=blocks):
            if expr in (A, B, C, D):
                return blocks[(A, B, C, D).index(expr)]
            if expr.is_Add:
                result = s.zeros(2)
                for term in expr.args:
                    result += evaluate(term)
                return result
            if expr.is_Mul:
                result = s.eye(2)
                for term in expr.args:
                    result = result * evaluate(term)
                return result
            if expr.is_Pow:
                return evaluate(expr.base) ** expr.exp
            return expr * s.eye(2)

        p = (
            evaluate(symbolic[0, 0])
            .row_join(evaluate(symbolic[0, 1]))
            .col_join(evaluate(symbolic[1, 0]).row_join(evaluate(symbolic[1, 1])))
        )
        assert m * p == p * m == s.eye(4)
        assert p == m.inv()
        checked += 1
    assert checked >= 10
