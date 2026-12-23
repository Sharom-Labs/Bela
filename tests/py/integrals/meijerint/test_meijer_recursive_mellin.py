"""The recursive Mellin transform method of meijerint's _rewrite_single
(mellin_transform with the two-G integrator, then inverse_mellin_transform
through _rewrite_gamma, and the retry with x scaled by a symbol): where it
fails, integrate moves on to manualintegrate; where it works, its G
functions are SymPy's. Against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good
from module_namespace import public

# meijerint_indefinite is None: the Mellin transform has no closed form, or
# its inverse has functions _rewrite_gamma can't read (hyper, polygamma,
# uppergamma); manualintegrate answers.
INTEGRATE = [
    "exp(x)*log(x)",
    "cos(x)*log(x)",
    "cos(x)*log(x, 2)",
    "sin(x)*log(x)",
    "exp(-x)*log(x)",
    "sin(x + 1)/x",
    "cos(x + 1)/x",
    "sin(x + p)/(1 - x)",
    "exp(x)/(x + 1)",
    "exp(x)*(1/(x + 1))",
    "(I + sin(x))/(x - 1)",
    "cos(x**2)**2",
    "cosh(1 + 1/x)",
    "sinh(x**2 + 1)",
    "besselk(0, 2*x*(EulerGamma - pi)/3)",
    # the transform and its inverse both succeed
    "(x/sin(x))**(-2)",
    "sin(x)**2/x**2",
    "sin(1/(2*x))**2",
    "sin(x)*cos(x)/x",
]

REWRITE_SINGLE = [
    "exp(-x)*sin(x)",
    "exp(-x)*cos(x)",
    "exp(x)*cos(2*x)",
    "besselj(1, x)**2",
    "besselj(0, x)*besselj(1, x)",
    "sin(x)**2",
    "cos(x)*sin(x)",
    "exp(-x)*log(x)",
    "exp(x)*log(x)",
    "sin(x)/(x - 1)",
]


def namespace(M):
    ns = public(M)
    ns.update(x=M.Symbol("x"), p=M.Symbol("p"))
    return ns


def integrate(M, src):
    ns = namespace(M)
    try:
        return M.srepr(M.integrate(eval(src, ns), ns["x"]))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


def meijerint(M, src):
    ns = namespace(M)
    mi = __import__(M.__name__ + ".integrals.meijerint", fromlist=["x"])
    try:
        return M.srepr(mi.meijerint_indefinite(eval(src, ns), ns["x"]))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


def rewrite_single(M, src):
    ns = namespace(M)
    mi = __import__(M.__name__ + ".integrals.meijerint", fromlist=["x"])
    try:
        r = mi._rewrite_single(eval(src, ns), ns["x"])
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    if r is None:
        return None
    terms, cond = r
    return [tuple(M.srepr(M.sympify(t)) for t in term) for term in terms], M.srepr(
        M.sympify(cond)
    )


@pytest.mark.parametrize("src", INTEGRATE)
def test_integrate_after_recursive_mellin(src, sympy_reference):
    expected = sympy_reference.expected(src, lambda: integrate(sympy, src))
    actual = sympy_reference.measure(
        "sympy_bela", src, lambda: integrate(sympy_bela, src)
    )
    ns = namespace(sympy_bela)
    assert_same_or_as_good(eval(src, ns), ns["x"], actual, expected)


@pytest.mark.parametrize("src", INTEGRATE)
def test_meijerint_indefinite_recursive_mellin(src, sympy_reference):
    case = "meijerint_indefinite " + src
    expected = sympy_reference.expected(case, lambda: meijerint(sympy, src))
    actual = sympy_reference.measure(
        "sympy_bela", case, lambda: meijerint(sympy_bela, src)
    )
    assert actual == expected


@pytest.mark.parametrize("src", REWRITE_SINGLE)
def test_rewrite_single_recursive_mellin(src, sympy_reference):
    case = "_rewrite_single " + src
    expected = sympy_reference.expected_value(case, lambda: rewrite_single(sympy, src))
    actual = sympy_reference.measure(
        "sympy_bela", case, lambda: rewrite_single(sympy_bela, src)
    )
    assert actual == expected
