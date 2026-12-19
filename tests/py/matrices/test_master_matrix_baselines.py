"""Literal 1.14 wrong results/errors alongside the adopted native results."""

import ast
from pathlib import Path

import pytest
import sympy as old
import sympy_bela.sympy as s


def original_complex_matrix(module):
    source = Path(__file__).with_name("test_master_eigen_originals.py").read_text()
    function = next(
        n
        for n in ast.parse(source).body
        if isinstance(n, ast.FunctionDef) and n.name == "test_issue_28793"
    )
    # The exact original 8x8 input, not a smaller invented surrogate.
    assignment = function.body[0]
    assert isinstance(assignment, ast.Assign) and assignment.targets[0].id == "A"
    namespace = {name: getattr(module, name) for name in ["Matrix", "sqrt", "I", "pi"]}
    exec(  # noqa: S102 - execute only the fingerprinted local test input
        compile(
            ast.Module(body=[assignment], type_ignores=[]), "<original input>", "exec"
        ),
        namespace,
    )
    return namespace["A"]


def test_literal_114_qr_and_vector_pinv_wrong_results():
    a, b, k = old.symbols("a b k", real=True)
    Q, R = old.Matrix([[a, k * a], [b, k * b]]).QRdecomposition()
    assert Q.shape == R.shape == (2, 2)
    assert Q.H.multiply(Q).applyfunc(old.simplify).has(old.nan)
    x, y = old.symbols("x y")
    assert old.Matrix([[x, y]]).pinv().subs({x: 0, y: 1}) == old.Matrix(
        [old.nan, old.nan]
    )
    x, y = s.symbols("x y")
    assert s.Matrix([[x, y]]).pinv().subs({x: 0, y: 1}) == s.Matrix([0, 1])


def test_original_complex_matrix_old_literal_error_and_native_reconstruction():
    with pytest.raises(TypeError) as error:
        original_complex_matrix(old).charpoly()
    assert (
        str(error.value)
        == "Invalid comparison of non-real -sqrt(2)*I*pi*(1 + sqrt(2))/2"
    )
    A = original_complex_matrix(s)
    eigenvectors = A.eigenvects()
    columns = [v for _, _, basis in eigenvectors for v in basis]
    assert len(columns) == 8
    P = s.Matrix.hstack(*columns)
    D = s.diag(*(value for value, _, basis in eigenvectors for _ in basis))
    assert P.rank() == 8
    assert (A * P - P * D).applyfunc(s.expand) == s.zeros(8)
    assert (P * D * P.inv() - A).applyfunc(s.expand) == s.zeros(8)
    z = s.Symbol("z")
    expected = s.prod((z - value) ** mult for value, mult, _ in eigenvectors)
    assert s.expand(A.charpoly(z).as_expr() - expected) == 0


def test_repeated_eigenvalue_similarity_seeded():
    from random import Random

    rng = Random(28805)
    # Equal roots in distinct SCCs need not have identical expression trees.
    r = s.sqrt(2)
    forms = [s.I * s.pi * (1 + r), s.I * s.pi + s.I * s.pi * r, 2 * s.I * s.pi]
    for _ in range(8):
        # Unipotent integral similarity has determinant one independently.
        P = s.Matrix(
            [
                [1, rng.randint(-3, 3), rng.randint(-3, 3)],
                [0, 1, rng.randint(-3, 3)],
                [0, 0, 1],
            ]
        )
        A = P * s.diag(*forms) * P.inv()
        vals = A.eigenvals()
        assert sorted(vals.values()) == [1, 2]
        assert sum(vals.values()) == A.rows
        assert (
            s.expand(sum(value * mult for value, mult in vals.items()) - A.trace()) == 0
        )
        for value, mult, basis in A.eigenvects():
            assert len(basis) == mult
            assert s.Matrix.hstack(*basis).rank() == mult
            for v in basis:
                assert (A * v - value * v).applyfunc(s.expand) == s.zeros(3, 1)
