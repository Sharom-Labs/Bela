"""sqrtdenest and its helpers against SymPy."""

import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from sympy_bela.sympy.simplify.sqrtdenest import __name__ as _bela_sympy_simplify_sqrtdenest  # noqa: F401 - load the submodule

SURDS = (2, 3, 5, 6, 7, 10, 15, 29)

CASES = [
    "sqrtdenest(sqrt(-2*r29 + cos(2) + 2*sqrt(-10*r29 + 55) + 16))",
    # sympy/simplify/tests/test_sqrtdenest.py
    "sqrtdenest(sqrt(-r5 + sqrt(-2*r29 + 2*sqrt(-10*r29 + 55) + 16)))",
    "sqrtdenest(sqrt(1 + sqrt(1 + r7)))",
    "sqrtdenest(sqrt(((1 + sqrt(1 + 2*sqrt(3 + r2 + r5)))**2).expand()))",
    "sqrtdenest(sqrt(((1 + cos(2) + cos(3) + sqrt(1 + r3))**2).expand()))",
    "sqrtdenest(sqrt(-2*r10 + 2*r2*sqrt(-2*r10 + 11) + 14))",
    "sqrtdenest(sqrt(15 - 2*sqrt(31) + 2*sqrt(55 - 10*r29)))",
    "sqrtdenest(sqrt(-490*r3 - 98*sqrt(115) - 98*sqrt(345) - 2107))",
    "sqrtdenest(sqrt(-4*sqrt(14) - 2*r6 + 4*sqrt(21) + 34))",
    "sqrtdenest(sqrt(((1 + r2 + r3 + r5 + r7)**2).expand()))",
    "sqrtdenest(sqrt(((1 + r2 + r3 + r5 + r7)**2).expand() + 1))",
    "sqrtdenest(sqrt(2*r10 + 6*r2 + 4*r5 + 12 + 10*r15 + 30*r3))",
    "sqrtdenest(sqrt( -320 + 32*sqrt(5) + 64*r15))",
    "sqrtdenest(sqrt(13 - 2*r10 + 2*r2*sqrt(-2*r10 + 11)))",
    "sqrtdenest(sqrt(13 - 2*r10 + 2*r2*sqrt(-2*r10 + 11)), max_iter=1)",
    "sqrtdenest(sqrt(sqrt(r2 + 2) + 2))",
    "sqrtdenest(sqrt(5 + sqrt(2*r6 + 5)*sqrt(-2*r29 + 2*sqrt(-10*r29 + 55) + 16)))",
    (
        "sqrtdenest(sqrt(2*r6/7 + 2*r7/7 + 2*sqrt(42)/7 + 2)"
        "/sqrt(16 - 2*r29 + 2*sqrt(55 - 10*r29)))"
    ),
    "sqrtdenest(sqrt(8 - r2*sqrt(5 - r5) - sqrt(3)*(1 + r5)))",
    "sqrtdenest(sqrt(2*r2*sqrt(r2 + 2) + 5*r2 + 4*sqrt(r2 + 2) + 8))",
    "sqrtdenest(sqrt(((2 + r2 + r3 + (1 + r3)*sqrt(2 + r2 + 5*r3))**2).expand()))",
    "sqrtdenest(sqrt(((1 + sqrt(sqrt(2 + x) + 3))**2).expand()))",
    "sqrtdenest(sqrt(((1 + sqrt(sqrt(2 + cos(1)) + 3))**2).expand()))",
    "sqrtdenest(((1 + cos(2))**4 + 1).expand())",
    "sqrtdenest(sqrt(((1 + sqrt(sqrt(2 + cos(3*x)) + 3))**2 + 1).expand()))",
    "sqrtdenest(sqrt(2*sqrt(1 + r3)*cos(3) + cos(3)**2 + 1 + r3*cos(3)**2))",
    (
        "sqrtdenest(sqrt(20*sqrt(1 + r3)*sqrt(3 + 3*r3) + 12*r3*sqrt(1 + r3)*sqrt(3 + 3*r3)"
        " + 64*r3 + 112))"
    ),
    # the docstrings
    "_sqrt_match(1 + sqrt(2) + sqrt(2)*sqrt(3) +  2*sqrt(1+sqrt(5)))",
    "sqrt_depth(1 + sqrt(2)*(1 + sqrt(3)))",
    "sqrt_depth(1 + sqrt(2)*sqrt(1 + sqrt(3)))",
    "is_algebraic(sqrt(2)*(3/(sqrt(7) + sqrt(5)*sqrt(2))))",
    "is_algebraic(sqrt(2)*(3/(sqrt(7) + sqrt(5)*cos(2))))",
    "sqrtdenest(sqrt((sqrt(sqrt(sqrt(3) + 1) + 1) + 1 + sqrt(2))**2).expand())",
    "sqrtdenest(sqrt(((sqrt(sqrt(sqrt(3) + 1) + 1) + 1 + sqrt(2))**2).expand()))",
    "sqrtdenest(sqrt(((sqrt(sqrt(sqrt(x + 3) + 1) + 1) + 1 + sqrt(2))**2).expand()))",
    "sqrtdenest(sqrt(((sqrt(sqrt(sqrt(p + 3) + 1) + 1) + 1 + sqrt(2))**2).expand()))",
    "sqrtdenest(sqrt((2*sqrt(2) + 4)*sqrt(2 + sqrt(2)) + 5*sqrt(2) + 8))",
    # radsimp now denests
    "radsimp(1/sqrt(2 + sqrt(3)))",
    "radsimp(1/(1 + sqrt(2 + sqrt(3))))",
    "radsimp(1/(sqrt(5 + 2*r6) - r2))",
    "radsimp(1/(sqrt(2)*sqrt(3) - sqrt(6) + 1))",
    # more
    "sqrtdenest(sqrt(2 + sqrt(3)))",
    "sqrtdenest(sqrt(2 - sqrt(3)))",
    "sqrtdenest(sqrt(7 + 4*r3))",
    "sqrtdenest(sqrt(7 - 4*r3))",
    "sqrtdenest(1/sqrt(7 + 4*r3))",
    "sqrtdenest(sqrt(11 + 6*r2) + sqrt(11 - 6*r2))",
    "sqrtdenest(x*sqrt(3 + 2*r2))",
    "sqrtdenest(sqrt(x + 2*sqrt(x - 1)))",
    "sqrtdenest(sqrt(a + 2*sqrt(a - 1)))",
    "sqrtdenest(sin(sqrt(3 + 2*r2)))",
    "sqrtdenest(Eq(x, sqrt(3 + 2*r2)))",
    "sqrtdenest(sqrt(3 + 2*r2)**3)",
    "sqrtdenest(sqrt(4 + 2*r3)*sqrt(3 + 2*r2))",
    "sqrtdenest(sqrt(I))",
    "sqrtdenest(sqrt(2*I))",
    "sqrtdenest(sqrt(3 + 4*I))",
    "sqrtdenest(sqrt(-3 + 4*I))",
    "sqrtdenest(sqrt(9 + 4*sqrt(5)))",
    "sqrtdenest(sqrt(Rational(1, 2) + r2/3))",
    "sqrtdenest((2 + sqrt(5))**Rational(1, 3))",
    "sqrtdenest(sqrt(10 + 2*sqrt(21)))",
    "sqrtdenest(sqrt(10 + 2*sqrt(21)) + sqrt(10 - 2*sqrt(21)))",
    "radsimp(1/(sqrt(3 + 2*sqrt(2)) - sqrt(2)))",
]


# SymPy proves this with minimal_polynomial (through
# Expr.equals and the assumptions), which bela doesn't have yet.
def namespace(M):
    ns = public(M, "__")
    D = sys.modules[f"{M.__name__}.simplify.sqrtdenest"]
    for k in (
        "_subsets",
        "_sqrt_numeric_denest",
        "_sqrt_match",
        "sqrt_depth",
        "is_algebraic",
    ):
        ns[k] = getattr(D, k)
    ns.update({k: M.Symbol(k) for k in "xyzab"})
    ns["p"] = M.Symbol("p", positive=True)
    ns.update({f"r{i}": M.sqrt(i) for i in SURDS})
    return ns


def show(M, r):
    if isinstance(r, (tuple, list)):
        return [show(M, i) for i in r]
    if isinstance(r, int) or r is None:
        return r
    return M.srepr(r)


def run(M, c):
    try:
        return show(M, eval(c, namespace(M)))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def _close(a, b):
    a, b = complex(sympy_bela.N(a, 30)), complex(sympy_bela.N(b, 30))
    return abs(a - b) <= 1e-12 * max(1.0, abs(b))


def test_reciprocal_sqrt_term_keeps_its_value():
    # T0450 F3: the -1/2 power was combined as if it were sqrt(2 + sqrt(3)).
    # SymPy 1.14 returns sqrt(2)*(sqrt(3)/2 + 3/2) here, which is wrong.
    e = sympy_bela.sqrt(2) + 1 / sympy_bela.sqrt(2 + sympy_bela.sqrt(3))
    assert _close(sympy_bela.sqrtdenest(e), e)


@pytest.mark.parametrize("a", [2, 5, 10])
@pytest.mark.parametrize("c", [-2, 1, 3])
def test_sum_with_reciprocal_nested_sqrt_keeps_value(a, c):
    # Every sqrt(a) + c/sqrt(b + sqrt(d)) on a small grid keeps its value.
    for b, d in ((2, 3), (3, 5), (4, 7)):
        e = sympy_bela.sqrt(a) + c / sympy_bela.sqrt(b + sympy_bela.sqrt(d))
        assert _close(sympy_bela.sqrtdenest(e), e), (a, b, c, d)


def test_sqrtdenest_keeps_the_principal_root_of_nested_complex_radicals():
    sqrt = sympy_bela.sqrt
    for radicand in (
        sympy_bela.I + sqrt(5 + 2 * sqrt(6)),
        1 + sympy_bela.I * sqrt(2 + sqrt(3)),
    ):
        result = sympy_bela.sqrtdenest(sqrt(radicand))
        assert _close(result**2, radicand)
        assert complex(result.evalf(30)).real > 0
    assert sympy_bela.sqrtdenest(sqrt(3 + 4 * sympy_bela.I)) == 2 + sympy_bela.I
