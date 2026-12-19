"""Matrix expressions against SymPy's: the same nodes (``srepr``), printed
forms (``str``) and errors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    # construction and shapes
    "A",
    "A.shape",
    "(A*B).shape",
    "MatrixSymbol('X', 2, 3).shape",
    "MatrixSymbol(Symbol('L'), 2, 2)",
    "Identity(n)",
    "ZeroMatrix(n, m)",
    "OneMatrix(2, 3)",
    "OneMatrix(1, 1, evaluate=True)",
    "MatAdd()",
    "MatMul()",
    "MatrixSymbol('A', -1, 2)",
    "MatrixSymbol('A', 2.0, 2)",
    "MatAdd(A, 1)",
    "MatMul(A, C)",
    "MatAdd(A, C)",
    # sums
    "A + B",
    "B + A",
    "MatAdd(B, A)",
    "MatAdd(B, A).doit()",
    "A + A",
    "A - A",
    "2*A - A - A",
    "A + ZeroMatrix(n, n)",
    "A + B - B",
    "x*A + y*A",
    "A + 2*B + 3*A",
    "MatAdd(A, MatAdd(B, D)).doit()",
    "A + Matrix([[1, 2], [3, 4]])",
    "Matrix([[1, 2], [3, 4]]) + A",
    "E + Matrix([[1, 2], [3, 4]]) + Matrix([[1, 0], [0, 1]])",
    # products
    "A*B",
    "B*A",
    "2*A",
    "A*2",
    "x*A*y",
    "-A",
    "-A*B",
    "A*Identity(n)",
    "Identity(n)*A",
    "A*ZeroMatrix(n, n)",
    "0*A",
    "A*0",
    "MatMul(2, A, 3, B)",
    "MatMul(2, A, 3, B).doit()",
    "MatMul(A, MatMul(B, D)).doit()",
    "A*A",
    "A*A*A",
    "A**2*A",
    "A*A**-1",
    "A**-1*A",
    "A**2*A**-3",
    "(A*B)*(A*B)**-1",
    "2*(A + B)",
    "(A + B)*2",
    "E*Matrix([[1, 2], [3, 4]])*Matrix([[1, 1], [0, 1]])",
    "Matrix([[1, 2], [3, 4]])*E",
    "OneMatrix(n, k)*OneMatrix(k, m)",
    "x*Matrix([[1, 2], [3, 4]])",
    "Matrix([[1, 2], [3, 4]])/x",
    "A/2",
    "A/x",
    # powers and inverses
    "A**2",
    "A**0",
    "A**1",
    "A**-1",
    "A**n",
    "(A**2)**3",
    "(A**-1)**-1",
    "MatPow(A, 2)",
    "MatPow(A, 2).doit()",
    "MatPow(A, -1).doit()",
    "Inverse(A)",
    "Inverse(A).doit()",
    "Inverse(A*B).doit()",
    "(A*B).I",
    "(2*A).I",
    "A.I.I",
    "Identity(n)**k",
    "ZeroMatrix(n, n)**2",
    "ZeroMatrix(n, n)**-1",
    "OneMatrix(n, n)**2",
    "OneMatrix(3, 3)**3",
    "Matrix([[1, 2], [3, 4]])**2",
    "ImmutableMatrix([[1, 2], [3, 4]])**-1",
    "MatrixSymbol('R', 3, 2)**2",
    "Inverse(MatrixSymbol('R', 3, 2))",
    "sqrt(A)",
    # transpose, adjoint, conjugate
    "A.T",
    "A.T.T",
    "Transpose(A)",
    "Transpose(A).doit()",
    "(A*B).T",
    "Transpose(A*B)",
    "Transpose(A*B).doit()",
    "(A + B).T",
    "(2*A*B).T",
    "(A**2).T",
    "A.I.T",
    "Identity(n).T",
    "ZeroMatrix(n, m).T",
    "OneMatrix(n, m).T",
    "Matrix([[1, 2], [3, 4]]).T",
    "Adjoint(A)",
    "adjoint(A)",
    "adjoint(A*B)",
    "Adjoint(A*B).doit()",
    "adjoint(2*I*A)",
    "conjugate(A)",
    "conjugate(A*B)",
    "transpose(A)",
    "A.conjugate()",
    "A.adjoint()",
    "adjoint(A.T)",
    "re(Identity(n))",
    "im(Identity(n))",
    "re(ZeroMatrix(n, n))",
    # trace and determinant
    "Trace(A)",
    "trace(A)",
    "trace(A + B)",
    "trace(2*A)",
    "trace(A.T)",
    "trace(Identity(n))",
    "trace(ZeroMatrix(n, n))",
    "trace(OneMatrix(n, n))",
    "trace(Matrix([[1, 2], [3, 4]]))",
    "Trace(Matrix([[1, 2], [3, 4]]))",
    "Trace(Matrix([[1, 2], [3, 4]])).doit()",
    "Trace(MatrixSymbol('R', 3, 2))",
    "Determinant(A)",
    "det(A)",
    "det(A*B)",
    "det(2*A)",
    "det(A.T)",
    "det(A.I)",
    "det(Identity(n))",
    "det(ZeroMatrix(n, n))",
    "det(Matrix([[1, 2], [3, 4]]))",
    "Determinant(Matrix([[1, 2], [3, 4]])).doit()",
    # entries
    "A[0, 1]",
    "A[i, j]",
    "(A + B)[0, 1]",
    "(2*A)[0, 1]",
    "(A.T)[0, 1]",
    "Adjoint(A)[0, 1]",
    "Identity(n)[0, 0]",
    "Identity(n)[0, 1]",
    "Identity(n)[i, j]",
    "ZeroMatrix(n, n)[i, j]",
    "OneMatrix(n, n)[i, j]",
    "MatrixSymbol('X', 2, 3)[1]",
    "MatrixSymbol('X', 2, 3)[5]",
    "MatrixSymbol('X', 2, 3)[6]",
    "MatrixSymbol('X', 2, 3)[2, 0]",
    "A[n, 0]",
    "MatrixSymbol('X', 2, 2).as_explicit()",
    "(MatrixSymbol('X', 2, 2)*MatrixSymbol('Y', 2, 2))[0, 0]",
    "(MatrixSymbol('X', 2, 2)**2)[0, 0]",
    "MatrixElement(A, 0, 1)",
    "MatrixElement(Matrix([[1, 2], [3, 4]]), 0, 1)",
    "Matrix([[x, y], [z, x]])[i, j]",
    "A[0, 1]*A[1, 0]",
    "A[0, 0].subs(A, Matrix([[x, y], [z, x]]))",
    "A.as_explicit()",
    # subs, free symbols, equality
    "(A*B).subs(B, D)",
    "MatrixSymbol('X', n, m).subs(n, 3)",
    "(A*B).free_symbols",
    "MatrixSymbol('X', n, m).free_symbols",
    "Eq(A, MatrixSymbol('Y', 3, 1))",
    "Eq(ZeroMatrix(2, 3), ZeroMatrix(2, 3))",
    "Eq(A[0, 1], B[0, 1])",
    "(A*B).atoms(MatrixSymbol)",
    # expansion and simplification
    "(A*(A + B)).expand()",
    "(A*(A + B) + B*(A.T + B.T)).expand()",
    "(-(-A + B) - A + B)",
    # Hadamard and Kronecker products
    "HadamardProduct(A, B)",
    "HadamardProduct(A, B).doit()",
    "hadamard_product(A, A, B)",
    "hadamard_product(A, OneMatrix(n, n))",
    "hadamard_product(A, ZeroMatrix(n, n))",
    "HadamardPower(A, 2)",
    "HadamardProduct(A, B)[i, j]",
    "KroneckerProduct(A, B)",
    "kronecker_product(Matrix([[1, 2], [3, 4]]), Matrix([[0, 1], [1, 0]]))",
    "KroneckerProduct(2*A, B).doit()",
    "KroneckerProduct(A, B).T",
    "KroneckerProduct(Identity(2), Identity(3))",
    # block matrices
    "BlockMatrix([[A, B], [B, A]])",
    "BlockMatrix([[A, B], [B, A]]).shape",
    "BlockMatrix([[A, B], [B, A]]).T",
    "block_collapse(BlockMatrix([[A, B], [B, A]])*BlockMatrix([[A, B], [B, A]]))",
    "block_collapse(BlockMatrix([[A, B], [B, A]]) + BlockMatrix([[B, A], [A, B]]))",
    "BlockDiagMatrix(A, B)",
    "BlockDiagMatrix(A, B).shape",
    "block_collapse(BlockDiagMatrix(A, B)*BlockDiagMatrix(A, B))",
    "BlockMatrix([[A, B], [B, A]])[0, 0]",
    "trace(BlockMatrix([[A, B], [B, A]]))",
    # other classes
    "DiagMatrix(MatrixSymbol('v', n, 1))",
    "DiagonalMatrix(A)[i, i]",
    "DiagonalOf(A)",
    "DotProduct(MatrixSymbol('v', 3, 1), MatrixSymbol('w', 3, 1)).doit()",
    "A[:2, :3]",
    "A[1:3, 1]",
]


def _ns(M):
    ns = public(M)
    for name in (
        "MatAdd",
        "MatMul",
        "MatPow",
        "Inverse",
        "Transpose",
        "Adjoint",
        "HadamardProduct",
        "HadamardPower",
        "hadamard_product",
        "KroneckerProduct",
        "kronecker_product",
        "BlockMatrix",
        "BlockDiagMatrix",
        "block_collapse",
        "DiagMatrix",
        "DiagonalMatrix",
        "DiagonalOf",
        "DotProduct",
        "OneMatrix",
    ):
        ns[name] = getattr(M.matrices.expressions, name, None) or getattr(M, name)
    ns["MatrixElement"] = M.matrices.expressions.matexpr.MatrixElement
    ns["x"], ns["y"], ns["z"] = M.symbols("x y z")
    ns["i"], ns["j"] = M.symbols("i j")
    n, m, k = M.symbols("n m k", integer=True, positive=True)
    ns["n"], ns["m"], ns["k"] = n, m, k
    ns["A"] = M.MatrixSymbol("A", n, n)
    ns["B"] = M.MatrixSymbol("B", n, n)
    ns["C"] = M.MatrixSymbol("C", n, m)
    ns["D"] = M.MatrixSymbol("D", n, n)
    ns["E"] = M.MatrixSymbol("E", 2, 2)
    return ns


def describe(M, r):
    if isinstance(r, (set, frozenset)):
        return ("set", sorted(M.srepr(e) for e in r))
    if isinstance(r, (bool, int, str)) or r is None:
        return r
    if isinstance(r, (list, tuple)):
        return (type(r).__name__, [describe(M, e) for e in r])
    return (type(r).__name__, M.srepr(r), str(r))


def run(M, src):
    try:
        r = eval(src, _ns(M))
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__)
    return describe(M, r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("backend", [sympy, sympy_bela])
@pytest.mark.parametrize("constructor", ["Matrix", "ImmutableMatrix"])
def test_dense_conversion_prefers_explicit_protocol(backend, constructor, monkeypatch):
    matrix_expr = backend.matrices.expressions.matexpr.MatrixExpr

    def forbidden_array(*args, **kwargs):
        raise AssertionError("symbolic matrix construction must not use NumPy")

    monkeypatch.setattr(matrix_expr, "__array__", forbidden_array)
    make = getattr(backend, constructor)
    x = backend.MatrixSymbol("X", 2, 3)
    for expression in (
        x,
        x.T,
        x + x,
        backend.Identity(2),
        backend.ZeroMatrix(0, 3),
        backend.ZeroMatrix(3, 0),
    ):
        explicit = expression.as_explicit()
        result = make(expression)
        # Construction preserves the source shape even though SymPy's
        # as_explicit() itself loses the columns of a zero-row matrix.
        assert result.shape == expression.shape
        assert result.tolist() == explicit.tolist()


@pytest.mark.parametrize("backend", [sympy, sympy_bela])
def test_dense_conversion_honors_custom_as_explicit(backend, monkeypatch):
    expected = backend.ImmutableMatrix([[1, 2], [3, 4]])
    monkeypatch.setattr(backend.MatrixSymbol, "as_explicit", lambda self: expected)
    x = backend.MatrixSymbol("X", 2, 2)
    assert backend.Matrix(x).tolist() == [[1, 2], [3, 4]]


@pytest.mark.parametrize("backend", [sympy, sympy_bela])
def test_dense_conversion_rejects_symbolic_dimensions(backend):
    x = backend.MatrixSymbol("X", backend.Symbol("n", integer=True, positive=True), 2)
    with pytest.raises(ValueError):
        backend.Matrix(x)


@pytest.mark.parametrize("backend", [sympy, sympy_bela])
def test_dense_conversion_still_accepts_ndarrays(backend):
    import numpy as np

    assert backend.Matrix(np.array([[1, 2], [3, 4]])).tolist() == [[1, 2], [3, 4]]
    assert backend.Matrix(np.array([1, 2])).shape == (2, 1)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_equals_rejects_symbolic_shape(lib):
    matrix = lib.MatrixSymbol("A", lib.Symbol("n"), lib.Symbol("n"))
    with pytest.raises(ValueError, match="explicit"):
        matrix.equals(None)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_equal_block_storage_is_equals_but_not_structurally_equal(lib):
    a = lib.BlockMatrix([[lib.Identity(2)]])
    b = lib.BlockDiagMatrix(lib.Identity(2))
    assert a != b
    assert a.equals(b) is True


@pytest.mark.parametrize("wide", [2**64 + 1, 10**20])
def test_matrix_product_checks_exact_integer_dimensions(wide):
    from sympy_bela.sympy.matrices.exceptions import ShapeError

    a = sympy_bela.MatrixSymbol("A", 2, wide)
    b = sympy_bela.MatrixSymbol("B", 2, 2)
    c = sympy_bela.MatrixSymbol("C", 2, 2)
    # Both archived inputs must reject the ill-shaped product. The first
    # also has a sum and an unrelated unknown outer dimension.
    with pytest.raises(ShapeError):
        (a * (b + c) + sympy_bela.MatrixSymbol("C", sympy_bela.nan, 2)).expand()
    with pytest.raises(ShapeError):
        sympy_bela.MatMul(-1, a, b).as_coeff_mmul()
    compatible = sympy_bela.MatrixSymbol("D", wide, 3)
    assert (a * compatible).shape == (2, 3)
