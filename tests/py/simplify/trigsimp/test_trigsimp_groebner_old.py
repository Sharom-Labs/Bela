"""trigsimp_groebner, trigsimp(method='groebner'/'combined') and
trigsimp(old=True), against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "trigsimp(sin(x)**2 + cos(x)**2, method='groebner')",
    "trigsimp(sin(x)**2 + cos(x)**2, method='combined')",
    "trigsimp(sin(x)**2 + cos(x)**2, method='old')",
    "trigsimp_groebner(sin(x)/cos(x), hints=[tan])",
    "trigsimp_groebner(cos(x)*sin(x))",
    "trigsimp((-sin(x) + 1)/cos(x) + cos(x)/(-sin(x) + 1), method='groebner')",
    "trigsimp((-sin(x) + 1)/cos(x) + cos(x)/(-sin(x) + 1), method='combined')",
    "trigsimp(log(2*sin(x)**2 + 2*cos(x)**2), deep=True, old=True)",
]


def run(M, c):
    tr = __import__(M.__name__ + ".simplify.trigsimp", fromlist=["*"])
    ns = public(M)
    ns["trigsimp_groebner"] = tr.trigsimp_groebner
    ns["x"], ns["y"] = M.symbols("x y")
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)



def test_groebner_trigsimp_preserves_imaginary_unit_under_principal_powers():
    s = sympy_bela
    m = s.Symbol("m", negative=True)
    expr = (-s.I / m ** s.Rational(3, 2)) ** s.Rational(2, 3)
    result = s.trigsimp(expr, method="groebner")
    assert result.subs(m, -2).evalf() == s.Float(0.5)
