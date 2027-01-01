"""Equal numbers in different forms, and rules that hold under a condition only.

The expected values follow from identities such as log(6) = log(2) + log(3),
from the definition of the operation, or from the small examples named.
"""

import pytest
from sympy_bela.sympy import (
    BlockDiagMatrix,
    BlockMatrix,
    HadamardPower,
    I,
    Identity,
    Inverse,
    MatPow,
    Matrix,
    MatrixSlice,
    MatrixSymbol,
    OneMatrix,
    Q,
    Rational,
    S,
    Symbol,
    ZeroMatrix,
    ask,
    block_collapse,
    cos,
    expand,
    log,
    sin,
    solve,
    sqrt,
    symbols,
    tan,
)

x, z = symbols("x z")
n = Symbol("n", integer=True, positive=True)
k = Symbol("k", integer=True)
A, B = MatrixSymbol("A", 2, 2), MatrixSymbol("B", 2, 2)
X, Y = MatrixSymbol("X", n, n), MatrixSymbol("Y", n, n)
G = MatrixSymbol("G", 4, 5)

# One eigenvalue in two forms, on a Jordan block.
BLOCKS = [
    (sin(x) ** 2, 1 - cos(x) ** 2),
    (sin(1) ** 2, 1 - cos(1) ** 2),
    (log(6), log(2) + log(3)),
    (tan(1) * cos(1), sin(1)),
    (sqrt(3 + 2 * sqrt(2)), 1 + sqrt(2)),
]


@pytest.mark.parametrize(("a", "b"), BLOCKS)
def test_a_jordan_block_is_not_diagonalizable(a, b):
    m = Matrix([[a, 1], [0, b]])
    assert sorted(m.eigenvals().values()) == [2]
    assert not m.is_diagonalizable()
    ((_, multiplicity, vectors),) = m.eigenvects()
    assert multiplicity == 2
    assert len(vectors) == 1
    assert vectors[0][1] == 0
    p, j = m.jordan_form()
    assert j[0, 1] == 1
    assert abs(complex(p.det().subs(x, Rational(1, 3)))) > 1e-9


def test_eigenvectors_of_a_zero_matrix_in_another_form():
    m = Matrix([[0, log(6) - log(2) - log(3)], [0, 0]])
    ((value, multiplicity, vectors),) = m.eigenvects()
    assert (value, multiplicity, len(vectors)) == (0, 2, 2)


def test_exponential_of_a_zero_matrix_in_another_form():
    m = Matrix([[log(6) - log(2) - log(3), 0], [0, 0]])
    difference = m.exp() - Matrix([[1, 0], [0, 1]])
    assert all(abs(complex(entry)) < 1e-12 for entry in difference)


def test_block_collapse_inverts_the_blocks():
    got = block_collapse(Inverse(BlockDiagMatrix(A, B)))
    assert got == BlockDiagMatrix(A.I, B.I)


@pytest.mark.parametrize("step", [1, 2, 3, 4, 7])
@pytest.mark.parametrize("start", [0, 1, 2])
def test_slice_lengths_are_those_of_python(start, step):
    row = Matrix(1, 5, [1, 2, 3, 4, 5])
    expected = [1, 2, 3, 4, 5][start:5:step]
    part = MatrixSlice(row, (0, 1), (start, 5, step))
    assert part.shape == (1, len(expected))
    assert list(part.as_explicit()) == expected


def test_slice_of_a_slice_with_a_step():
    assert G[:, ::2][:, 0:3].shape == (4, 3)
    assert G[:, ::2][:, 1:3][0, 1] == G[0, 4]
    with pytest.raises(IndexError):
        G[:, ::2][:, 0:4]


def test_nested_powers():
    # diag(-1, 2) squared is diag(1, 4), with the root diag(1, 2).
    root = (A**2) ** S.Half
    assert root != A
    assert root.subs(A, Matrix([[-1, 0], [0, 2]])).doit() == Matrix([[1, 0], [0, 2]])
    assert MatPow(MatPow(A, k), 1 / k).doit() != A
    assert (A**S.Half) ** 2 == A
    assert (A**2) ** 3 == A**6


def test_symbolic_powers_of_constant_matrices():
    ones, zeros = OneMatrix(3, 3) ** k, ZeroMatrix(3, 3) ** k
    assert ones.subs(k, 0).doit() == Identity(3)
    assert zeros.subs(k, 0).doit() == Identity(3)
    assert OneMatrix(3, 3) ** n == 3 ** (n - 1) * OneMatrix(3, 3)
    assert ZeroMatrix(3, 3) ** n == ZeroMatrix(3, 3)


def test_transpose_of_a_power_with_a_matrix_as_exponent():
    c = MatrixSymbol("C", 2, 3)
    assert HadamardPower(2, c).T.doit() == HadamardPower(2, c.T)
    assert HadamardPower(c, 2).T.doit() == HadamardPower(c.T, 2)


def test_triple_root_in_another_form():
    q = 1 + sqrt(2)
    roots = solve(expand((z - q) ** 3), z)
    assert roots
    assert all(abs(complex(root) - complex(q)) < 1e-9 for root in roots)


def test_projection_uses_the_complex_inner_product():
    v = Matrix([1, I])
    assert v.project(v) == v
    assert Matrix([I, 1]).project(v) == Matrix([0, 0])
    assert Matrix([1, 2]).project(Matrix([1, 1])) == Matrix([1, 1]) * Rational(3, 2)


def test_hermitian_expressions():
    both = Q.hermitian(X) & Q.hermitian(Y)
    assert ask(Q.hermitian(X + Y), both) is True
    for e in (X.T, X.I, X**2):
        assert ask(Q.hermitian(e), Q.hermitian(X)) is True
    assert ask(Q.hermitian(X)) is None
    assert ask(Q.hermitian(Identity(n))) is True


def test_open_questions_about_matrices_stay_open():
    corner = A[0:1, 0:1]
    assert ask(Q.symmetric(X + Y)) is None
    # [[0, 1], [1, 0]] is invertible and orthogonal; its corner is 0.
    for fact in (Q.invertible, Q.orthogonal, Q.unitary, Q.fullrank):
        assert ask(fact(corner), fact(A)) is None
    blocks = BlockMatrix([[A, B], [B, A]])
    for fact in (Q.integer_elements, Q.real_elements, Q.complex_elements):
        assert ask(fact(blocks)) is None
    # 2*I to the power I is not positive definite.
    assert ask(Q.positive_definite(X**I), Q.positive_definite(X)) is None
    assert ask(Q.positive_definite(X**2), Q.positive_definite(X)) is True


def test_matrices_of_ones():
    # The rank is 1.
    assert ask(Q.fullrank(OneMatrix(1, 5))) is True
    assert ask(Q.fullrank(OneMatrix(2, 5))) is False
    assert ask(Q.invertible(OneMatrix(3, 3))) is False
    for fact in (Q.invertible, Q.positive_definite, Q.diagonal):
        assert ask(fact(OneMatrix(n, n))) is None


def test_lu_solve_takes_the_largest_float_as_pivot():
    m = Matrix([[1e-20, 1], [1, 1]])
    solution = m.LUsolve(Matrix([1, 2]))
    assert all(abs(float(entry) - 1) < 1e-12 for entry in solution)
    inverse = m.inv(method="LU")
    assert abs(float(inverse[0, 0]) + 1) < 1e-12


def test_condition_number_of_a_wide_matrix():
    # The one singular value of a row is its length, here 3.
    row = Matrix([[1, 2, 2]])
    assert row.condition_number() == 1
    assert Matrix([[1, 0, 0], [0, 2, 0]]).condition_number() == 2
    assert Matrix([[1, 0, 0], [0, 2, 0]]).norm(-2) == 1


def test_insert_into_a_matrix_without_entries():
    assert Matrix(2, 0, []).row_insert(0, Matrix(1, 0, [])).shape == (3, 0)
    assert Matrix(0, 3, []).col_insert(0, Matrix(0, 2, [])).shape == (0, 5)
    assert Matrix(0, 0, []).row_insert(0, Matrix([[1, 2]])) == Matrix([[1, 2]])
