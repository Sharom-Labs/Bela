"""Wang's multivariate factorization: evaluation points that depend only on
the input (never on earlier factorizations), and enough specializations
before Hensel lifting that an irreducible polynomial in many variables is
recognised without a dense lift. Against SymPy.

Before the fix, trigsimp of the n=8 sum after the n=3 one spent hours
lifting a 17-variable irreducible polynomial. SymPy's own Wang draws its
points from a shared random state and can be just as unlucky, so the
trig-sum expectations are SymPy's results in closed form (checked against
seeded SymPy runs), and SymPy is seeded for the other cases.
"""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _trig_sum(M, n):
    x, y = M.symbols("x y")
    return sum(
        M.sin(k * x) ** 2 * y**k + M.cos(k * x) ** 2 * y**k for k in range(1, n + 1)
    )


def _expected(sizes, op):
    # SymPy's results: trigsimp gives y*(1 + y + ... + y**(n-1)); factor
    # only pulls out y.
    y = sympy.Symbol("y")
    out = []
    for n in sizes:
        if op == "trigsimp":
            e = y * sympy.Add(*[y**k for k in range(n)])
        else:
            e = y * sympy.expand(_trig_sum(sympy, n) / y)
        out.append(sympy.srepr(e))
    return out


@pytest.mark.parametrize(
    ("sizes", "op"),
    [
        ((3, 8), "trigsimp"),
        ((4, 8), "trigsimp"),
        ((1, 2, 4, 8), "trigsimp"),
        ((3, 8, 10), "factor"),
    ],
)
def test_history_independent_wang(sizes, op):
    got = [sympy_bela.srepr(getattr(sympy_bela, op)(_trig_sum(sympy_bela, n))) for n in sizes]
    assert got == _expected(sizes, op)


CASES = [
    "factor(expand((x*y + z + 1)*(x - y*z + 2)*(x + y + z)))",
    "factor(expand((a*b + c*t + 1)*(a - b + c - t + 3)))",
    "factor(expand(prod(v[i] + v[i + 1] + 1 for i in range(6))))",
    "factor(expand((v[0]**2 + v[1]**2 + v[2]**2 + v[3]**2 + v[4]**2)*(v[0] - v[4] + 2)))",
    "factor(sum(v[i]**2*x**i for i in range(10)))",
    "factor(expand((sum(v[:6]) + 1)**2*(v[0]*v[1] - v[2]*v[3])))",
]


def run(M, c):
    if M is sympy:
        random.seed(0)
        sympy.core.random.seed(0)
    ns = {k: getattr(M, k) for k in ("factor", "expand", "prod")}
    ns["x"], ns["y"], ns["z"], ns["a"], ns["b"], ns["c"], ns["t"] = M.symbols(
        "x y z a b c t"
    )
    ns["v"] = M.symbols("v0:12")
    return M.srepr(eval(c, ns))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
