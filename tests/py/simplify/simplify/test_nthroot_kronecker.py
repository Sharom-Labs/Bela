"""nthroot (denested n-th roots of sums of surds), kroneckersimp, the
hyperexpand and kroneckersimp steps of simplify, and integer roots that
need SymPy's limited factorization, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "nthroot(expand_multinomial((1 + sqrt(2) - 2*sqrt(3) + sqrt(6) + sqrt(7))**3), 3)",
    "nthroot(1320*sqrt(10) + 4216 + 2576*sqrt(6) + 1640*sqrt(15), 5)",
    "nthroot(expand_multinomial((1 + sqrt(2) + 7*sqrt(6) + 2*sqrt(10))**5), 5, 8)",
    "nthroot(expand_multinomial((1 + sqrt(2) - 2*sqrt(3) + 1171*sqrt(6))**6), 6)",
    "nthroot(expand_multinomial((1 + sqrt(2) + sqrt(3) + S.One/10**20)**5), 5)",
    "nthroot(x, 3)",
    "nthroot(2 + x, 3)",
    "nthroot(2 + sqrt(3), Rational(1, 2))",
    "sqrt(Integer(3*952002126545986416**2))",
    "sqrt(Integer(2*46347341**2*5))",
    "Integer(7*46347341**3)**Rational(1, 3)",
    "kroneckersimp(1 + KroneckerDelta(0, i)*KroneckerDelta(1, i))",
    "kroneckersimp(KroneckerDelta(0, j)*KroneckerDelta(1, j))",
    "kroneckersimp(KroneckerDelta(i, j)*KroneckerDelta(i, j + 1))",
    "kroneckersimp(KroneckerDelta(0, j).rewrite(Piecewise)*KroneckerDelta(1, j))",
    "simplify(KroneckerDelta(0, j)*KroneckerDelta(1, j))",
    "simplify(KroneckerDelta(0, j).rewrite(Piecewise)*KroneckerDelta(1, j))",
    "simplify(KroneckerDelta(1, i) + Piecewise((1, Eq(j, 2)), (0, True)))",
    "simplify(x*hyper([1, 1], [2], -x))",
    "simplify(1 + meijerg([[], []], [[0], []], -x))",
]


def run(M, c):
    simp = __import__(M.__name__ + ".simplify.simplify", fromlist=["*"])
    ns = public(M)
    ns.update(public(simp))
    ns["x"] = M.Symbol("x")
    ns["i"], ns["j"] = M.symbols("i j", integer=True)
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_nthroot_keeps_a_surd_sum_together_when_it_cannot_denest():
    from sympy_bela.sympy.simplify.simplify import nthroot

    cube = 90 + 33 * sympy_bela.sqrt(7)
    assert nthroot(cube, 3) == cube ** sympy_bela.Rational(1, 3)
    # An exact extracted coefficient does simplify the same kind of root.
    primitive = 1 + sympy_bela.sqrt(2)
    assert nthroot(8 + 8 * sympy_bela.sqrt(2), 3) == 2 * primitive ** sympy_bela.Rational(1, 3)
