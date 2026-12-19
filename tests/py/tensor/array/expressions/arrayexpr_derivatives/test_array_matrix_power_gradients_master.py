"""#30132 matrix powers: bound sums, negative powers, and exponent domains."""

import pytest
from sympy_bela.sympy import MatPow, MatrixSymbol, Rational, Symbol, cancel, diff
from sympy_bela.sympy.tensor.array.expressions.array_expressions import ArraySum, ZeroArray
from sympy_bela.sympy.tensor.array.expressions.arrayexpr_derivatives import array_derive


@pytest.mark.parametrize("exponent", [0, 1, 2, 3, -1, -2])
def test_integer_matrix_power_gradient_entries(exponent):
    m = MatrixSymbol("M", 2, 2)
    expression = MatPow(m, exponent)
    result = array_derive(expression, m)
    assert result.shape == (2, 2, 2, 2)
    explicit = result.as_explicit()
    matrix = expression.as_explicit()
    for a in range(2):
        for b in range(2):
            for i in range(2):
                for j in range(2):
                    assert (
                        cancel(explicit[a, b, i, j] - diff(matrix[i, j], m[a, b])) == 0
                    )
    if exponent > 0:
        assert isinstance(result, ArraySum)
        assert result.free_symbols == {m}
        assert len(result.bound_symbols) == 1
        assert result.bound_symbols[0] not in result.free_symbols
    if exponent == 0:
        assert result == ZeroArray(2, 2, 2, 2)


def test_symbolic_positive_integer_power_scope():
    m = MatrixSymbol("M", 2, 2)
    n = Symbol("n", positive=True, integer=True)
    result = array_derive(MatPow(m, n), m)
    assert isinstance(result, ArraySum)
    assert result.free_symbols == {m, n}
    assert result.shape == (2, 2, 2, 2)
    assert (
        result.subs(n, 2).as_explicit() == array_derive(MatPow(m, 2), m).as_explicit()
    )


def test_scalar_entry_power_gradient():
    # Master incorrectly rejects scalar zero dexponent. Keep the valid
    # Frechet formula for rank-zero differentiation variables.
    m = MatrixSymbol("M", 2, 2)
    result = array_derive(MatPow(m, 2), m[0, 1])
    assert result.shape == (2, 2)
    matrix = MatPow(m, 2).as_explicit()
    actual = result.as_explicit()
    for i in range(2):
        for j in range(2):
            assert actual[i, j] == diff(matrix[i, j], m[0, 1])


def test_symbolic_negative_integer_power():
    # Master rejects the unevaluated sum-of-zeros exponent derivative.
    # Recognize it as zero, and rewrite the power through the inverse.
    m = MatrixSymbol("M", 2, 2)
    n = Symbol("n", positive=True, integer=True)
    result = array_derive(MatPow(m, -n), m)
    assert result.shape == (2, 2, 2, 2)
    assert (
        result.subs(n, 1).as_explicit() == array_derive(MatPow(m, -1), m).as_explicit()
    )


@pytest.mark.parametrize(
    "exponent", [Rational(1, 2), Symbol("n"), Symbol("k", integer=True)]
)
def test_unsupported_matrix_exponent_is_not_a_finite_sum(exponent):
    m = MatrixSymbol("M", 2, 2)
    with pytest.raises(NotImplementedError):
        array_derive(MatPow(m, exponent), m)
    # Independence is still a valid shaped zero.
    x = MatrixSymbol("X", 3, 1)
    assert array_derive(MatPow(m, exponent), x) == ZeroArray(3, 1, 2, 2)


def test_dependent_exponent_rejected():
    m = MatrixSymbol("M", 2, 2)
    with pytest.raises(NotImplementedError):
        array_derive(MatPow(m, m[0, 0]), m)
