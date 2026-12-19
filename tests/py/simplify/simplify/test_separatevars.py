"""separatevars (with dict=True), clear_coefficients, inversecombine and
collect_abs, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "separatevars(abs(x*y))",
    "inversecombine(log(exp(x)) + exp(log(y)))",
    "inversecombine(asin(sin(x)) + tan(atan(y)))",
    "inversecombine(UF(G(x)))",
    "simplify(UF(G(sin(x)**2 + cos(x)**2)), inverse=True)",
    "simplify(UF(G(x, y)), inverse=True)",
    "inversecombine(log(Pow(E, x, evaluate=False)))",
    "inversecombine(Pow(E, log(x), evaluate=False))",
    "fraction(Mul(1, 1, S.Half, S.Half, Pow(1, -1, evaluate=False), evaluate=False), exact=True)[1].args",
    "collect_abs(abs(x)**2*abs(y)/abs(z))",
]


def run(M, c):
    simp = __import__(M.__name__ + ".simplify.simplify", fromlist=["*"])
    rad = __import__(M.__name__ + ".simplify.radsimp", fromlist=["*"])
    ns = public(M)
    ns.update(public(simp))
    ns["collect_abs"] = rad.collect_abs
    ns.update(zip(("n", "x", "y", "z"), M.symbols("n x y z")))
    ns["p"] = M.Symbol("p", positive=True)
    g = M.Function("G")

    class UF(M.Function):
        def inverse(self, argindex=1):
            return g

    ns["G"], ns["UF"] = g, UF
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, dict):
        return sorted((str(k), M.srepr(w)) for k, w in v.items())
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
