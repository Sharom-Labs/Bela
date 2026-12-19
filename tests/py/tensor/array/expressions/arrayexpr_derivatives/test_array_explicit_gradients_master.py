"""Master #25150/#30132: explicit gradients retain all axes and storage."""

from itertools import product

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy import (
    ImmutableDenseNDimArray,
    ImmutableSparseNDimArray,
    MatrixSymbol,
    symbols,
)
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArraySymbol,
    PermuteDims,
    Reshape,
    ZeroArray,
    _array_contraction,
    _array_tensor_product,
    get_shape,
)
from sympy_bela.sympy.tensor.array.expressions.arrayexpr_derivatives import (
    array_derive,
    matrix_derive,
)

ARRAYS = [
    "ImmutableDenseNDimArray",
    "MutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "MutableSparseNDimArray",
]
MATRICES = [
    "ImmutableDenseMatrix",
    "MutableDenseMatrix",
    "ImmutableSparseMatrix",
    "MutableSparseMatrix",
]


def explicit_case(family, kind):
    x, y = symbols("x y")
    m = MatrixSymbol("M", 2, 2)
    a = ArraySymbol("A", (2, 2))
    variable = {"scalar": x, "matrix": m, "array": a}[kind]
    data = (
        [x**2, x * y]
        if kind == "scalar"
        else [variable[0, 0] ** 2, variable[0, 1] * variable[1, 0]]
    )
    cls = getattr(sympy_bela, family)
    expression = cls([data]) if family in MATRICES else cls(data)
    return expression, variable


def check_entries(expression, variable, gradient):
    shape = get_shape(variable) + get_shape(expression)
    assert gradient.shape == shape
    rank = len(get_shape(variable))
    for indices in product(*(range(int(d)) for d in shape)):
        original = expression[indices[rank:]]
        entry = variable[indices[:rank]] if rank else variable
        assert gradient[indices] == original.diff(entry)


@pytest.mark.parametrize("family", ARRAYS)
@pytest.mark.parametrize("kind", ["scalar", "matrix", "array"])
def test_explicit_array_gradient(family, kind):
    expression, variable = explicit_case(family, kind)
    result = array_derive(expression, variable)
    expected_class = (
        ImmutableSparseNDimArray if "Sparse" in family else ImmutableDenseNDimArray
    )
    assert type(result) is expected_class
    check_entries(expression, variable, result)
    assert result == result.func(*result.args)
    # The materialized result must remain a usable native array, not an
    # opaque expression missing its storage state.
    assert result.as_immutable() == result


@pytest.mark.parametrize("family", MATRICES)
def test_explicit_matrix_gradient(family):
    expression, variable = explicit_case(family, "matrix")
    result = array_derive(expression, variable)
    assert type(result) is ImmutableDenseNDimArray
    check_entries(expression, variable, result)
    assert matrix_derive(expression, variable) == result


@pytest.mark.parametrize("family", ARRAYS + MATRICES)
def test_independent_explicit_gradient_has_complete_shape(family):
    expression, _ = explicit_case(family, "scalar")
    variable = MatrixSymbol("Z", 2, 3)
    result = array_derive(expression, variable)
    assert result == ZeroArray(*(variable.shape + expression.shape))
    explicit = result.as_explicit()
    for indices in product(*(range(int(d)) for d in result.shape)):
        assert explicit[indices] == 0


@pytest.mark.parametrize("kind", ["product", "permutation", "reshape", "contraction"])
def test_nested_explicit_gradient_uses_same_backend(kind):
    m = MatrixSymbol("M", 2, 2)
    b = ArraySymbol("B", (2,))
    literal = ImmutableDenseNDimArray([m[0, 0], m[1, 1] ** 2])
    tensor = _array_tensor_product(literal, b)
    expression = {
        "product": tensor,
        "permutation": PermuteDims(tensor, (1, 0)),
        "reshape": Reshape(tensor, (4,)),
        "contraction": _array_contraction(tensor, (0, 1)),
    }[kind]
    result = array_derive(expression, m)
    assert result.shape == m.shape + get_shape(expression)
    explicit = result.as_explicit()
    original = expression.as_explicit()
    for indices in product(*(range(int(d)) for d in result.shape)):
        value = original[indices[2:]] if get_shape(expression) else original
        assert explicit[indices] == value.diff(m[indices[:2]])


def test_second_explicit_gradient_keeps_materialized_storage():
    expression, variable = explicit_case("ImmutableDenseNDimArray", "matrix")
    first = array_derive(expression, variable)
    second = array_derive(first, variable)
    assert second.shape == variable.shape + first.shape
    check_entries(first, variable, second)


@pytest.mark.parametrize(
    "kind", ["matrix_dense", "matrix_mutable", "array_dense", "transpose", "rankzero"]
)
def test_explicit_gradient_materializes_variable_entries(kind):
    x, y = symbols("x y")
    m = MatrixSymbol("M", 2, 2)
    a = ArraySymbol("A", ())
    variable = {
        "matrix_dense": sympy_bela.ImmutableMatrix([[x, y]]),
        "matrix_mutable": sympy_bela.Matrix([[x, y]]),
        "array_dense": ImmutableDenseNDimArray([x, y]),
        "transpose": m.T,
        "rankzero": a,
    }[kind]
    if kind == "transpose":
        data = [m[0, 0] ** 2, m[0, 1] * m[1, 0]]
    elif kind == "rankzero":
        data = [a[()] ** 2, a[()] + 1]
    else:
        data = [x**2, x * y]
    expression = ImmutableDenseNDimArray(data)
    result = array_derive(expression, variable)
    # Scalar rank-zero ArraySymbol variables are materialized as A[()].
    if kind == "rankzero":
        assert result == ImmutableDenseNDimArray([2 * a[()], 1])
    else:
        check_entries(expression, variable, result)


@pytest.mark.parametrize("kind", ["scalar", "array", "symbolic_matrix"])
def test_matrix_input_preserves_master_unsupported_variable_error(kind):
    x = symbols("x")
    n = symbols("n", positive=True, integer=True)
    a = ArraySymbol("A", (2, 2))
    m = MatrixSymbol("M", n, n)
    expression, variable = {
        "scalar": (sympy_bela.ImmutableMatrix([[x**2]]), x),
        "array": (sympy_bela.ImmutableMatrix([[a[0, 0] ** 2]]), a),
        "symbolic_matrix": (sympy_bela.ImmutableMatrix([[m[0, 0] ** 2]]), m),
    }[kind]
    with pytest.raises(NotImplementedError, match="^could not determine derivative$"):
        array_derive(expression, variable)


@pytest.mark.parametrize(
    "mode", ["variable_error", "variable_false", "derivative_error"]
)
def test_explicit_gradient_forwards_scalar_protocol_errors(mode):
    x = symbols("x")

    class BrokenVariable(sympy_bela.Expr):
        @property
        def _diff_wrt(self):
            if mode == "variable_error":
                raise RuntimeError("explicit variable protocol marker")
            return False

    class BrokenExpression(sympy_bela.Expr):
        def _eval_derivative(self, variable):
            raise RuntimeError("explicit scalar derivative marker")

    if mode.startswith("variable"):
        expression = ImmutableDenseNDimArray([x])
        variable = ImmutableDenseNDimArray([BrokenVariable(x)])
        error = RuntimeError if mode == "variable_error" else ValueError
        message = (
            "explicit variable protocol marker"
            if mode == "variable_error"
            else "cannot derive by this array"
        )
    else:
        expression = ImmutableDenseNDimArray([BrokenExpression(x)])
        variable = ImmutableDenseNDimArray([x])
        error, message = RuntimeError, "explicit scalar derivative marker"
    with pytest.raises(error, match=f"^{message}$"):
        array_derive(expression, variable)


def test_sparse_variable_values_do_not_copy_upstream_key_iteration_error():
    # The existing native standalone kernel already accepts fully populated
    # sparse variables. Master's dense conversion wrongly reads their keys.
    x, y = symbols("x y")
    expression = ImmutableSparseNDimArray([x**2, y**2])
    variables = ImmutableSparseNDimArray([x, y])
    result = array_derive(expression, variables)
    assert result == ImmutableSparseNDimArray([[2 * x, 0], [0, 2 * y]])
    check_entries(expression, variables, result)


@pytest.mark.parametrize("family", ARRAYS)
def test_rankzero_explicit_gradient_keeps_literal_type(family):
    x = symbols("x")
    expression = getattr(sympy_bela, family)(x**2)
    result = array_derive(expression, x)
    expected_class = (
        ImmutableSparseNDimArray if "Sparse" in family else ImmutableDenseNDimArray
    )
    assert type(result) is expected_class
    assert result.shape == ()
    assert result[()] == 2 * x
    assert result == result.func(*result.args)


@pytest.mark.parametrize("family", ARRAYS)
def test_empty_explicit_gradient_keeps_zero_axes(family):
    expression = getattr(sympy_bela, family)([], (0, 3))
    variable = MatrixSymbol("M", 2, 2)
    result = array_derive(expression, variable)
    assert result == ZeroArray(2, 2, 0, 3)
    assert result.as_explicit().shape == (2, 2, 0, 3)


@pytest.mark.parametrize("kind", ["array_symbol", "array_literal"])
def test_higher_rank_variable_axes_precede_higher_rank_output(kind):
    x, y = symbols("x y")
    variable = (
        ArraySymbol("A", (2, 1, 1))
        if kind == "array_symbol"
        else ImmutableDenseNDimArray([x, y], (2, 1, 1))
    )
    first, second = variable[0, 0, 0], variable[1, 0, 0]
    expression = ImmutableDenseNDimArray([first**2, first * second], (1, 1, 2))
    result = array_derive(expression, variable)
    assert result.shape == (2, 1, 1, 1, 1, 2)
    check_entries(expression, variable, result)


@pytest.mark.parametrize("kind", ["scalar", "matrix"])
def test_huge_sparse_gradient_does_not_materialize_zero_entries(kind):
    x = symbols("x")
    m = MatrixSymbol("M", 2, 2)
    n = 10**12
    entry, variable = (x, x) if kind == "scalar" else (m[1, 0], m)
    expression = ImmutableSparseNDimArray({n - 1: entry**2}, (n,))
    result = array_derive(expression, variable)
    assert type(result) is ImmutableSparseNDimArray
    if kind == "scalar":
        assert result.shape == (n,)
        assert result[n - 1] == 2 * x
        assert result._sparse_array == {n - 1: 2 * x}
    else:
        assert result.shape == (2, 2, n)
        assert result[1, 0, n - 1] == 2 * entry
        assert result[0, 0, n - 1] == 0
        assert result._sparse_array == {3 * n - 1: 2 * entry}


def test_explicit_gradient_rejects_invalid_variable_array():
    x = symbols("x")
    with pytest.raises(ValueError, match="^cannot derive by this array$"):
        array_derive(ImmutableDenseNDimArray([x**2]), ImmutableDenseNDimArray([x, 0]))
