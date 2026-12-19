"""Independent scalar, directional, and original-axis certificates."""

from itertools import product

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.matrices.expressions.matexpr import MatrixElement
from sympy_bela.sympy.matrices.expressions.special import MatrixUnit
from sympy_bela.sympy.tensor.array.array_derivatives import ArrayDerivative
from sympy_bela.sympy.tensor.array.expressions import (
    ArrayContraction,
    ArrayDiagonal,
    ArrayElementwiseApplyFunc,
    ArrayTensorProduct,
    ZeroArray,
    convert_array_to_indexed,
    convert_array_to_matrix,
    convert_matrix_to_array,
)
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArrayElement,
    _array_add,
)
from sympy_bela.sympy.tensor.array.expressions.arrayexpr_derivatives import array_derive
from sympy_bela.sympy.tensor.array.expressions.from_array_to_matrix import (
    _remove_trivial_dims,
)


def dot(a, b):
    return sum(x * y for x, y in zip(a, b, strict=True))


@pytest.mark.parametrize("m,n", [(2, 3), (3, 2), (1, 3), (3, 1), (1, 1)])
def test_norm_gradient_by_independent_scalar_directional_derivative(m, n):
    rows, cols = s.symbols("rows cols", integer=True, positive=True)
    a, x, d = [s.MatrixSymbol(name, rows, 1) for name in ("a", "x", "d")]
    b, y, c = [s.MatrixSymbol(name, cols, 1) for name in ("b", "y", "c")]
    X = s.MatrixSymbol("X", rows, cols)
    f = d.T * x * (a.T * X * b) ** s.Rational(1, 2) * y.T * c
    gradient = f.diff(X)
    expected = (
        s.Rational(1, 2)
        * a
        * x.T
        * d
        * y.T
        * c
        * (b.T * X.T * a) ** s.Rational(-1, 2)
        * b.T
    )
    # With distinct rectangular dimensions both engines may retain Reshape;
    # certify its actual entries rather than imposing the square-test form.
    assert gradient.shape == (rows, cols)
    av, bv = list(range(1, m + 1)), list(range(2, n + 2))
    xv, dv = list(range(3, m + 3)), list(range(4, m + 4))
    yv, cv = list(range(5, n + 5)), list(range(6, n + 6))
    values = [[2 + 7 * i + j for j in range(n)] for i in range(m)]
    H = [[(-1) ** (i + j) * (1 + 3 * i + j) for j in range(n)] for i in range(m)]
    substitution = dict(
        zip((a, b, x, d, y, c), map(s.Matrix, (av, bv, xv, dv, yv, cv)), strict=True)
    )
    substitution.update({X: s.Matrix(values), rows: m, cols: n})
    explicit = gradient.subs(substitution).as_explicit().doit()
    alternate = expected.subs(substitution).as_explicit().doit()
    old_form = (
        s.Rational(1, 2)
        * a
        * (a.T * X * b) ** s.Rational(-1, 2)
        * x.T
        * d
        * y.T
        * c
        * b.T
    )
    old_explicit = old_form.subs(substitution).as_explicit().doit()
    t = s.Dummy("direction", real=True)
    q = sum(
        av[i] * (values[i][j] + t * H[i][j]) * bv[j]
        for i, j in product(range(m), range(n))
    )
    scalar = dot(dv, xv) * s.sqrt(q) * dot(yv, cv)
    directional = s.diff(scalar, t).subs(t, 0)
    paired = sum(explicit[i, j] * H[i][j] for i, j in product(range(m), range(n)))
    assert s.simplify(paired - directional) == 0
    q0 = q.subs(t, 0)
    for i, j in product(range(m), range(n)):
        entry = dot(dv, xv) * dot(yv, cv) * av[i] * bv[j] / (2 * s.sqrt(q0))
        assert s.simplify(explicit[i, j] - entry) == 0
        assert s.simplify(alternate[i, j] - entry) == 0
        assert s.simplify(old_explicit[i, j] - entry) == 0
    substitution[d] = s.zeros(m, 1)
    zero = gradient.subs(substitution).as_explicit().doit()
    assert all(zero[i, j] == 0 for i, j in product(range(m), range(n)))
    assert not gradient.atoms(s.Dummy)
    assert f.free_symbols <= gradient.free_symbols <= f.free_symbols | {rows, cols}


@pytest.mark.parametrize("p,q,r", [(2, 3, 4), (3, 2, 1), (1, 4, 2)])
def test_rectangular_diagonal_every_entry_uses_original_inner_axes(p, q, r):
    A, B = s.MatrixSymbol("P", p, q), s.MatrixSymbol("Q", q, r)
    expression = ArrayDiagonal(ArrayTensorProduct(A, B), (1, 2))
    i, j, k = s.symbols("i j k", integer=True)
    indexed = convert_array_to_indexed(expression, (i, j, k))
    assert expression.shape == (p, r, q)
    assert indexed == ArrayElement(A, (i, k)) * ArrayElement(B, (k, j))
    av = [[2 + 5 * x - y for y in range(q)] for x in range(p)]
    bv = [[3 - 2 * x + 7 * y for y in range(r)] for x in range(q)]
    explicit = expression.subs({A: s.Matrix(av), B: s.Matrix(bv)}).as_explicit()
    for row, col, diag in product(range(p), range(r), range(q)):
        assert explicit[row, col, diag] == av[row][diag] * bv[diag][col]
    assert expression._push_indices_up_nonstatic(range(4)) == (0, 2, 2, 1)


@pytest.mark.parametrize("m,n", [(2, 3), (3, 2), (1, 2)])
def test_composite_matrix_power_by_finite_index_sums(m, n):
    A, B = s.MatrixSymbol("P", m, n), s.MatrixSymbol("Q", n, m)
    i, j = s.symbols("i j", integer=True)
    array = convert_matrix_to_array((A * B) ** 2)
    assert array.shape == (m, m)
    assert convert_array_to_matrix(array) == A * B * A * B
    indexed = convert_array_to_indexed(array, (i, j))
    assert indexed.free_symbols == {A, B, i, j}
    av = [[1 + 2 * x - y for y in range(n)] for x in range(m)]
    bv = [[3 - x + 4 * y for y in range(m)] for x in range(n)]
    explicit = array.subs({A: s.Matrix(av), B: s.Matrix(bv)}).as_explicit()
    for row, col in product(range(m), repeat=2):
        actual = explicit[row, col]
        certificate = sum(
            av[row][a] * bv[a][b] * av[b][c] * bv[c][col]
            for a, b, c in product(range(n), range(m), range(n))
        )
        assert actual == certificate


def test_noninteger_matrix_power_is_not_an_entrywise_operation():
    M = s.MatrixSymbol("M", 2, 2)
    exponent = s.Dummy("exponent", real=True)
    for power in (s.Rational(1, 2), s.Rational(-1, 2), -1, exponent):
        expression = M**power
        assert convert_matrix_to_array(expression) == expression
    # An independent principal-square-root witness: entrywise square roots
    # cannot be used for a general matrix, even with positive entries.
    A, root = [[5, 4], [4, 5]], [[2, 1], [1, 2]]
    assert [
        [sum(root[i][k] * root[k][j] for k in range(2)) for j in range(2)]
        for i in range(2)
    ] == A
    assert s.sqrt(5) ** 2 + 2**2 != A[0][0]
    scalar = s.MatrixSymbol("scalar", 1, 1)
    assert isinstance(
        convert_matrix_to_array(scalar ** s.Rational(1, 2)), ArrayElementwiseApplyFunc
    )


@pytest.mark.parametrize("n", [1, 2, 3])
def test_scalar_elementwise_conversion_retains_held_entry_and_value(n):
    x, y = s.MatrixSymbol("x", n, 1), s.MatrixSymbol("y", n, 1)
    inner = x.T * y
    result = convert_array_to_matrix(ArrayElementwiseApplyFunc(s.sin, inner))
    assert result == s.sin(MatrixElement(inner, 0, 0))
    assert result.free_symbols == {x, y}
    assert not result.atoms(s.Dummy)
    xv, yv = list(range(1, n + 1)), list(range(2, n + 2))
    assert result.subs({x: s.Matrix(xv), y: s.Matrix(yv)}).doit() == s.sin(dot(xv, yv))
    assert result.subs({x: s.zeros(n, 1)}).doit() == 0


def test_scalar_trace_addition_roundtrip_does_not_drop_scalar_terms():
    M, N = s.MatrixSymbol("M", 2, 2), s.MatrixSymbol("N", 3, 3)
    k, other = s.Dummy("same", real=True), s.Dummy("same", real=True)
    for scalar in (k, k + other, 2 * k + 7):
        original = s.Trace(M) + s.Trace(N) + scalar
        array = convert_matrix_to_array(original)
        assert convert_array_to_matrix(array) == original
        indexed = convert_array_to_indexed(array, ())
        assert indexed.diff(k) == scalar.diff(k)
        assert indexed.diff(other) == scalar.diff(other)
        assert array.free_symbols == original.free_symbols
        assert not isinstance(array, s.Trace)
    trace = ArrayContraction(M, (0, 1))
    assert convert_array_to_matrix(_array_add(trace, trace, k)) == 2 * s.Trace(M) + k
    assert convert_array_to_matrix(trace + k) == s.Trace(M) + k
    assert convert_array_to_matrix(k + trace) == k + s.Trace(M)
    with pytest.raises(TypeError):
        ArrayTensorProduct(M, N) + k


def test_nested_scalar_function_axes_and_numerical_entries():
    scalar, vector = s.MatrixSymbol("scalar", 1, 1), s.MatrixSymbol("v", 3, 1)
    expression = ArrayDiagonal(
        ArrayTensorProduct(scalar.applyfunc(s.exp), scalar, vector, scalar),
        (0, 2, 6),
        (1, 3, 7),
    )
    result, removed = _remove_trivial_dims(expression)
    assert removed == [2, 3]
    assert result == s.exp(scalar[0, 0]) * vector * scalar**2
    assert (
        tuple(size for axis, size in enumerate(expression.shape) if axis not in removed)
        == result.shape
    )
    actual = (
        result.subs({scalar: s.Matrix([[2]]), vector: s.Matrix([3, 5, 7])})
        .as_explicit()
        .doit()
    )
    assert actual == s.Matrix([12, 20, 28]) * s.exp(2)
    matrix_factor_form = vector * scalar.applyfunc(s.exp) * scalar**2
    alternate = (
        matrix_factor_form.subs({scalar: s.Matrix([[2]]), vector: s.Matrix([3, 5, 7])})
        .as_explicit()
        .doit()
    )
    assert alternate == s.Matrix([12, 20, 28]) * s.exp(2)


def test_matrix_element_derivative_shape_and_symbolic_index_zero_terms():
    X, Y = s.MatrixSymbol("X", 3, 3), s.MatrixSymbol("Y", 3, 3)
    i, j = s.symbols("i j", integer=True)
    assert X[0, 1]._eval_derivative(Y) is None
    assert X[i, j]._eval_derivative(X) == MatrixUnit(3, 3, i, j)
    assert (X + Y).diff(Y[i, j]) == MatrixUnit(3, 3, i, j)
    for row, col in product(range(3), repeat=2):
        result = (X + Y).diff(Y[i, j]).subs({i: row, j: col}).as_explicit()
        assert result == s.Matrix(
            [[int((r, c) == (row, col)) for c in range(3)] for r in range(3)]
        )


@pytest.mark.parametrize("n", [2, 3])
def test_existing_mixed_matrix_inputs_have_every_derivative_coefficient(n):
    M = s.MatrixSymbol("M", n, n)
    for expression, variable, variable_first in (
        (M, M.as_explicit(), True),
        (M.as_explicit(), M, False),
    ):
        blocks = expression.diff(variable)
        assert blocks.shape == (n, n)
        gradient = array_derive(expression, variable)
        assert gradient.shape == (n, n, n, n)
        for i, j, k, l in product(range(n), repeat=4):
            coefficient = blocks[i, j][k, l] if variable_first else blocks[k, l][i, j]
            assert coefficient == int(i == k and j == l)
            assert gradient[i, j, k, l] == coefficient
        assert not blocks.atoms(s.Dummy)
        assert not gradient.atoms(s.Dummy)
        higher = gradient.diff(M)
        assert higher.shape == (n,) * 6
        assert higher == ZeroArray(*((n,) * 6))


def test_mixed_rectangular_matrix_gradients_use_variable_then_expression_axes():
    M = s.MatrixSymbol("M", 2, 3)
    av, bv = [[1, 2], [3, -1], [2, 4]], [[2, -1], [3, 1], [-2, 5]]
    expression = s.Matrix(av) * M * s.Matrix(bv)
    for expr, variable, variable_first in (
        (expression, M.as_explicit(), True),
        (expression.as_explicit(), M, False),
    ):
        blocks = expr.diff(variable)
        assert blocks.shape == ((2, 3) if variable_first else (3, 2))
        gradient = array_derive(expr, variable)
        assert gradient.shape == (2, 3, 3, 2)
        for i, j, k, l in product(range(2), range(3), range(3), range(2)):
            coefficient = blocks[i, j][k, l] if variable_first else blocks[k, l][i, j]
            assert coefficient == av[k][i] * bv[j][l]
            assert gradient[i, j, k, l] == coefficient


@pytest.mark.parametrize("mode", ["error", "false"])
@pytest.mark.parametrize("dependent", [False, True])
@pytest.mark.parametrize("route", ["tensor", "matrix"])
def test_mixed_matrix_gradient_keeps_variable_protocol_errors(mode, dependent, route):
    M = s.MatrixSymbol("M", 2, 2)
    marker = RuntimeError("mixed matrix variable marker")

    class BrokenVariable(s.Expr):
        @property
        def _diff_wrt(self):
            if mode == "error":
                raise marker
            return False

    bad = BrokenVariable(s.Dummy("variable"))
    variables = s.Matrix([[M[0, 0], bad]]) if dependent else s.Matrix([[bad]])
    with pytest.raises(RuntimeError if mode == "error" else ValueError) as caught:
        if route == "tensor":
            array_derive(M, variables)
        else:
            M.diff(variables)
    if mode == "error":
        assert caught.value is marker
    else:
        assert str(caught.value) == "cannot derive by this array"
    assert M.diff(M.as_explicit())[0, 0][0, 0] == 1


def test_array_transport_preserves_matrix_expression_fields_not_their_entries():
    rows, cols = s.symbols("rows cols", positive=True, integer=True)
    M = s.MatrixSymbol("M", rows, cols)
    fields = s.Array([M, M.T])
    assert fields.shape == (2,)
    assert fields[0] is M and fields[1] == M.T
    scalar_field = s.Array(M)
    assert scalar_field.shape == () and scalar_field[()] is M
    explicit = s.Array(s.Matrix([[1, 2], [3, 4]]))
    assert explicit.shape == (2, 2) and explicit[1, 1] == 4


def test_array_matrix_derivative_preserves_original_evaluation_flag_error():
    M = s.MatrixSymbol("M", 2, 2)
    marker = RuntimeError("array derivative evaluation flag marker")

    class BrokenFlag:
        def __bool__(self):
            raise marker

    with pytest.raises(RuntimeError) as caught:
        s.Array([M[0, 0]]).diff(M, evaluate=BrokenFlag())
    assert caught.value is marker


def test_matrix_block_zero_fields_keep_the_original_matrix_shapes():
    M, N = s.MatrixSymbol("M", 2, 3), s.MatrixSymbol("N", 3, 2)
    variable_blocks = M.diff(N.as_explicit())
    assert variable_blocks.shape == N.shape
    for i, j in product(range(3), range(2)):
        assert variable_blocks[i, j] == s.ZeroMatrix(2, 3)
    expression_blocks = M.as_explicit().diff(N)
    assert expression_blocks.shape == M.shape
    for i, j in product(range(2), range(3)):
        assert expression_blocks[i, j] == s.ZeroMatrix(3, 2)
    assert array_derive(M, N.as_explicit()) == ZeroArray(3, 2, 2, 3)


def test_matrix_blocks_preserve_unknown_matrix_dimensions():
    rows, cols = s.symbols("rows cols", positive=True, integer=True)
    M = s.MatrixSymbol("M", rows, cols)
    entry = s.ImmutableMatrix([[M[0, 0]]])
    for expression, variable in ((M, entry), (entry, M)):
        gradient = expression.diff(variable)
        assert gradient.shape == (1, 1)
        assert gradient[0, 0] == MatrixUnit(rows, cols, 0, 0)
        assert gradient[0, 0].shape == (rows, cols)
        assert not gradient.atoms(s.Dummy)


def test_mixed_unknown_matrix_dimensions_remain_honestly_unevaluated():
    rows, cols = s.symbols("rows cols", positive=True, integer=True)
    M = s.MatrixSymbol("M", rows, cols)
    expression = s.Array([M[0, 0]])
    derivative = expression.diff(M)
    assert isinstance(derivative, ArrayDerivative)
    assert derivative.expr == expression
    assert derivative.shape == (rows, cols, 1)
    assert derivative.variable_count[0][0] is M
