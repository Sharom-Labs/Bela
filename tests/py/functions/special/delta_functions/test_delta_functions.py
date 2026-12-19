"""Heaviside and DiracDelta against SymPy (and atan2, which uses Heaviside)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Heaviside(x)",
    "Heaviside(0, 1)",
    "Heaviside(-p)",
    "Heaviside(p)",
    "Heaviside(nan)",
    "Heaviside(x, y)",
    "Heaviside(I)",
    "Heaviside(x + I)",
    "Heaviside(-3)",
    "Heaviside(Rational(1, 2))",
    "Heaviside(pi - 3)",
    "Heaviside(x - 1)",
    "Heaviside(n)",
    "Heaviside(oo)",
    "Heaviside(-oo)",
    "Heaviside(x**2 - 1).diff(x)",
    "Heaviside(x, y).diff(y)",
    "Heaviside(2*x).diff(x, 2)",
    "Heaviside(x).subs(x, 2)",
    "Heaviside(x).subs(x, 0)",
    "Heaviside(x, 1).subs(x, 0)",
    "Heaviside(x).is_real",
    "Heaviside(x).is_positive",
    "Heaviside(x).is_nonnegative",
    "Heaviside(x).is_integer",
    "Heaviside(x).is_finite",
    "Heaviside(x).func",
    "Heaviside(x).pargs",
    "Heaviside(x) + Heaviside(x)",
    "Heaviside(x)**2",
    "Heaviside(x)*x",
    "str(Heaviside(x, Rational(1, 2)))",
    "Heaviside(1.5)",
    "Heaviside(x).evalf()",
    "Heaviside(sqrt(2) - 1)",
    "Heaviside(x).as_real_imag()",
    "re(Heaviside(x))",
    "DiracDelta(x)",
    "DiracDelta(x, 1)",
    "DiracDelta(-oo)",
    "DiracDelta(-oo, 1)",
    "DiracDelta(-oo, 2)",
    "DiracDelta(p)",
    "DiracDelta(0)",
    "DiracDelta(-x - 1)",
    "DiracDelta(2*x)",
    "DiracDelta(-2*x)",
    "DiracDelta(x, 2).diff(x)",
    "DiracDelta(I)",
    "DiracDelta(x, -1)",
    "DiracDelta(x, Rational(1, 2))",
    "DiracDelta(x, y)",
    "DiracDelta(3)",
    "DiracDelta(x).is_real",
    "DiracDelta(x).subs(x, 1)",
    "DiracDelta(x).subs(x, 0)",
    "DiracDelta(x)*Heaviside(x)",
    "DiracDelta(x - 1).args",
    "DiracDelta(x, 1).args",
    "diff(Heaviside(sin(x)), x)",
    "atan2(0, q)",
    "atan2(0, -q)",
    "atan2(0, r)",
    "expand_complex(sqrt(r))",
    "expand_complex(r**Rational(1,3))",
]


def run(M, c):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        p=M.Symbol("p", positive=True),
        n=M.Symbol("n", negative=True),
        q=M.Symbol("q", rational=True, nonzero=True),
        r=M.Symbol("r", real=True),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, tuple):
        return repr(tuple(M.srepr(a) if hasattr(a, "args") else repr(a) for a in v))
    if isinstance(v, (bool, type(None), str, type)):
        return repr(v) if not isinstance(v, type) else v.__name__
    return M.srepr(v) + " | " + str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
