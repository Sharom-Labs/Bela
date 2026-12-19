"""Array expressions (``sympy.tensor.array.expressions``) against SymPy:
construction and canonical forms, shapes, the conversions to and from
matrix and indexed expressions, and derivatives."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from support.comparison.array_expr_compare import run

CASES = [
    # construction, shapes, elements
    "AS",
    "AS.shape",
    "AS[0, 1]",
    "AS[i, j]",
    "AS[0]",
    "CS[3, 0]",
    "CS[-1, 0]",
    "CS.as_explicit()",
    "ZeroArray(2, 3)",
    "ZeroArray()",
    "OneArray(2).as_explicit()",
    "OneArray(k, 2)[1, 1]",
    "ArrayElement('x', (1, 2))",
    "AS[0, 1].diff(AS[i, j])",
    "AS[0, 1].diff(BS[i, j])",
    "AS[0, 1]*BS[1, 1]",
    "2*AS",
    "AS.free_symbols",
    "AS.subs(k, 3)",
    "ArrayTensorProduct(AS, BS).shape",
    "ArrayTensorProduct(AS, BS).subranks",
    "ArrayContraction(ArrayTensorProduct(AS, BS), (1, 2)).shape",
    "ArrayDiagonal(ArrayTensorProduct(AS, BS), (1, 2)).shape",
    "PermuteDims(ArrayTensorProduct(AS, CS), [2, 1, 3, 0]).shape",
    "PermuteDims(AS, index_order_old='ij', index_order_new='ji')",
    "Reshape(CS, (6,))",
    "Reshape(CS, (6,)).as_explicit()",
    "Reshape(CS, (4,))",
    "ArrayElementwiseApplyFunc(sin, AS)",
    "ArrayElementwiseApplyFunc(sin, AS).shape",
    "ArrayAdd(AS, CS)",
    "ArrayAdd(AS, VS)",
    "ArrayDiagonal(AS, (0,))",
    "ArrayDiagonal(AS, (0, 0))",
    "ArrayContraction(ArrayTensorProduct(AS, CS), (1, 2))",
    "PermuteDims(AS, [1, 0, 2])",
    # canonical forms
    "_array_tensor_product(AS, _array_tensor_product(BS, AS))",
    "_array_tensor_product(_permute_dims(AS, [1, 0]), BS)",
    "_array_tensor_product(_array_contraction(AS, (0, 1)), BS)",
    "_array_tensor_product(_array_diagonal(AS, (0, 1)), BS)",
    "_array_tensor_product(AS, ZeroArray(k))",
    "_array_contraction(_array_tensor_product(M, N), (1, 2))",
    "_array_contraction(_array_contraction(_array_tensor_product(M, N, P), (1, 2)), (0, 1))",
    "_array_contraction(_permute_dims(_array_tensor_product(M, N), [0, 2, 1, 3]), (2, 3))",
    "_array_contraction(_array_add(_array_tensor_product(M, N), _array_tensor_product(N, M)), (1, 2))",
    "_array_contraction(_array_diagonal(_array_tensor_product(M, N, P), (1, 3, 4)), (0, 3))",
    "_array_contraction(_array_tensor_product(AS, BS, M), (0, 1), (2, 3))",
    "_array_contraction(_array_tensor_product(a, b), (0, 2), (1,), (3,))",
    "_array_diagonal(_array_diagonal(_array_tensor_product(M, N), (1, 2)), (0, 1))",
    "_array_diagonal(_permute_dims(_array_tensor_product(M, N, P), [0, 5, 2, 4, 1, 3]), (1, 2))",
    "_array_diagonal(_array_tensor_product(M, N), (1, 2), (3,), allow_trivial_diags=True)",
    "_permute_dims(_permute_dims(_array_tensor_product(M, N, P), [5, 4, 3, 2, 1, 0]), [1, 0, 3, 2, 5, 4])",
    "_permute_dims(_array_contraction(_array_tensor_product(M, N, P), (1, 2)), [3, 2, 1, 0])",
    "_permute_dims(ZeroArray(k, m), [1, 0])",
    "_array_add(AS, ZeroArray(k, k), BS)",
    "_array_add(ZeroArray(k, k), ZeroMatrix(k, k))",
    "nest_permutation(_permute_dims(_array_tensor_product(M, N), [1, 0, 3, 2]))",
    "ArrayContraction(ArrayContraction(ArrayTensorProduct(M, N, P), (0, 1)), (0, 1)).doit()",
    "PermuteDims(PermuteDims(M, [1, 0]), [1, 0]).doit()",
    "ArrayDiagonal(PermuteDims(M, [1, 0]), (0, 1)).doit()",
    "ArrayAdd(ArrayAdd(M, N), P).doit()",
    "ArrayContraction(ArrayTensorProduct(M, N), (1, 2))._get_contraction_tuples()",
    "ArrayContraction(ArrayTensorProduct(M, N, P), (0, 3), (4, 5)).free_indices_to_position",
    "convert_matrix_to_array(C*D*A*B).sort_args_by_name()",
    "convert_matrix_to_array(A*B*C*D)._get_contraction_links()",
    "_array_contraction(_array_tensor_product(A, a, b, b.T, (A*x*b).applyfunc(cos)), (1, 2, 8), (5, 6, 9)).split_multiple_contractions()",
    # explicit operations hand symbolic arrays to the expressions
    "tensorproduct(M, N)",
    "tensorproduct(AS, Array([1, 2]))",
    "tensorcontraction(M, (0, 1))",
    "tensordiagonal(tensorproduct(M, N), (0, 1))",
    "permutedims(M, [1, 0])",
    "permutedims(AS, index_order_old='ij', index_order_new='ji')",
    "ArrayTensorProduct(Array([[1, 2], [3, 4]]), Array([5, 6])).as_explicit()",
    "ArrayContraction(Array([[1, 2], [3, 4]]), (0, 1)).as_explicit()",
    "PermuteDims(Array([[1, 2], [3, 4]]), [1, 0]).as_explicit()",
    # matrices to arrays and back
    "convert_matrix_to_array(A*B)",
    "convert_matrix_to_array(A.T*B + 2*C)",
    "convert_matrix_to_array(Trace(A*B))",
    "convert_matrix_to_array(HadamardProduct(A, B))",
    "convert_matrix_to_array(HadamardPower(A, 3))",
    "convert_matrix_to_array(HadamardPower(A, k))",
    "convert_matrix_to_array(A**3)",
    "convert_matrix_to_array(A**k)",
    "convert_matrix_to_array(KroneckerProduct(A, B))",
    "convert_matrix_to_array(Inverse(A)*B)",
    "convert_matrix_to_array(Trace(A)*B)",
    "convert_array_to_matrix(convert_matrix_to_array(A*B*C))",
    "convert_array_to_matrix(convert_matrix_to_array(A.T*B + 2*C))",
    "convert_array_to_matrix(convert_matrix_to_array(Trace(A*B*C)))",
    "convert_array_to_matrix(convert_matrix_to_array(Q*HadamardProduct(M, N.T)*P))",
    "convert_array_to_matrix(convert_matrix_to_array(a.T*A*b))",
    "convert_array_to_matrix(_array_tensor_product(a, b))",
    "convert_array_to_matrix(_array_contraction(_array_tensor_product(A, B, C, D), (1, 2), (5, 6)))",
    "convert_array_to_matrix(_permute_dims(_array_tensor_product(A, B), [1, 0, 3, 2]))",
    "convert_array_to_matrix(_array_diagonal(_array_tensor_product(a, A), (0, 2)))",
    "convert_array_to_matrix(_array_contraction(_array_tensor_product(I_, A), (1, 2)))",
    "convert_array_to_matrix(ZeroArray(k, k))",
    "identify_removable_identity_matrices(_array_contraction(_array_tensor_product(A, I_, B), (1, 2), (3, 4)))",
    # indexed expressions
    "convert_indexed_to_array(Sum(M[i, j]*N[j, k], (j, 0, k - 1)))",
    "convert_indexed_to_array(Sum(M[i, j]*N[j, l], (j, 0, k - 1)), first_indices=[l])",
    "convert_indexed_to_array(M[i, i])",
    "convert_indexed_to_array(M[i, j] + N[j, i])",
    "convert_indexed_to_array(KroneckerDelta(i, j)*M[i, l])",
    "convert_indexed_to_array(Sum(IB[i]*IB[i], (i, 0, 3)))",
    "convert_indexed_to_array(AS[i, j]*BS[j, l])",
    "convert_indexed_to_array(sin(M[i, j]))",
    "convert_indexed_to_array(M[i, j]**2)",
    "convert_indexed_to_array((a.T*b)[0, 0])",
    "convert_array_to_indexed(_array_contraction(_array_tensor_product(AS, BS), (1, 2)), [i, j])",
    "convert_array_to_indexed(_array_diagonal(_array_tensor_product(AS, BS), (1, 2)), [i, j, l])",
    "convert_array_to_indexed(_permute_dims(AS, [1, 0]), [i, j])",
    "convert_array_to_indexed(_array_add(AS, BS), [i, j])",
    "convert_array_to_indexed(Reshape(CS, (6,)), [i])",
    # derivatives
    "array_derive(AS, AS)",
    "array_derive(AS, BS)",
    "array_derive(X, X)",
    "array_derive(X.T, X)",
    "array_derive(A*X, X)",
    "array_derive(Inverse(X), X)",
    "array_derive(X.applyfunc(sin), X)",
    "array_derive(ArrayElementwiseApplyFunc(sin, AS), AS)",
    "array_derive(Reshape(AS, (k**2,)), AS)",
    "matrix_derive(a.T*X*b, X)",
    "X.diff(X)",
    "X.diff(A)",
    "x.diff(x)",
    "(x.T*a).diff(x)",
    "(a.T*X*b).diff(X)",
    "Trace(X).diff(X)",
    "Trace(A*X*B).diff(X)",
    "Trace(X**2).diff(X)",
    "Trace(X.T*X).diff(X)",
    "Trace(A)**2",
    "(Trace(A)**2).diff(A)",
    "(Trace(A)*A).diff(A)",
    "(x.T*x)**S.Half",
    "((x.T*x)**S.Half).diff(x)",
    "(a.T*Inverse(X)*b).diff(X)",
    "Trace(Inverse(X + A)).diff(X)",
    "hadamard_product(a, x, b).diff(x)",
    "(a.T*X.applyfunc(sin)*b).diff(X)",
    "x.applyfunc(sin).diff(k)",
    "HadamardProduct(x, y).diff(k)",
    "hadamard_power(x, k).diff(k)",
    "Trace(k**2*X).diff(k)",
    "Trace(A).diff(A[m, n])",
    "(X*b + c).T*D*(X*b + c)",
    "str(((X*b + c).T*D*(X*b + c))[0, 0])",
    # printing
    "latex(AS)",
    "latex(AS[0, 1])",
    "latex(ArrayContraction(ArrayTensorProduct(AS, M), (0, 1)))",
    "pretty(PermuteDims(M, [1, 0]))",
    # sympy.tensor.functions
    "TensorProduct(3, 4)",
    "TensorProduct(A, B)",
    "TensorProduct(TensorProduct(A, B), C)",
    "TensorProduct(2, A, Array([1, 2]))",
    "TensorProduct(Matrix.eye(2), Array([[0, -1], [1, 0]]))",
    "TensorProduct(Array([1, 2]), Array([i, j]), evaluate=False).shape",
    "TensorProduct(A, B)[i, j, k, l]",
    "TensorProduct(A, B).rank()",
    "latex(TensorProduct(A, B))",
    "pretty(TensorProduct(A, B))",
    "shape(Array([1, 2]))",
    "shape(Integral(Matrix([1, 2]), k))",
    "shape(Integral(k, k))",
]


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    if src == "_array_contraction(_array_tensor_product(a, b), (0, 2), (1,), (3,))":
        # #30132: all contracted axes disappear, including size-one axes.
        legacy = "ArrayContraction(ArrayTensorProduct(a, b), (0, 2))"
        adopted = "ArrayContraction(ArrayTensorProduct(a, b), (0, 2), (1,), (3,))"
        assert run(sympy, src) == run(sympy, legacy)
        assert run(sympy_bela, src) == run(sympy, adopted)
        return
    if src == "convert_matrix_to_array(A**k)":
        assert run(sympy, src) == (
            "ArrayElementwiseApplyFunc(Lambda(Tuple(Dummy('b')), "
            "Pow(Dummy('b'), Symbol('k'))), "
            "MatrixSymbol(Str('A'), Symbol('k'), Symbol('k')))"
        )
        # A matrix power is not an entrywise power (finite square-root
        # counterexample and original-base power certificates accompany this).
        assert run(sympy_bela, src) == run(sympy, "A**k")
        return
    if src == (
        "convert_array_to_indexed(_array_diagonal("
        "_array_tensor_product(AS, BS), (1, 2)), [i, j, l])"
    ):
        assert run(sympy, src) == "ERR TypeError"
        assert run(sympy_bela, src) == run(
            sympy, "ArrayElement(AS, (i, l))*ArrayElement(BS, (l, j))"
        )
        return
    # #30132/#25150: reviewed master coefficient forms. Construct the exact
    # expected tree with 1.14's raw constructors, retaining its srepr policy.
    adopted = {
        "convert_matrix_to_array(A.T*B + 2*C)": (
            "ArrayAdd(2*C, ArrayContraction(ArrayTensorProduct(A, B), (0, 2)))"
        ),
        "array_derive(Inverse(X), X)": (
            "ArrayContraction(ArrayTensorProduct(-1, Identity(k), Identity(k), "
            "Inverse(X), Inverse(X)), (1, 5), (3, 6))"
        ),
        "(Trace(A)*A).diff(A)": (
            "ArrayAdd(ArrayTensorProduct(Identity(k), A), "
            "PermuteDims(ArrayTensorProduct(Trace(A), Identity(k), Identity(k)), "
            "Permutation(3)(1, 2)))"
        ),
    }
    assert run(sympy_bela, src) == run(sympy, adopted.get(src, src))


def test_pickle():
    import pickle

    from sympy_bela.sympy import MatrixSymbol, symbols
    from sympy_bela.sympy.tensor.array.expressions import (
        ArrayContraction,
        ArraySymbol,
        ArrayTensorProduct,
        PermuteDims,
    )

    k = symbols("k")
    M = MatrixSymbol("M", k, k)
    A = ArraySymbol("A", (k, k))
    for e in (
        A,
        A[0, 1],
        ArrayContraction(ArrayTensorProduct(M, A), (1, 2)),
        PermuteDims(A, [1, 0]),
    ):
        assert pickle.loads(pickle.dumps(e)) == e


def test_unshaped_vector_square_does_not_emit_malformed_contraction():
    # Pinned master emits group (0, 2) for two copies of a one-index base.
    # Reject that regression; retain 1.14's error for inconsistent rank data.
    from sympy_bela.sympy.tensor.array.expressions.from_indexed_to_array import (
        convert_indexed_to_array,
    )

    base = sympy_bela.IndexedBase("IB")
    i = sympy_bela.Symbol("i")
    with pytest.raises(TypeError, match=r"object of type 'NoneType' has no len\(\)"):
        convert_indexed_to_array(sympy_bela.Sum(base[i] ** 2, (i, 0, 3)))


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_explicit_array_operations(package):
    s = import_compat(package)
    ae = importlib.import_module(
        package + ".tensor.array.expressions.array_expressions"
    )
    a = s.ImmutableDenseNDimArray([[1, 2], [3, 4]])
    b = s.ImmutableDenseNDimArray([5, 6])
    product = ae.ArrayTensorProduct(a, b)
    assert product.as_explicit().tolist() == [[[5, 6], [10, 12]], [[15, 18], [20, 24]]]
    assert ae.ArrayContraction(a, (0, 1)).as_explicit() == 5
    assert ae.ArrayDiagonal(a, (0, 1)).as_explicit().tolist() == [1, 4]
    assert ae.Reshape(a, (4,)).as_explicit().tolist() == [1, 2, 3, 4]
    assert ae.ArrayAdd(a, a).as_explicit().tolist() == [[2, 4], [6, 8]]


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_symbolic_constructor_permutation_errors(package):
    s = import_compat(package)
    ae = importlib.import_module(
        package + ".tensor.array.expressions.array_expressions"
    )
    x = ae.ArraySymbol("X", (2, 3))
    assert tuple(ae.PermuteDims(x, [1, 0]).shape) == (3, 2)
    with pytest.raises(ValueError, match="Permutation not defined"):
        ae.PermuteDims(x)
    with pytest.raises(
        ValueError, match="index_order_new cannot be defined with permutation"
    ):
        ae.PermuteDims(x, [1, 0], index_order_new=[0, 1])
    assert s.tensorproduct(s.Array([1, 2]), s.Array([3, 4]))[1, 0] == 6


def _array_expressions(root):
    return importlib.import_module(root + ".tensor.array.expressions.array_expressions")


def test_reshape_doit_signature():
    actual, reference = (
        _array_expressions("sympy_bela").Reshape.doit,
        _array_expressions("sympy").Reshape.doit,
    )
    assert inspect.signature(actual) == inspect.signature(reference)


@pytest.mark.parametrize("kind", ["symbol", "matrix_symbol", "matrix", "array"])
@pytest.mark.parametrize("deep", [False, True])
def test_reshape_doit_values(kind, deep):
    def run(root):
        lib, module = import_compat(root), _array_expressions(root)
        value = {
            "symbol": lambda: module.ArraySymbol("A", (6,)),
            "matrix_symbol": lambda: lib.MatrixSymbol("M", 2, 3),
            "matrix": lambda: lib.Matrix([[1, 2, 3], [4, 5, 6]]),
            "array": lambda: lib.Array([[1, 2, 3], [4, 5, 6]]),
        }[kind]()
        result = module.Reshape(value, (3, 2)).doit(deep=deep)
        return type(result).__name__, str(result)

    assert run("sympy_bela") == run("sympy")


def test_callback_exception_is_not_hidden_by_native_formatting():
    from sympy_bela.sympy.tensor.array.expressions.array_expressions import _ArgE

    error = RuntimeError("hosted callback failed")

    class Element:
        def __str__(self):
            raise error

    value = _ArgE(0)
    value.element = Element()
    with pytest.raises(RuntimeError) as direct:
        str(value)
    assert direct.value is error
