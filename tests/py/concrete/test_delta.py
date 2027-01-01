"""sympy.concrete.delta (deltaproduct, deltasummation, _extract_delta) and
the KroneckerDelta steps of Sum.doit and Product.doit, against SymPy:
Python-int and symbolic limits, sums of deltas, noncommutative factors,
delta ranges and Sums in the summand."""

import pytest
import sympy
import sympy.concrete.delta
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.concrete.delta as _bela_sympy_concrete_delta  # noqa: F401 - load the submodule

CASES = [
    "dp(x + KD(i, j), (j, 1, 3))",
    "dp(x + KD(i, j), (j, 1, k))",
    "dp(KD(i, j), (j, S(1), S(3)))",
    "ds(KD(i, j), (j, -oo, oo))",
    "ds(KD(i, 2*j), (j, 1, 3))",
    "ds(KD(i, j), (j, 1, 3), True)",
    "ds(KD(i, j, (1, 3)), (j, 0, 5))",
    "ds(KD(i, j), (j, 3, 1))",
    "_extract_delta(KD(i, j)*x*y, j)",
    "_extract_delta(KD(i, j)*x*y, k)",
    "_extract_delta(KD(i, j) + x, j)",
    "Sum(KD(i, j)*Sum(KD(j, k)*k, (k, 1, 3)), (j, 1, 3)).doit()",
    "Product(KD(i, j), (j, 1, k)).doit()",
    "Product(2 + KD(i, j), (j, 1, k)).doit()",
    "Product(KD(i, j)*j, (j, 1, 4)).doit()",
]


def run(M, src):
    d = M.concrete.delta
    # integer=True alone: a finite=True symbol equals it, so the cache of
    # either library may hand back whichever was built first
    i, j, k, l = M.symbols("i j k l", integer=True)
    x, y = M.symbols("x y", commutative=False)
    ns = {
        "dp": d.deltaproduct,
        "ds": d.deltasummation,
        "_extract_delta": d._extract_delta,
        "KD": M.KroneckerDelta,
        "Sum": M.Sum,
        "Product": M.Product,
        "S": M.S,
        "oo": M.oo,
        "i": i,
        "j": j,
        "k": k,
        "l": l,
        "x": x,
        "y": y,
    }
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_delta(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize(
    "f,limit",
    [
        ("1 + KroneckerDelta(x, 2)", "(y, 1, 3)"),
        ("1 + KroneckerDelta(x, 2)", "(y, 1, n)"),
        ("x + KroneckerDelta(x**2, 1)", "(x, 1, 3)"),
    ],
)
def test_deltaproduct_without_simple_delta(f, limit):
    # SymPy bug 23 (docs/known-differences-index.md): with no simple delta in the
    # variable SymPy recurses until RecursionError; the product is the plain
    # product.
    ns = {
        "x": sympy_bela.Symbol("x"),
        "y": sympy_bela.Symbol("y"),
        "n": sympy_bela.Symbol("n"),
    }
    fe, le = sympy_bela.sympify(f, locals=ns), sympy_bela.sympify(limit, locals=ns)
    assert sympy_bela.concrete.delta.deltaproduct(fe, le) == sympy_bela.product(fe, le)


def test_simplify_delta_reduces_the_index_equality_without_losing_a_range():
    from sympy_bela.sympy.concrete.delta import _simplify_delta

    s = sympy_bela
    i = s.Symbol("i", integer=True)
    assert _simplify_delta(s.KroneckerDelta(i, 2 * i)) == s.KroneckerDelta(0, i)
    ranged = s.KroneckerDelta(i, 2 * i - 4, (0, 3), evaluate=False)
    assert _simplify_delta(ranged).subs(i, 4) == 0
