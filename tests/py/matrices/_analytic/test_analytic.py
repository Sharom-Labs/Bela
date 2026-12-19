"""Matrix functions built on eigenvalues and Jordan forms, the norms and
singular values, Gram-Schmidt, ``dual``, ``D`` and the elementwise
``simplify``/``refine``: against committed SymPy answers."""

import pytest
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Matrix([[l, 1], [0, l]])._eval_matrix_exp_jblock()",
    "Matrix([[l, 1, 0], [0, l, 1], [0, 0, l]])._eval_matrix_log_jblock()",
    "Matrix([[0, 1], [0, 0]])._eval_matrix_log_jblock()",
    "Matrix([[1, 2], [3, 4]])._matrix_pow_by_jordan_blocks(S(3))",
    "Matrix([[1, 2], [3, 4]])._eval_pow_by_recursion(3)",
    "Matrix([[1, 2], [3, 4]]).pow(20, method='cayley')",
    "Matrix([[x, 2], [3, 4]]).pow(5, method='cayley')",
    "Matrix([[1, 2], [0, 3]]).analytic_func(exp(x*t), x)",
    "Matrix([[1, 1], [0, 1]]).analytic_func(sin(x*t), x)",
    "Matrix([[1, 4], [1, 1]]).analytic_func(log(x), x)",
    "Matrix([[1, 2], [3, 4]]).analytic_func(x**2, y)",
    "Matrix([[1, 2], [2, 1]]).singular_values()",
    "Matrix([[1, 2, 3], [4, 5, 6]]).singular_values()",
    "Matrix([[1, 0], [0, 10]]).condition_number()",
    "Matrix([[1, -2], [3, 4]]).norm(1)",
    "Matrix([[1, -2], [3, 4]]).norm(oo)",
    "Matrix([[3, 0], [0, 4]]).norm(2)",
    "Matrix([[3, 0], [0, 4]]).norm(-2)",
    "Matrix([[1, -2], [3, 4]]).norm()",
    "Matrix([[1, -2], [3, 4]]).norm('fro')",
    "Matrix([1, -2, x]).norm(oo)",
    "Matrix([1, -2, x]).norm(-oo)",
    "Matrix([1, -2, x]).norm(3)",
    "Matrix([[1, 2], [3, 4]]).norm(3)",
    "Matrix.orthogonalize(Matrix([1, 2]), Matrix([2, 1]))",
    "Matrix.orthogonalize(Matrix([1, 2]), Matrix([2, 4]))",
    "Matrix.orthogonalize(Matrix([[1, 2, 3]]), Matrix([[2, 1, 0]]), normalize=True)",
    "Matrix.orthogonalize(Matrix([1, I]), Matrix([I, 1]))",
    "GramSchmidt([Matrix([1, 2]), Matrix([2, 3])], True)",
    "GramSchmidt([Matrix([1, 2]), Matrix([2, 4])])",
    "Matrix([[0, x, y, z], [-x, 0, t, l], [-y, -t, 0, 1], [-z, -l, -1, 0]]).dual()",
    "Matrix([[1, 2], [2, 1]]).dual()",
    "Matrix([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, I]]).D",
    "Matrix([[1, 2]]).D",
    "Matrix([[sin(x)**2 + cos(x)**2, x*(x + 1) - x**2]]).simplify()",
    "ImmutableMatrix([[sin(x)**2 + cos(x)**2]]).simplify()",
    "SparseMatrix([[sin(x)**2 + cos(x)**2]]).simplify()",
    "Matrix([[Abs(x)**2, sqrt(x**2)]]).refine(Q.real(x))",
    "Matrix([[x, y], [t, x**2]]).diff(x)",
    "Matrix([[x, y], [t, x**2]]).diff(x, evaluate=False)",
    "Matrix([[x, y], [t, x**2]]).diff(Matrix([[x, y], [t, l]]))",
    "SparseMatrix([[x, y], [t, x**2]]).diff(x)",
    "ImmutableSparseMatrix([[x, y], [t, x**2]]).diff(x)",
    "Matrix([[x**3, y]]).diff(x, 2)",
    "diff(Matrix([[x, y], [t, x**2]]), x)",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), t=M.Symbol("t"), l=M.Symbol("l"))
    try:
        if src.endswith(".simplify()") and src.startswith("Matrix"):
            m = eval(src[: -len(".simplify()")], ns)
            v = (m.simplify(), m)
        else:
            v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"

    def show(v):
        if isinstance(v, M.MatrixBase):
            return [type(v).__name__, M.srepr(v)]
        if isinstance(v, (list, tuple)):
            return [show(i) for i in v]
        return M.srepr(v)

    return show(v)


@pytest.mark.parametrize("src", CASES)
def test_analytic(src, stored_sympy_reference):
    def refresh():
        import sympy

        return run(sympy, src)

    call = "eval(source, sympy exports with ordinary Symbols x, y, t, l)"
    if src.endswith(".simplify()") and src.startswith("Matrix"):
        call += "; record the return value and the mutated matrix"
    expected = stored_sympy_reference(call, {"source": src}, refresh)
    assert run(sympy_bela, src) == expected
