"""cse and its pre- and postprocessing against SymPy."""

import sys

import pytest
import sympy
import sympy.simplify.cse_main
import sympy.simplify.cse_opts
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from sympy_bela.sympy.simplify.cse_main import __name__ as _bela_sympy_simplify_cse_main  # noqa: F401 - load the submodule
from sympy_bela.sympy.simplify.cse_opts import __name__ as _bela_sympy_simplify_cse_opts  # noqa: F401 - load the submodule

CASES = [
    # the order term is not a subexpression
    # tuples (the variables of a Subs) are never replaced
    "cse([Tuple(x, y) + Tuple(x, y)])",
    # matrices come back as matrices of their class
    "cse(Matrix([[x + y, (x + y)**2]]))",
    "cse(Matrix([[1]]))",
    "cse(ImmutableMatrix([[x + y, (x + y)**2]]))",
    "cse([x + y, SparseMatrix(2, 2, [x + y, 0, 0, 0])])",
    "cse([x + y, ImmutableSparseMatrix(2, 2, [x + y, 0, 0, 0])])",
    # matrix elements and symbols are atoms
    "cse([A*B + A*B*C, A*B])",
    # root objects are left alone
    # argument subsets of sums and products, negations, inverse powers
    "cse([x + y + z, sin(x + y)])",
    "cse([x*y*z, sin(x*y)])",
    "cse(w/(x - y) + z/(y - x))",
    "cse([(x + y)**2 + exp(x + y), (x + y)*z])",
    "cse([exp(x + y) + 1/exp(x + y)])",
    "cse(Piecewise((x + y, x > 0), (sin(x + y), True)))",
    "cse(Eq(x + y, sin(x + y)))",
    # keyword arguments
    "cse([x + y, (x + y)**2], symbols=numbered_symbols('t'))",
    "cse([x + y, (x + y)**2], order='none')",
    "cse([(x + y)*z, (x + y)*w, (x + y)*z*w], ignore=(z,))",
    "cse([x + y, (x + y)**2], list=False)",
    "cse((x + y, (x + y)**2), list=False)",
    "cse({1: x + y, 2: (x + y)**2}, list=False)",
    "cse((x + y)**2 + (x + y), list=False)",
    "cse([x + y, 5, (x + y)**2])",
    "cse(7)",
    "cse([])",
    "cse([(x + 1)**2, x + 1, (x + 1)/(2*x)], postprocess=cse_release_variables)",
    (
        "cse([x + 1 + exp((x + 1)/(y + 1)) + cos(y + 1), Eq(x, z + 1), z - 2],"
        " postprocess=cse_separate)"
    ),
    "reps_toposort([(x, y + 1), (y, 2)])",
    "preprocess_for_cse(x - y, [(sub_pre, sub_post)])",
    "postprocess_for_cse(sub_pre(x - y), [(sub_pre, sub_post)])",
    "list(zip(range(3), numbered_symbols('y', start=5)))",
    "list(zip(range(3), numbered_symbols(exclude=[Symbol('x1')])))",
]

ERRORS = [
    "cse([x + y, (x + y)**2, sin(x + y) + sin(x + y)**2], symbols=[Symbol('a')])",
]


def namespace(M):
    ns = public(M, "__")
    cse_main = sys.modules[f"{M.__name__}.simplify.cse_main"]
    for k in (
        "cse_release_variables",
        "cse_separate",
        "reps_toposort",
        "preprocess_for_cse",
        "postprocess_for_cse",
        "numbered_symbols",
    ):
        ns[k] = getattr(cse_main, k)
    opts = sys.modules[f"{M.__name__}.simplify.cse_opts"]
    ns["sub_pre"], ns["sub_post"] = opts.sub_pre, opts.sub_post
    ns.update({k: M.Symbol(k) for k in "wxyz"})
    ns["f"], ns["g"] = M.Function("f"), M.Function("g")
    ns["A"] = M.MatrixSymbol("A", 3, 3)
    ns["B"] = M.MatrixSymbol("B", 3, 3)
    ns["C"] = M.MatrixSymbol("C", 3, 3)
    return ns


def show(M, r):
    if isinstance(r, (tuple, list)):
        return (type(r).__name__, [show(M, i) for i in r])
    if isinstance(r, dict):
        return {k: show(M, v) for k, v in r.items()}
    if isinstance(r, M.MatrixBase):
        return (type(r).__name__, M.srepr(r))
    if isinstance(r, (int, str)) or r is None:
        return r
    return M.srepr(r)


def run(M, c):
    try:
        return show(M, eval(c, namespace(M)))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("src", ERRORS)
def test_same_error_as_sympy(src):
    got = run(sympy_bela, src)
    assert got.startswith("ERR ")
    assert got == run(sympy, src)


@pytest.mark.parametrize("name", ["Add", "Mul", "Pow"])
def test_unevaluated_honours_evaluate_false(name):
    results = []
    for M in (sympy, sympy_bela):
        x = M.Symbol("x")
        args = (x, x) if name != "Pow" else (x, M.Integer(0))
        cse_main = sys.modules[f"{M.__name__}.simplify.cse_main"]
        value = cse_main.Unevaluated(getattr(M, name), args).as_unevaluated_basic()
        assert value.args == args
        results.append((str(value), tuple(map(str, value.args))))
    assert results[0] == results[1]
