"""Hypergeometric sums over (-oo, oo): SymPy drops the closed form when
the two halves' convergence conditions have an empty set of solutions."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "summation(x**y, (y, -oo, oo))",
    "summation(x**y*y**2, (y, -oo, oo))",
    "summation(2**(-Abs(n)), (n, -oo, oo))",
    "summation(x**n/factorial(Abs(n)), (n, -oo, oo))",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), n=M.Symbol("n", integer=True))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_bi_infinite_hyper(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_central_binomials_with_an_unbounded_index():
    # An unbounded lattice still samples only finite indices. Do not let
    # a dummy that inherits the upper bound's extended sign keep 1**k held.
    k = sympy_bela.Symbol("k", extended_nonnegative=True)
    terms = sympy_bela.binomial(2 * k, k) / 5**k
    assert sympy_bela.summation(terms, (k, 0, sympy_bela.oo)) == sympy_bela.sqrt(5)


def test_arctangent_series_closes_without_a_pole_at_zero():
    M = sympy_bela
    k, c = M.symbols("k c")
    original = M.Sum((-1) ** k * c ** (2 * k + 1) / (2 * k + 1), (k, 0, M.oo))
    result = original.doit()
    assert result.subs(c, 0) == 0
    assert result.subs(c, M.S.Half) == M.atan(M.S.Half)
    assert result.args[-1].expr == original
