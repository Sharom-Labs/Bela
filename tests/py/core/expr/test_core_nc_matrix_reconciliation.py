"""#28294: full finite block certificates for the original public inputs."""

import pytest
import sympy as ref
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import load_adoptions
from nc_cases import NS, run

ADOPTIONS = load_adoptions("nc_matrix_adoptions.json")


def block_entry(expr, values):
    """Evaluate an ordered rational expression in M_2(Q), not scalar algebra."""
    if expr.is_Symbol:
        return values[expr.name]
    if expr.is_Number:
        return ref.Rational(str(expr)) * ref.eye(2)
    if expr.is_Add:
        return sum((block_entry(a, values) for a in expr.args), ref.zeros(2))
    if expr.is_Mul:
        out = ref.eye(2)
        for arg in expr.args:
            out = out * block_entry(arg, values)
        return out
    if expr.is_Pow:
        base, exponent = expr.args
        assert exponent.is_Integer
        return block_entry(base, values) ** int(exponent)
    raise AssertionError(f"uncertified coefficient: {expr}")


def blocks(matrix, values):
    return ref.BlockMatrix(
        [
            [block_entry(matrix[i, j], values) for j in range(matrix.cols)]
            for i in range(matrix.rows)
        ]
    ).as_explicit()


@pytest.mark.parametrize("case", ADOPTIONS)
def test_old_literal_and_exact_corrected_public_matrix_output(case):
    assert run(sympy_bela, case) == ADOPTIONS[case]["expected"]
    assert ADOPTIONS[case]["expected"] == ADOPTIONS[case]["master"]


@pytest.mark.parametrize("shift", [0, 2, 5])
@pytest.mark.parametrize("case", ADOPTIONS)
def test_complete_finite_block_certificates(case, shift):
    # Invertible, genuinely noncommuting blocks. x and y are central.
    values = {
        "A": ref.Matrix([[2 + shift, 1], [0, 1]]),
        "B": ref.Matrix([[1, 0], [1, 3 + shift]]),
        "C": ref.Matrix([[1, 2], [3, 1 + shift]]),
        "x": (2 + shift) * ref.eye(2),
        "y": (3 - shift) * ref.eye(2),
    }
    assert values["A"] * values["B"] != values["B"] * values["A"]
    source, operation = case.rsplit(").", 1)
    source += ")"
    matrix = eval(source, NS[sympy_bela])
    original = blocks(matrix, values)
    actual = eval(case, NS[sympy_bela])
    if operation.startswith("inv("):
        inverse = blocks(actual, values)
        assert original.det() != 0
        assert original * inverse == ref.eye(original.rows)
        assert inverse * original == ref.eye(original.rows)
    elif operation.startswith("rref("):
        reduced, pivots = actual
        assert pivots == (0, 1)
        assert original.det() != 0
        assert blocks(reduced, values) == ref.eye(original.rows)
    elif operation.startswith("nullspace("):
        assert actual == []
        assert original.det() != 0
    elif operation.startswith("columnspace("):
        basis = ref.Matrix.hstack(*(blocks(v, values) for v in actual))
        assert basis == original  # all original columns, not repeated column 0
        assert basis.det() != 0
    elif operation.startswith(("rowspace(", "echelon_form(")):
        reduced = (
            ref.Matrix.vstack(*(blocks(v, values) for v in actual))
            if isinstance(actual, list)
            else blocks(actual, values)
        )
        # Invertible left row operations preserve the full row space.
        assert original.rank() == reduced.rank()
        assert original.col_join(reduced).rank() == original.rank()
        for i in range(matrix.rows):
            if not isinstance(actual, list):
                assert all(actual[i, j] == 0 for j in range(min(i, matrix.cols)))
    elif operation.startswith("rank_decomposition("):
        left, right = actual
        assert blocks(left, values) * blocks(right, values) == original
        assert original.det() != 0
    else:
        if operation.startswith("gauss_jordan_solve("):
            actual, parameters = actual
            assert parameters.shape == (0, 1)
        else:
            assert operation.startswith("solve(")
        rhs = blocks(eval("Matrix([x,y])", NS[sympy_bela]), values)
        assert original.det() != 0
        assert original * blocks(actual, values) == rhs
