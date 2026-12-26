"""``roots`` against SymPy's: the same roots in the same order, with the
same multiplicities."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from quartic_display_adoptions import ROOTS_SOURCE, assert_roots_adoption, roots_display

CASES = [
    "roots(x - 3)",
    "roots(2*x + 1)",
    "roots(x**2 - 1)",
    "roots(x**2 + 1)",
    "roots(x**2 - 2)",
    "roots(x**2 + x + 1)",
    "roots(x**2 - 3*x + 2)",
    "roots(2*x**2 + 3*x - 1)",
    "roots(x**2 - 2*x + 1)",
    "roots(x**3 - 1)",
    "roots(x**3 + 1)",
    "roots(x**3 - 2)",
    "roots(x**4 - 1)",
    "roots(x**4 + 1)",
    "roots(x**5 - 1)",
    "roots(x**6 - 1)",
    "roots(x**3 - 6*x**2 + 11*x - 6)",
    "roots(x**3 - x - 1)",
    "roots(x**3 + x + 1)",
    "roots(x**3 - 3*x + 1)",
    "roots(x**4 - 10*x**2 + 1)",
    "roots(x**4 + x**2 + 1)",
    "roots(x**4 - 5*x**2 + 6)",
    "roots(x**4 + x + 1)",
    "roots(x**4 - 4*x**3 + 6*x**2 - 4*x + 1)",
    "roots(x**4 + 4*x**3 + 6*x**2 + 4*x - 3)",
    "roots(x**3)",
    "roots(x**2*(x - 1))",
    "roots(x**5 + 512*x + 1024)",
    "roots(x**2 - a**2, x)",
    "roots(x**2 + a*x + b, x)",
    "roots(a*x + b, x)",
    "roots(x**2 - 2*a*x + a**2, x)",
    "roots(x**3 - a, x)",
    "roots(x**2 + 1, multiple=True)",
    "roots(x**3 - 1, multiple=True)",
    "roots(x**2 - 1, filter='Z')",
    "roots(x**4 - 1, filter='R')",
    "roots(x**4 - 1, filter='I')",
    "roots(x**2 - 2, filter='Q')",
    "roots([1, 0, -1])",
    "roots([1, -3, 2])",
    "roots([1, a, b])",
    "roots(Poly(x**2 - 4, x))",
    "roots(3)",
    "roots(x**8 - 1)",
    "roots(x**4 + x**3 + x**2 + x + 1)",
    "roots(x**6 + x**3 + 1)",
    "roots(x**2 + 2*x + 3)",
    "roots((x - 1)**3*(x + 2)**2)",
    "roots(x**3 - 3*x**2 + 3*x - 1)",
    "roots(x**3 - 2*x + 4)",
    "roots(x**3 + 2*x**2 - 5*x - 6)",
    "roots(x**4 - 2*x**2 - 3)",
    "roots(x**2/2 + x/3 + 1)",
    "roots(x**6 - 2*x**3 + 1)",
    "roots(x**7 - 1)",
    "roots(x**12 - 1)",
    "roots(x**3 + 3*x**2 + 3*x + 2)",
    "roots(x**4 + 2*x**3 - x - 2)",
    "roots(x**4 - x**3 - x + 1)",
    "roots(x**2*y - y, x)",
    "roots(x**2 + y**2, x)",
    "roots(x**3 - y**3, x)",
    "roots(x**2 + x*y - 2*y**2, x)",
    "roots(x**3 + x, trig=True)",
    "roots(x**3 - 3*x + 1, trig=True)",
    "roots(x**3 - 7*x + 6, cubics=False)",
    "roots(x**3 - 2, cubics=False)",
    "roots(x**4 + 2, quartics=False)",
    "roots(x**5 - x - 1)",
    "roots(x**5 - x - 1, strict=True)",
    "roots(cos(y)*x**2 - 1, x)",
    "roots(x**2 - 4*x + 4)",
    "roots(4*x**4 - 1)",
    "roots(x**4 + 4)",
    "roots(x**3 + 8)",
    "roots(x**9 - 1)",
    "roots((x**2 + 1)**2)",
    "roots(x**2 + 2*sqrt(2)*x + 2)",
    "roots(x**2 - sqrt(3))",
]
CASES += [
    "nroots(x**2 - 2)",
    "nroots(x**3 - 2)",
    "nroots(x**2 + 1)",
    "nroots(x**4 - x - 1)",
    "nroots(x**5 - x - 1)",
    "nroots(x**2 - 3*x + 2)",
    "nroots(x**3 - x)",
    "nroots(x**2/3 + x - Rational(1,7))",
    "nroots(x**6 + 3*x**5 - 2*x + 7)",
    "nroots(x**2 - 2, n=30)",
    "nroots(x**3 + 1, n=5)",
    "nroots(x - 1)",
    "nroots(x**10 - 1)",
    "nroots(1.5*x**2 - 2.25)",
    "nroots(x**2 + I)",
    "nroots(x**2 - sqrt(2))",
    "nroots(x**3 + pi*x - E)",
    "nroots(x**2 + 2.0*I*x - 1)",
    "nroots(x**8 + 3*x**3 - 1)",
    "nroots(x**4 + 1)",
    "nroots(x**2)",
    "nroots(3)",
    "nroots(x*y - 1)",
    "roots(1.5*x - 1)",
    "roots(x**2 - 2.0)",
    "roots(x**3 - 1.0*x + 0.5)",
    "Poly(x**3 - 2, x).nroots()",
    "nroots(2*x**20 - x**7 + 5)",
    "nroots(x**2 - 1e-20)",
    "roots(x**2 + I)",
    "roots(x**2 - I*x)",
    "roots(x**2 - sqrt(2)*x - 1)",
    "roots(x**2 - pi)",
    "roots(sqrt(3)*x - 1)",
    "roots(x**5 - x + 1, quintics=True)",
    "roots(x**5 + x**3 + 1, quintics=True)",
    "roots(x**3*sqrt(2) + x - 1)",
    "roots(x**3 + sqrt(2)*x**2 - 2*x - 2*sqrt(2))",
    # the radicals of a solvable quintic
    "roots(x**5 - 5*x + 12, quintics=True)",
    "roots(x**5 + 15*x + 12, quintics=True)",
    "roots(x**5 + 20*x + 32, quintics=True)",
    "roots(x**5 - 110*x**3 - 55*x**2 + 2310*x + 979, quintics=True)",
    "roots_quintic(Poly(x**5 - 2))",
    "roots_quintic(Poly((x/2 + 1)**5 - 5*(x/2 + 1) + 12))",
    "roots_quintic(Poly(2*x**5 + 3*x + 1))",
]


def run(M, c):
    from importlib import import_module

    ns = public(M)
    polyroots = import_module(M.__name__ + ".polys.polyroots")
    ns["roots_quintic"] = polyroots.roots_quintic
    ns["x"], ns["y"], ns["a"], ns["b"] = M.symbols("x y a b")
    try:
        r = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))
    if isinstance(r, dict):
        return ("dict", [(M.srepr(k), v) for k, v in r.items()])
    if isinstance(r, list):
        return ("list", [M.srepr(k) for k in r])
    return M.srepr(r)


def sympy_error(r):
    return isinstance(r, tuple) and r[:1] == ("error",)


# Reviewed #28189 finite-cyclotomic neighbor. Full ordered literals from real
# 1.14 and pin, NOT captured native results. Independent ninth-root-of-unity
# residual/distinctness certificates live in test_roots_binomial.py.
_CYCLOTOMIC_9 = {
    "old": [
        "cos(2*pi/9) - I*sin(2*pi/9)",
        "-sqrt(3)*sin(2*pi/9)/2 - cos(2*pi/9)/2 - sqrt(3)*I*cos(2*pi/9)/2 + I*sin(2*pi/9)/2",
        "-cos(2*pi/9)/2 + sqrt(3)*sin(2*pi/9)/2 + I*sin(2*pi/9)/2 + sqrt(3)*I*cos(2*pi/9)/2",
        "cos(2*pi/9) + I*sin(2*pi/9)",
        "-cos(2*pi/9)/2 + sqrt(3)*sin(2*pi/9)/2 - sqrt(3)*I*cos(2*pi/9)/2 - I*sin(2*pi/9)/2",
        "-sqrt(3)*sin(2*pi/9)/2 - cos(2*pi/9)/2 - I*sin(2*pi/9)/2 + sqrt(3)*I*cos(2*pi/9)/2",
    ],
    "adopted": [
        "-sqrt(3)*cos(pi/18)/2 - sin(pi/18)/2 - I*cos(pi/18)/2 + sqrt(3)*I*sin(pi/18)/2",
        "-sin(pi/18)/2 + sqrt(3)*cos(pi/18)/2 - I*cos(pi/18)/2 - sqrt(3)*I*sin(pi/18)/2",
        "sin(pi/18) + I*cos(pi/18)",
        "-sin(pi/18)/2 + sqrt(3)*cos(pi/18)/2 + sqrt(3)*I*sin(pi/18)/2 + I*cos(pi/18)/2",
        "sin(pi/18) - I*cos(pi/18)",
        "-sqrt(3)*cos(pi/18)/2 - sin(pi/18)/2 - sqrt(3)*I*sin(pi/18)/2 + I*cos(pi/18)/2",
    ],
}


def _cyclotomic_9_literal(which):
    namespace = public(sympy)
    return "dict", [
        (sympy.srepr(eval(source, namespace)), 1) for source in _CYCLOTOMIC_9[which]
    ]


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    got = sympy_reference.measure("sympy_bela", src, lambda: run(sympy_bela, src))
    expected = sympy_reference.expected_value(src, lambda: run(sympy, src), sympy_error)
    if src == "roots(x**6 + x**3 + 1)":
        assert expected == _cyclotomic_9_literal("old")
        assert got == _cyclotomic_9_literal("adopted")
    elif src == ROOTS_SOURCE:
        assert expected == roots_display(legacy=True)
        assert_roots_adoption(got)
    else:
        assert got == expected


def test_sparse_parameter_powers_require_a_consistent_root_scale():
    s = sympy_bela
    x, y = s.symbols("x y")
    polynomial = y**3 - x * y + x**3
    roots = s.roots(polynomial, y)
    assert sum(roots.values()) == 3
    for parameter in (2, 3, -2):
        for answer in roots:
            value = complex(answer.subs(x, parameter).evalf(25))
            assert abs(value**3 - parameter * value + parameter**3) < 1e-11
