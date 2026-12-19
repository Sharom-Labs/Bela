"""Symbolic array sums reuse scalar arithmetic without losing shape/domain."""

import pytest
from sympy_bela.sympy import KroneckerDelta, MatrixSymbol, Symbol, factorial, summation
from sympy_bela.sympy.tensor.array import ImmutableDenseNDimArray
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArraySum,
    ArraySymbol,
    ArrayTensorProduct,
    ZeroArray,
    _array_tensor_product,
)


@pytest.mark.parametrize("matrix", [False, True])
@pytest.mark.parametrize("kind", ["linear", "quadratic", "geometric", "telescoping"])
def test_symbolic_scalar_coefficient(matrix, kind):
    i = Symbol("i", integer=True)
    n = Symbol("n", integer=True, positive=True)
    a = MatrixSymbol("M", 2, 2) if matrix else ArraySymbol("A", (2, 2))
    coefficient = {
        "linear": i,
        "quadratic": i**2,
        "geometric": 2**i,
        "telescoping": 1 / i - 1 / (i + 1),
    }[kind]
    body = coefficient * a if matrix else ArrayTensorProduct(coefficient, a)
    actual = ArraySum(body, (i, 1, n)).doit()
    weight = summation(coefficient, (i, 1, n))
    expected = weight * a if matrix else _array_tensor_product(weight, a)
    assert actual == expected
    assert actual.shape == (2, 2)
    assert actual.free_symbols == ({a, n} if matrix else {a.name, n})
    concrete = ArraySum(body, (i, 1, 3)).as_explicit()
    assert ImmutableDenseNDimArray(actual.subs(n, 3).as_explicit()) == concrete


def test_multiple_symbolic_rectangular_limits():
    i, j = Symbol("i", integer=True), Symbol("j", integer=True)
    n, m = (
        Symbol("n", positive=True, integer=True),
        Symbol("m", positive=True, integer=True),
    )
    a = ArraySymbol("A", (2,))
    f = ArrayTensorProduct(i * j, a)
    actual = ArraySum(f, (i, 1, n), (j, 1, m)).doit()
    expected = _array_tensor_product(summation(i * j, (i, 1, n), (j, 1, m)), a)
    assert actual == expected
    assert (
        actual.subs({n: 2, m: 3}).as_explicit()
        == ArraySum(f, (i, 1, 2), (j, 1, 3)).as_explicit()
    )


def test_zero_coefficient_retains_array_identity():
    i = Symbol("i", integer=True)
    n = Symbol("n", integer=True, positive=True)
    a = ArraySymbol("A", (2, 3))
    body = ArrayTensorProduct(KroneckerDelta(i, 0), a)
    assert ArraySum(body, (i, 1, n)).doit() == ZeroArray(2, 3)


def test_unconstrained_bounds_do_not_use_karr_reversal():
    i, n = Symbol("i", integer=True), Symbol("n", integer=True)
    a = ArraySymbol("A", (2,))
    for body in [a, ArrayTensorProduct(i, a)]:
        expression = ArraySum(body, (i, 0, n))
        actual = expression.doit()
        assert actual == expression
        assert actual.subs(n, -2).doit() == ZeroArray(2)
        assert actual.subs(n, 2).as_explicit() == expression.subs(n, 2).as_explicit()


def test_dependent_array_or_bounds_remain_scoped():
    i, j = Symbol("i", integer=True), Symbol("j", integer=True)
    n = Symbol("n", integer=True, positive=True)
    a = ArraySymbol("A", (2,))
    # A dimension depending on the index is not a scalar coefficient.
    changing = ArraySymbol("B", (i,))
    for expression in [
        ArraySum(changing, (i, 1, n)),
        ArraySum(ArrayTensorProduct(i, a), (i, 0, j), (j, 0, n)),
    ]:
        assert expression.doit() == expression
        assert i not in expression.free_symbols


def test_unresolved_scalar_sum_stays_array_sum():
    i = Symbol("i", integer=True)
    n = Symbol("n", integer=True, positive=True)
    a = ArraySymbol("A", (2,))
    expression = ArraySum(ArrayTensorProduct(factorial(i), a), (i, 1, n))
    assert expression.doit() == expression


@pytest.mark.parametrize(
    "bound", [Symbol("r", positive=True), Symbol("q", positive=True, integer=False)]
)
def test_noninteger_bound_is_not_a_scalar_polynomial_extension(bound):
    i = Symbol("i", integer=True)
    a = ArraySymbol("A", (2,))
    expression = ArraySum(ArrayTensorProduct(i, a), (i, 1, bound))
    assert expression.doit() == expression
