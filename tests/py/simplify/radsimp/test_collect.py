"""collect against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "collect(a*x**2 + b*x**2 + a*x - b*x + c, x)",
    # Python's 0 + 0.0 is the integer 0 (Float._new)
    "collect(Float('0.0', 60), x)",
    "collect(expand(Float('-0.0', 60)), x)",
    "factor(Float('-0.0', 30))",
    "factor(Float(0.0)*x + Float(0.0))",
    "factor_list(Float(0.0))",
    "collect(x**4 + x**2*y + x**2, x**2)",
    "collect(a*x + b*x + a*y, [x, y])",
    "collect(x*(a+b) + x*c, x)",
    "collect(exp(x)*a + exp(x)*b, exp(x))",
    "collect(a*x**2 + b*x**2, x, evaluate=False)",
    "collect(x**y*a + x**y*b, x)",
    "collect(a*sin(x) + b*sin(x), sin(x))",
    "collect(a*x*y + b*x*y + x, x*y)",
    "collect(2*x + 3*x + y, x)",
    "collect((a+b)*x + c*x, x, exact=True)",
    "collect(a*x**2 + b*x + c, x, evaluate=False)",
    "collect(x**2*y + x*y + x + y, [x, y])",
    "collect(x**2*y + x*y + x + y, [y, x])",
    "collect(a*x**3 + b*x**3 + c*x, x)",
    "collect(expand((x + y + 1)**3), x)",
    "collect(expand((x + y + 1)**3), [x, y])",
    "collect(expand((a*x + b)**2), x)",
    "collect(a*x**(2*y) + b*x**(2*y), x)",
    "collect(a*x**(2*y) + b*x**y, x**y)",
    "collect(a*exp(2*x) + b*exp(x), exp(x))",
    "collect(a*exp(2*x) + b*exp(2*x), exp(x))",
    "collect(sqrt(x)*a + sqrt(x)*b, x)",
    "collect(x**Rational(1,2)*a + x*b, x)",
    "collect(a/x + b/x, x)",
    "collect(a/x + b/x**2 + c, x)",
    "collect(a*x + b, y)",
    "collect(5, x)",
    "collect(x, x)",
    "collect(x*y + x*z + y*z, x)",
    "collect(x*y + x*z + y*z, [x, y, z])",
    "collect(a*x**2 + 2*a*x + a, a)",
    "collect(x**2 + 2*x*y + y**2 + x + y, x, evaluate=False)",
    "collect(a*x*exp(x) + b*x*exp(x), x*exp(x))",
    "collect(a*cos(x)**2 + b*cos(x)**2 + cos(x), cos(x))",
    "collect((x + 1)*a + (x + 1)*b, x + 1)",
    "collect(x**2*a + x**2*b + x*a, x, exact=None)",
    "collect(a*x**2 + b*x**2 + a*x, x, factor)",
    "collect(a*x**2 + b*x**2 + 2*a*x + 2*b*x, x, factor)",
    "collect(f(x).diff(x)*a + f(x).diff(x)*b, f(x).diff(x))",
    "collect(a*f(x).diff(x, 2) + b*f(x).diff(x, 2) + f(x), f(x))",
    "collect(a*x + b*x + c*x**2 + d, [x], evaluate=False)",
    "collect(x + x*y + x*y**2, x)",
    "collect(-x - x*y, x)",
    "collect(x*(y + 1) + x*z, x)",
    "collect(2*a*x + 3*a*x, a*x)",
    "collect(x**2 - 1 + x*(a + b), x)",
]


def run(M, c):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        a=M.Symbol("a"),
        b=M.Symbol("b"),
        c=M.Symbol("c"),
        d=M.Symbol("d"),
        f=M.Function("f"),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, dict):
        return repr([(M.srepr(k), M.srepr(w)) for k, w in v.items()])
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
