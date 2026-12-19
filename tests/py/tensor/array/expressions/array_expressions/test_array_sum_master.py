"""Native ArraySum foundation for master's #30132 matrix-power gradients."""

import pytest
from sympy_bela.sympy import MatrixSymbol, Symbol, symbols
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArraySum,
    ArraySymbol,
    ArrayTensorProduct,
    ZeroArray,
    _array_tensor_product,
)


def test_array_sum_native_scope_and_rebuild():
    i, n, x = symbols("i n x", integer=True)
    a = ArraySymbol("A", (2, 2))
    f = ArrayTensorProduct(i + x, a)
    e = ArraySum(f, (i, 0, n))
    assert e.shape == (2, 2)
    assert e.is_zero is False
    assert e.free_symbols == {a.name, x, n}
    assert e.function == f
    assert e.bound_symbols == [i]
    assert e.func(*e.args) == e
    assert e.subs(i, 7) == e
    assert e.subs(x, 2).function == ArrayTensorProduct(i + 2, a)
    assert e.subs(n, 2).limits == ((i, 0, 2),)
    assert e.subs(n, 2).doit() == _array_tensor_product(3 * x + 3, a)


@pytest.mark.parametrize("matrix", [False, True])
@pytest.mark.parametrize("lo,hi", [(0, 2), (2, 2), (2, 1), (2, -2)])
def test_array_sum_finite_values_and_explicit_type(matrix, lo, hi):
    from sympy_bela.sympy.tensor.array import ImmutableDenseNDimArray

    i = Symbol("i", integer=True)
    a = MatrixSymbol("M", 2, 2) if matrix else ArraySymbol("A", (2, 2))
    e = ArraySum(a, (i, lo, hi))
    count = max(0, hi - lo + 1)
    if count == 0:
        assert e.doit() == ZeroArray(2, 2)
    else:
        expected = count * a if matrix else _array_tensor_product(count, a)
        assert e.doit() == expected
    result = e.as_explicit()
    assert type(result) is ImmutableDenseNDimArray
    assert result.shape == (2, 2)
    assert result[0, 1] == count * a[0, 1]


def test_array_sum_multiple_limits_and_wide_integers():
    i, j = symbols("i j", integer=True)
    a = ArraySymbol("A", (1,))
    e = ArraySum(ArrayTensorProduct(i + j, a), (i, 1, 2), (j, 3, 4))
    assert e.doit() == _array_tensor_product(20, a)
    assert e.as_explicit()[0] == 20 * a[0]
    huge = 2**100
    e = ArraySum(ArrayTensorProduct(i, a), (i, huge, huge + 1))
    assert e.doit() == _array_tensor_product(2 * huge + 1, a)
    assert e.as_explicit()[0] == (2 * huge + 1) * a[0]


def test_array_sum_explicit_validation_order():
    i, n = symbols("i n", integer=True)
    a = ArraySymbol("A", (n, 2))
    with pytest.raises(
        ValueError,
        match="^cannot express explicit form of array sum with symbolic limits$",
    ):
        ArraySum(a, (i, 0, n)).as_explicit()
    with pytest.raises(
        ValueError, match="^cannot express explicit array with symbolic shape$"
    ):
        ArraySum(a, (i, 0, 10**20)).as_explicit()
    with pytest.raises(
        ValueError, match="^cannot express explicit array with symbolic shape$"
    ):
        ArraySum(a, (i, 2, 1)).as_explicit()


def test_array_sum_symbolic_preserves_shape():
    i, n = symbols("i n", integer=True, positive=True)
    a = ArraySymbol("A", (2, 3))
    # Master's scalar fallback loses shape; do not copy that regression.
    result = ArraySum(a, (i, 0, n)).doit()
    assert result == _array_tensor_product(n + 1, a)
    assert result.shape == (2, 3)
    m = MatrixSymbol("M", 2, 2)
    assert ArraySum(m, (i, 0, n)).doit() == (n + 1) * m


def test_array_sum_tensor_lifting_avoids_capture():
    i, n = symbols("i n", integer=True)
    a = ArraySymbol("A", (2,))
    inner = ArraySum(ArrayTensorProduct(i, a), (i, 0, n))
    result = _array_tensor_product(inner, i)
    assert isinstance(result, ArraySum)
    assert result.bound_symbols[0] != i
    assert result.free_symbols == {a.name, i, n}
    assert result.subs(n, 2).as_explicit()[0] == 3 * i * a[0]


def test_array_sum_tensor_lifting_keeps_nested_bound_scope():
    # Master alpha-renames the declarations/body but not dependent bounds,
    # leaking j out of the original nested sum. Only enclosing binders are
    # in scope in bounds; a self-referential lower bound stays free.
    i, j, n = symbols("i j n", integer=True)
    a = ArraySymbol("A", (2,))
    b = ArraySymbol("B", (3,))
    inner = ArraySum(ArrayTensorProduct(i + j, a), (i, 0, j), (j, 0, n))
    lifted = _array_tensor_product(inner, b)
    assert lifted.free_symbols == {a.name, b.name, n}
    assert lifted.limits[0][2] == lifted.limits[1][0]
    self_bound = _array_tensor_product(ArraySum(a, (i, i, n)), b)
    assert self_bound.limits[0][1] == i
    assert i in self_bound.free_symbols


@pytest.mark.parametrize("sparse", [False, True])
def test_array_sum_literal_array_representation(sparse):
    from sympy_bela.sympy.tensor.array import (
        ImmutableDenseNDimArray,
        ImmutableSparseNDimArray,
    )

    cls = ImmutableSparseNDimArray if sparse else ImmutableDenseNDimArray
    a = cls([1, 0, 2, 0], (2, 2))
    i = Symbol("i")
    result = ArraySum(a, (i, 0, 2)).as_explicit()
    assert type(result) is cls
    assert result == cls([3, 0, 6, 0], (2, 2))


@pytest.mark.parametrize("reverse", [False, True])
def test_array_sum_empty_axis_precedes_huge_iteration(reverse):
    i, j = symbols("i j", integer=True)
    a = ArraySymbol("A", (2,))
    limits = [(i, 0, 10**30), (j, 1, 0)]
    if reverse:
        limits.reverse()
    e = ArraySum(a, *limits)
    assert e.doit() == ZeroArray(2)
    assert list(e.as_explicit()) == [0, 0]


def test_array_sum_as_dummy_preserves_free_bounds():
    i, n = symbols("i n", integer=True)
    a = ArraySymbol("A", (2,))
    original = ArraySum(ArrayTensorProduct(i, a), (i, i, n))
    renamed = original.as_dummy()
    assert type(renamed) is ArraySum
    assert renamed.bound_symbols[0] != i
    assert renamed.limits[0][1] == i
    assert renamed.free_symbols == original.free_symbols
    assert renamed.shape == original.shape


def test_array_sum_repeated_variable_uses_inner_binding():
    # Master's dict(zip(variables, values)) overwrites the inner value with
    # the outer one and returns 14*A. Lexical scope instead gives
    # (1+2) * (4-3+1) * A = 6*A.
    i = Symbol("i", integer=True)
    a = ArraySymbol("A", (2,))
    e = ArraySum(ArraySum(ArrayTensorProduct(i, a), (i, 1, 2)), (i, 3, 4))
    assert e.doit() == _array_tensor_product(6, a)
    assert e.as_explicit()[0] == 6 * a[0]


@pytest.mark.parametrize("sparse", [False, True])
def test_finite_matrix_literal_sum_keeps_matrix_family(sparse):
    from sympy_bela.sympy import ImmutableMatrix, ImmutableSparseMatrix

    i = Symbol("i", integer=True)
    matrix_type = ImmutableSparseMatrix if sparse else ImmutableMatrix
    literal = matrix_type([[i, 0], [0, i**2]])
    result = ArraySum(literal, (i, 1, 3)).doit()
    assert type(result) is matrix_type
    assert result == matrix_type([[6, 0], [0, 14]])
