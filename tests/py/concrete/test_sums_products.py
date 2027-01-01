"""Sum, Product, summation, product, Gosper's algorithm and harmonic
numbers, against SymPy (srepr of each result).

Cases from sympy/concrete/tests/test_sums_products.py, test_products.py
and test_gosper.py, plus simplification, derivatives, substitution,
printing and assumptions of sums and products.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from _native_case_types import E
from module_namespace import public

from just.capi.gen_capi_native_tests import call


def namespace(M, mode):
    ns = public(M, "__")
    gosper = importlib.import_module(f"{M.__name__}.concrete.gosper")
    simplify = importlib.import_module(f"{M.__name__}.simplify.simplify")
    ns.update(
        gosper_normal=gosper.gosper_normal,
        gosper_sum=gosper.gosper_sum,
        gosper_term=gosper.gosper_term,
        hypersimp=simplify.hypersimp,
        hypersimilar=simplify.hypersimilar,
    )
    S = M.Symbol
    if mode == "sp":
        # sympy/concrete/tests/test_sums_products.py
        ns.update({k: S(k) for k in "abcdkmxyz"})
        ns.update({k: S(k, integer=True) for k in ["n", "i", "j", "l", "u", "v", "w"]})
        ns.update(f=M.Function("f"), g=M.Function("g"))
    elif mode == "pr":
        # sympy/concrete/tests/test_products.py
        ns.update({k: S(k, integer=True) for k in "akmnx"})
        ns.update({k: S(k) for k in "bcdyz"})
        ns.update(f=M.Function("f"))
    elif mode == "go":
        # sympy/concrete/tests/test_gosper.py
        ns.update({k: S(k) for k in "abcdjkmnrxyz"})
    elif mode == "fz":
        ns.update({k: S(k) for k in "xyz"})
        ns.update(i=S("i", integer=True), j=S("j"), n=S("n", integer=True))
        ns.update(m=S("m", integer=True, positive=True), p=S("p", positive=True))
        ns.update(f=M.Function("f"))
    else:
        ns.update({k: S(k) for k in "xyzabcstw"})
        ns.update({k: S(k, integer=True) for k in "nkmijlp"})
        ns.update(q=S("q", positive=True), r=S("r", integer=True, positive=True))
        ns.update(f=M.Function("f"), g=M.Function("g"))
    return ns


NS = {}


def run(M, mode, c):
    ns = NS.setdefault((M.__name__, mode), namespace(M, mode))
    try:
        r = eval(c, dict(ns))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"
    if isinstance(r, (bool, type(None), int, str)):
        return repr(r)
    return M.srepr(r)


SP_CASES = [
    "Sum(1/(n**3 - 1), (n, -oo, -2)).doit()",
    "Sum(a**-i/(a - b), (i, 0, n)).doit()",
    "Sum((b*a**i - c*a**i)**-2, (i, 0, n)).doit()",
    "Sum(1/x**2,(x, 0, b)).doit()",
    "Sum(1/(x - b)**2,(x, 0, b-1)).doit()",
]


SP_HELD_FINITE_SUMS = [
    "summation(binomial(m, k), (k, 0, m))",
]


PR_CASES = [
    "Product(x, (x, 0, 3)).reverse_order(0)",
    "Product(x, (x, 1, 2)).reverse_order(0)",
    "Product(x, (x, 1, 3)).reverse_order(0)",
    "Product(x, (x, 1, a)).reverse_order(0)",
    "Product(x, (x, a, 5)).reverse_order(0)",
    "Product(x, (x, a, b)).reverse_order(0)",
    "Product(x, (x, a, b)).reverse_order(x)",
    "product(1 + 1/n**Rational(2, 3), (n, 1, oo))",
    "diff(Product(x, (y, 1, z)), x).as_dummy()",
    "diff(Product(x, (y, 1, z)), x).doit()",
    "diff(Product(x, (y, x, z)), x)",
]


PR_UNSUPPORTED = []


GO_CASES = [
    "gosper_sum(binomial(2*k, k)/4**k, (k, 0, n))",
    "gosper_sum((1 + 2*n)*binomial(2*n, n)/4**n, (n, 0, n))",
    "gosper_sum((1 + 2*n)*(3 + 2*n)*binomial(2*n, n)/(3*4**n), (n, 0, n))",
    "gosper_sum((1 + 2*n)*(3 + 2*n)*(5 + 2*n)*binomial(2*n, n)/(15*4**n), (n, 0, n))",
    "gosper_sum(n**4, (n, 0, m))",
    "gosper_sum(n**3*2**n, (n, 0, m))",
    "gosper_sum(n**4*4**n/binomial(2*n, n), (n, 0, m))",
    "gosper_sum(factorial(3*n)/(factorial(n)*factorial(n + 1)*factorial(n + 2)*27**n), (n, 0, m))",
    "gosper_sum(binomial(2*n, n)**2/((n + 1)*4**(2*n)), (n, 0, m))",
    "gosper_sum((4*n - 1)*binomial(2*n, n)**2/((2*n - 1)**2*4**(2*n)), (n, 0, m))",
    "gosper_sum(n*factorial(n - S.Half)**2/factorial(n + 1)**2, (n, 0, m))",
    "gosper_sum(n**2*a**n, (n, 0, m))",
    "gosper_sum((n - r/2)*binomial(r, n), (n, 0, m))",
    "gosper_sum(factorial(n - 1)**2/(factorial(n - x)*factorial(n + x)), (n, 1, m))",
    "gosper_sum(1/n**4, (n, 1, m))",
    "gosper_sum((6*n + 3)/(4*n**4 + 8*n**3 + 8*n**2 + 4*n + 3), (n, 1, m))",
    "gosper_sum(2**n*(n**2 - 2*n - 1)/(n**2*(n + 1)**2), (n, 1, m - 1))",
    "gosper_sum(n**2*4**n/((n + 1)*(n + 2)), (n, 1, m))",
    "gosper_sum(2**n/(n + 1), (n, 0, m - 1))",
    "gosper_sum(4*(n - 1)*(n**2 - 2*n - 1)/(n**2*(n + 1)**2*(n - 2)**2*(n - 3)**2), (n, 4, m))",
    "gosper_sum((n**4 - 14*n**2 - 24*n - 9)*2**n/(n**2*(n + 1)**2*(n + 2)**2*(n + 3)**2), (n, 1, m))",
    "hypersimp(factorial(k), k)",
    "hypersimp(binomial(n, k), k)",
    "hypersimp(2**k/factorial(k)**2, k)",
    "hypersimp(sin(k), k)",
    "hypersimp(k**3 + k, k)",
    "hypersimp(gamma(2*k + 1)/gamma(k), k)",
    "hypersimilar(factorial(k), factorial(k + 3), k)",
    "hypersimilar(factorial(k), 2**k, k)",
    "gosper_sum(n*(n + a + b)*a**n*b**n/(factorial(n + a)*factorial(n + b)), (n, 0, m))",
    "gosper_sum(1/(n**2 + sqrt(5)*n - 1), (n, 0, m))",
]


GO_UNSUPPORTED = []


DEFAULT_CASES = [
    "simplify(Sum(x*i, (i, 1, n)))",
    "simplify(Sum(x*i + y, (i, 1, n)))",
    "simplify(Sum(x, (i, 1, n)) + Sum(y, (i, 1, n)))",
    "simplify(Sum(i, (i, 1, n)) + Sum(i, (i, n + 1, m)))",
    "simplify(Sum(i**2, (i, 0, n)) - Sum(i**2, (i, 0, n)))",
    "simplify(2*Sum(x*i, (i, 1, n)) + Sum(i, (i, 1, n)))",
    "simplify(Sum(x*i, (i, 1, n))*y + Sum(y*i, (i, 1, n)))",
    "simplify(Product(i, (i, 1, n))*Product(i, (i, n + 1, m)))",
    "simplify(Product(x*i, (i, 1, n))*Product(y*i, (i, 1, n)))",
    "simplify(Product(x, (i, 1, n)))",
    "simplify(Sum(sin(x)**2 + cos(x)**2, (i, 1, n)))",
    "simplify(Sum((x + 1)**2 - x**2, (i, 1, n)))",
    "simplify(x + Sum(i, (i, 1, n)))",
    "simplify(Sum(i, (i, 1, n)) - n*(n+1)/2)",
    "Sum(x*i, (i, 1, n)).simplify()",
    "Product(i**2, (i, 1, n)).simplify()",
    "simplify(Sum(i*x**2 + i*x, (i, 1, n)))",
    "simplify(Sum(f(i), (i, 1, n)) + Sum(f(i), (i, n+1, 2*n)))",
    "simplify(Sum(f(i), (i, 1, n)) + Sum(f(i), (i, 1, n)))",
    "simplify(Sum(f(i)*x, (i, 1, n)) + Sum(f(i)*y, (i, 1, n)))",
    "factor_terms(Sum(x*i + x, (i, 1, n)))",
    "factor_terms(Sum(2*x*i, (i, 1, n)))",
    "factor(Sum(2*x*i, (i, 1, n)))",
    "factor(Sum(x*i + x*i**2, (i, 1, n), (j, 1, m)))",
    "expand(Sum(x*(i + 1), (i, 1, n)))",
    "expand(Sum((i + 1)**2, (i, 1, oo)))",
    "Sum(x*(i + 1), (i, 1, n)).expand()",
    "(x*Sum(i, (i, 1, n))).expand()",
    "diff(Sum(x*i, (i, 1, n)), x)",
    "diff(Sum(x**i, (i, 1, n)), x)",
    "diff(Sum(x*i, (i, 1, x)), x)",
    "diff(Product(x*i, (i, 1, n)), x).as_dummy()",
    "diff(Sum(x*i, (i, 1, n)), n)",
    "Sum(x*i, (i, 1, n)).diff(x, 2)",
    "Sum(i*x, (i, 1, n)).subs(x, 2)",
    "Sum(i*x, (i, 1, n)).subs(n, 5)",
    "Sum(i*x, (i, 1, n)).subs(i, 5)",
    "Sum(i*x, (i, 1, n)).subs(n, 5).doit()",
    "Sum(f(i), (i, 1, n)).subs(f(i), i**2)",
    "Sum(i*x, (i, 1, n)).xreplace({i: x})",
    "Sum(i*x, (i, 1, n)).xreplace({x: y})",
    "Sum(x, (x, 1, n)).subs(x, y)",
    "Sum(x*y, (x, 1, y)).subs(y, 3)",
    "Sum(x*y, (x, 1, y), (y, 1, 3)).subs(y, 3)",
    "Sum(i, (i, 1, n)).free_symbols == {n}",
    "Sum(i, (i, 1, 2)).is_number",
    "Sum(x, (i, 1, 2)).is_number",
    "Sum(i, (i, 1, n)).is_zero",
    "Sum(0, (i, 1, n)).is_zero",
    "Sum(i, (i, 1, 0)).is_zero",
    "Sum(i**2, (i, 1, n)).is_positive",
    "Sum(q, (i, 1, 3)).is_positive",
    "Sum(q, (i, 1, m)).is_positive",
    "Sum(q, (i, 1, m)).is_finite",
    "Sum(1/i, (i, 1, oo)).is_finite",
    "Product(q, (i, 1, m)).is_positive",
    "Product(q, (i, 1, m)).is_zero",
    "Product(i, (i, 1, n)).is_zero",
    "Product(0, (i, 1, n)).is_zero",
    "Sum(x, (i, 1, n)).has_finite_limits",
    "Sum(x, (i, 1, oo)).has_finite_limits",
    "Sum(x, (i, 1, n)).has_reversed_limits",
    "Sum(x, (i, 3, 1)).has_reversed_limits",
    "Sum(x, (i, 3, 2)).has_empty_sequence",
    "Sum(x, (i, n, n - 1)).has_empty_sequence",
    "Sum(x, (i, 1, n)).has_empty_sequence",
    "Sum(x*i, (i, 1, n)).change_index(i, i + 1)",
    "Sum(x*i, (i, 1, n)).change_index(i, -i)",
    "Sum(x*i, (i, 1, n)).change_index(i, 2*i)",
    "Sum(x*i, (i, 1, n)).change_index(i, i + 3, j)",
    "Sum(x*i*j, (i, 1, n), (j, 1, m)).reorder((i, j))",
    "Sum(x*i*j, (i, 1, n), (j, 1, m)).reorder((0, 1))",
    "Sum(x*i, (i, 1, n)).reverse_order(i)",
    "Sum(x*i, (i, 1, n)).reverse_order(0)",
    "Product(x*i, (i, 1, n)).reverse_order(i)",
    "Sum(x*i*j, (i, 1, n), (j, 1, m)).index(j)",
    "Sum(x*i*j, (i, 1, j), (j, 1, m)).reorder((i, j))",
    "str(Sum(x*i, (i, 1, n), (j, 1, m)))",
    "str(Product(x*i, (i, 1, n)))",
    "str(x*Sum(i, (i, 1, n)) + 1)",
    "str(Sum(i, (i, 1, n))**2)",
    "str(-Sum(i, (i, 1, n)))",
    "latex(Sum(x*i, (i, 1, n)))",
    "latex(Product(x*i, (i, 1, n)))",
    "latex(Sum(x*i, (i, 1, n), (j, 1, m)))",
    "latex(x*Sum(i, (i, 1, n)))",
    "pretty(Sum(x*i, (i, 1, n)))",
    "pretty(Product(x*i, (i, 1, n)))",
    "pretty(Sum(i**2, (i, 1, oo)) + 1)",
    "Sum(i, (i, 1, n)).function",
    "Product(i, (i, 1, n)).term",
    "Sum(Sum(i*j, (i, 1, n)), (j, 1, m))",
    "Sum(Product(i, (i, 1, j)), (j, 1, m))",
    "Sum(Eq(x, i), (i, 1, n))",
    "Sum(nan, (i, 1, n))",
    "Sum(x, (i, 1))",
    "Sum(x, i)",
    "Sum(x)",
    "Sum(x*y)",
    "Product(x, (i, 1))",
    "Product(x, i)",
    "Sum(x, (1, 2, 3))",
    "Sum(x, (i, 1, None))",
    "Sum(x, (i, None, 1))",
    "Sum(x, [i, 1, n])",
    "Sum(Piecewise((i, i < 3), (0, True)), (i, 1, n))",
    "Sum(Piecewise((i, x < 3), (0, True)), (i, 1, n))",
    "Sum(i*Piecewise((x, x < 3), (0, True)), (i, 1, n))",
    "summation(Piecewise((i, x < 3), (0, True)), (i, 1, n))",
    "Sum(x, (i, 1, n)) == Sum(x, (i, 1, n))",
    "Sum(x, (i, 1, n)) == Sum(x, (j, 1, n))",
    "Sum(i, (i, 1, n)).doit(deep=False)",
    "Sum(Derivative(x**2, x), (i, 1, n)).doit()",
    "Sum(Derivative(x**2, x)*i, (i, 1, n)).doit(deep=False)",
    "Sum(i, (i, 1, 3)).evalf()",
    "Sum(1/i, (i, 1, 10)).evalf()",
    "Sum(1/i, (i, 1, 10)).evalf(30)",
    "Sum(sin(i), (i, 1, 30)).evalf()",
    "Sum(2**-i, (i, 1, 1000)).evalf()",
    "Sum(x**i, (i, 0, 2)).evalf()",
    "Sum(1/i, (i, 1, 10)).n(5)",
    "N(Sum(1/factorial(i), (i, 0, 20)))",
    "Sum(i, (i, 1, n)).evalf()",
    "Sum(i, (i, 1, n)).evalf(subs={n: 3})",
    "Sum(i, (i, 1, 3)).is_comparable",
    "float(Sum(1/i, (i, 1, 10)))",
    "count_ops(Sum(x*i, (i, 1, n)))",
    "count_ops(Product(x*i, (i, 1, n)))",
    "srepr(Sum(x*i, (i, 1, n)).rewrite(Product))",
    "Sum(i, (i, 1, n)).rewrite(Product)",
    "Product(i, (i, 1, n)).rewrite(Sum)",
    "harmonic(n)",
    "harmonic(5)",
    "harmonic(5, 2)",
    "harmonic(n, 1)",
    "harmonic(oo)",
    "harmonic(0)",
    "harmonic(-1)",
    "harmonic(-1, 2)",
    "harmonic(n, 0)",
    "harmonic(n, -2)",
    "harmonic(x).diff(x)",
    "harmonic(x, y).diff(x)",
    "harmonic(S(1)/2)",
    "srepr(harmonic(x, 2))",
]


DEFAULT_UNSUPPORTED = []


FZ_CASES = [
    "summation(i, (i, 1, n))",
    "summation(i**2, (i, 1, n))",
    "summation(i**3, (i, 0, n))",
    "summation(i**4 + 2*i, (i, 1, n))",
    "summation(x*i**2 + y, (i, 1, n))",
    "summation(i, (i, n, 2*n))",
    "summation(i**2, (i, m, n))",
    "summation(i, (i, 1, 100))",
    "summation(i**2, (i, 1, 1000))",
    "summation(2**i, (i, 0, n))",
    "summation(x**i, (i, 0, n))",
    "summation(x**i, (i, 1, n))",
    "summation(2**(3*i + 1), (i, 0, n))",
    "summation(p**(-i), (i, 1, n))",
    "summation(i*2**i, (i, 0, n))",
    "summation(i**2*x**i, (i, 0, n))",
    "summation(1/(i*(i + 1)), (i, 1, n))",
    "summation(1/(i*(i + 2)), (i, 1, n))",
    "summation(1/((2*i + 1)*(2*i + 3)), (i, 0, n))",
    "summation(1/(i**2 - 1), (i, 2, n))",
    "summation(1/i, (i, 1, n))",
    "summation(1/i**2, (i, 1, n))",
    "summation(1/i**3, (i, 2, n))",
    "summation(1/i**2, (i, 1, oo))",
    "summation(1/i**4, (i, 1, oo))",
    "summation(1/i, (i, 1, oo))",
    "summation(i, (i, 1, oo))",
    "summation(i**2, (i, 0, oo))",
    "summation(factorial(i), (i, 0, n))",
    "summation(i*factorial(i), (i, 0, n))",
    "summation((-1)**i*binomial(n, i), (i, 0, n))",
    "summation(cos(i), (i, 0, 3))",
    "summation(x, (i, 1, n))",
    "summation(x, (i, 1, oo))",
    "summation(0, (i, 1, n))",
    "summation(i, (i, 3, 1))",
    "summation(i, (i, n, n - 1))",
    "summation(i, (i, n + 1, n))",
    "summation(i**2, (i, 5, 2))",
    "summation(i, (i, 1, n), (j, 1, m))",
    "summation(i*j, (i, 1, n), (j, 1, m))",
    "summation(i*x, (i, 1, j), (j, 1, m))",
    "summation(exp(i), (i, 0, n))",
    "summation(exp(-i*x), (i, 0, n))",
    "summation(log(i), (i, 1, 3))",
    "summation(sin(i*x), (i, 1, n))",
    "summation(i/(i + 1), (i, 1, n))",
    "summation((-1)**i, (i, 0, n))",
    "summation((-1)**i*i, (i, 0, n))",
    "summation(Piecewise((i, x > 0), (2*i, True)), (i, 1, n))",
    "summation(i*Piecewise((1, x > 0), (2, True)), (i, 1, n))",
    "Sum(i**2, (i, 1, n)).doit()",
    "Sum(Sum(i*j, (i, 1, j)), (j, 1, n)).doit()",
    "Sum(x**i, (i, 0, 4)).doit()",
    "product(i, (i, 1, n))",
    "product(i, (i, 1, 5))",
    "product(2*i, (i, 1, n))",
    "product(x, (i, 1, n))",
    "product(i + x, (i, 1, n))",
    "product(i**2, (i, 1, n))",
    "product(i*(i + 1), (i, 1, n))",
    "product(2**i, (i, 1, n))",
    "product(x**i, (i, 0, n))",
    "product(1 + 1/i, (i, 1, n))",
    "product(i/(i + 1), (i, 1, n))",
    "product(cos(i), (i, 1, n))",
    "product(exp(i), (i, 1, n))",
    "product(i**2 + 1, (i, 1, n))",
    "product(i**2 - 1, (i, 2, n))",
    "product(i, (i, 3, 1))",
    "product(i, (i, 1, n), (j, 1, m))",
    "Product(i, (i, 1, n)).doit()",
    "Product(Product(i, (i, 1, j)), (j, 1, 3)).doit()",
    "Product(x, (i, 1, n)).doit(deep=False)",
    "summation(i**x, (i, 1, n))",
    "summation(1/(i + x), (i, 1, n))",
    "summation(1/(i**2 + 1), (i, 1, n))",
    "summation(1/(i*(i + 1)*(i + 2)), (i, 1, n))",
    "summation((3*i**2 + 3*i + 1)/(i**3*(i + 1)**3), (i, 1, n))",
    "summation(binomial(2*i, i)/4**i, (i, 0, n))",
    "summation(factorial(i)/factorial(i + 2), (i, 0, n))",
    "Sum((x + 1)*(p)**(i), (i, 1, oo)).doit()",
    "summation((-1)**i*binomial(n, i), (i, 1, oo))",
    "Sum((i)*(p)**(2*i), (i, 0, m)).doit()",
    "summation(x**i/factorial(i), (i, 0, oo))",
    "summation(x**i, (i, 0, oo))",
    "summation(x**i, (i, 1, oo))",
    "summation(x**i/i, (i, 1, oo))",
    "summation((-1)**i/(i + 1), (i, 0, oo))",
    "summation(1/factorial(i), (i, 0, oo))",
    "summation(2**(-i), (i, 0, oo))",
    "summation(i*2**(-i), (i, 0, oo))",
    "summation(i**2*2**(-i), (i, 0, oo))",
    "summation(1/(2*i + 1)/(-3)**i, (i, 0, oo))",
    "summation(x**(2*i)/factorial(2*i), (i, 0, oo))",
    "summation((-1)**i*x**(2*i)/factorial(2*i), (i, 0, oo))",
    "summation((-1)**i*x**(2*i+1)/factorial(2*i+1), (i, 0, oo))",
    "summation(x**(2*i+1)/factorial(2*i+1), (i, 0, oo))",
    "summation(x**(2*i+1)/(2*i+1), (i, 0, oo))",
    "summation((-1)**i*x**(2*i+1)/(2*i+1), (i, 0, oo))",
    "summation(1/(i*(i+1)), (i, 1, oo))",
    "summation(1/((2*i+1)*(2*i+3)), (i, 0, oo))",
    "summation((-1)**i/(2*i+1), (i, 0, oo))",
    "summation(1/4**i*binomial(2*i, i), (i, 0, oo))",
    "summation(x**i*binomial(2*i, i), (i, 0, oo))",
    "summation(binomial(2*i, i)/5**i, (i, 0, oo))",
    "summation(1/(i + 1)/2**i, (i, 0, oo))",
    "summation(i/factorial(i), (i, 0, oo))",
    "summation(i**2/factorial(i), (i, 0, oo))",
    "summation(x**i*i, (i, 0, oo))",
    "summation(S(1)/3**i, (i, 2, oo))",
    "summation(3**(-i)*i, (i, 1, oo))",
    "summation(p**i/factorial(i), (i, 1, oo))",
    "summation(1/(i*2**i), (i, 1, oo))",
    "summation(factorial(i)/factorial(i+2), (i, 0, oo))",
    "summation(1/factorial(i + 2), (i, 0, oo))",
    "summation(x**i/factorial(i + 1), (i, 0, oo))",
    "summation((S(1)/2)**i/(i + 2), (i, 0, oo))",
    "summation(1/(i**2 + 3*i + 2), (i, 0, oo))",
    "summation(i/(i**4 + 4), (i, 1, oo))",
    "summation(1/i**2, (i, 1, oo))",
    "summation((x/2)**i, (i, 0, oo))",
    "summation(x**(3*i), (i, 0, oo))",
    "summation((-x)**i/i, (i, 1, oo))",
    "summation(binomial(x, i), (i, 0, oo))",
    "summation(binomial(x, i)*y**i, (i, 0, oo))",
    "summation(rf(x, i)/factorial(i)*y**i, (i, 0, oo))",
    "summation(1/factorial(2*i), (i, 0, oo))",
    "summation(i*x**i, (i, 1, oo))",
    "summation(i**2*x**i, (i, 1, oo))",
    "summation(x**i/(i + 1), (i, 0, oo))",
    "summation(x**i/(2*i + 1), (i, 0, oo))",
    "summation(2**i/factorial(i), (i, 3, oo))",
    "summation(1/(i*(i + 1)*(i + 2)), (i, 1, oo))",
    "summation((2*i + 1)/(i**2*(i + 1)**2), (i, 1, oo))",
    "summation(1/(i**2 - 1/S(4)), (i, 1, oo))",
    "summation(binomial(i, 2), (i, 0, n))",
    "summation(2**i/factorial(i + 1), (i, 0, n))",
    "summation(x**i/factorial(i), (i, 0, n))",
    "summation(1/(2*i + 1)**2, (i, 0, oo))",
    "summation(x**i/factorial(i)**2, (i, 0, oo))",
    "summation(((2)*i**2 + (x)*i**3)/((2*i + 0)*(1*i + S(1)/2)), (i, 1, n))",
    "summation((-1)**i/i**2, (i, 1, oo))",
]


FZ_HELD_FINITE_SUMS = [
    "summation(binomial(n, i), (i, 0, n))",
    "summation(i**2*binomial(n, i), (i, 0, n))",
    "summation(binomial(x, i)*y**i, (i, 0, n))",
    "summation(binomial(n, i)*x**i, (i, 0, n))",
    "summation(i*binomial(n, i), (i, 0, n))",
]

CASES = (
    [("sp", c) for c in SP_CASES]
    + [("pr", c) for c in PR_CASES]
    + [("go", c) for c in GO_CASES]
    + [("default", c) for c in DEFAULT_CASES]
    + [("fz", c) for c in FZ_CASES]
)
UNSUPPORTED = (
    [("pr", c) for c in PR_UNSUPPORTED]
    + [("go", c) for c in GO_UNSUPPORTED]
    + [("default", c) for c in DEFAULT_UNSUPPORTED]
)
HELD_FINITE_SUMS = [("sp", c) for c in SP_HELD_FINITE_SUMS] + [
    ("fz", c) for c in FZ_HELD_FINITE_SUMS
]


# Reviewed #30781: inner Product binders must not capture the outer Sum
# variable after as_dummy. Construct the complete master form without
# invoking 1.14's broken alpha-renamer. The old oracle is pinned below too.
ADOPTED_BOUND_SCOPE_FORMS = {
    ("pr", "diff(Product(x, (y, 1, z)), x).as_dummy()"): (
        "Sum(Product(x, (Symbol('_1'), 1, Symbol('_0')-1))*"
        "Product(x, (Symbol('_1'), Symbol('_0')+1, z)), (Symbol('_0'), 1, z))"
    ),
    ("default", "diff(Product(x*i, (i, 1, n)), x).as_dummy()"): (
        "Sum(Symbol('_0')*Product(x*Symbol('_1'), (Symbol('_1'), 1, Symbol('_0')-1))*"
        "Product(x*Symbol('_1'), (Symbol('_1'), Symbol('_0')+1, n)), (Symbol('_0'), 1, n))"
    ),
}


@pytest.mark.parametrize(("mode", "src"), CASES)
def test_same_as_sympy(mode, src, sympy_reference):
    case = (mode, src)
    expected = sympy_reference.expected(case, lambda: run(sympy, mode, src))
    if case in ADOPTED_BOUND_SCOPE_FORMS:
        corrected = ADOPTED_BOUND_SCOPE_FORMS[case]
        legacy = corrected.replace("Symbol('_1')", "Symbol('_0')")
        assert expected == run(sympy, mode, legacy)
        expected = run(sympy, mode, corrected)
    actual = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, mode, src))
    if src == "Sum(x**i, (i, 0, 2)).evalf()":
        # SymPy compares Abs(x) with a number. Sums with a symbol stay.
        assert expected.startswith("ERR TypeError")
        expected = run(sympy, mode, src.removesuffix(".evalf()"))
    if src == "Product(0, (i, 1, n)).is_zero":
        # Empty for n = 0, and then 1.
        assert expected == run(sympy, mode, "True")
        expected = run(sympy, mode, "None")
    # docs/known-differences/closed-sums-miss-exceptional-parameters.md
    odd_series = {
        "summation(x**(2*i+1)/(2*i+1), (i, 0, oo))": "atanh",
        "summation((-1)**i*x**(2*i+1)/(2*i+1), (i, 0, oo))": "atan",
    }
    if src in odd_series:
        M = sympy_bela
        ns = dict(namespace(M, mode))
        x = ns["x"]
        summary = eval(src, ns)
        original = eval(src.replace("summation(", "Sum(", 1), ns)
        f = getattr(M, odd_series[src])
        assert summary.subs(x, 0) == 0
        assert summary.subs(x, M.S.Half) == f(M.S.Half)
        assert summary.args[-1].expr == original
        boundary = M.S.One if f is M.atan else M.I
        # Alternation / Dirichlet gives convergence at this regular endpoint.
        assert summary.subs(x, boundary) == f(boundary)
        return
    expected = verified_sympy_bugs.replaced(
        ("test_sums_products", mode, src), expected, actual
    )
    assert actual == expected


@pytest.mark.parametrize(("mode", "src"), HELD_FINITE_SUMS)
def test_binomial_sums_keep_the_original_sum_where_no_formula_holds(mode, src):
    ns = dict(namespace(sympy_bela, mode))
    original = eval(src.replace("summation(", "Sum(", 1), ns)
    value = eval(src, ns)
    if value == original:
        return
    # A closed form for the integers from 0 on, and the sum for the others.
    assert isinstance(value, sympy_bela.Piecewise)
    assert value.args[-1].args == (original, True)
    (_, _, stop), = original.limits
    for j in range(6):
        there = value.subs(stop, j).doit()
        assert (there - original.subs(stop, j).doit()).expand() == 0


@pytest.mark.parametrize(("mode", "src"), UNSUPPORTED)
def test_unsupported_raises(mode, src):
    ns = dict(namespace(sympy_bela, mode))
    with pytest.raises(NotImplementedError):
        eval(src, ns)


def test_direct_sum_tracks_the_index_through_repeated_subexpressions():
    from sympy_bela.sympy.concrete.summations import eval_sum_direct

    i = sympy_bela.Symbol("i", integer=True)
    # Two dependent powers share 2**i. The three terms are 1/9, 1/75, and 1/567.
    base = 2**i
    result = eval_sum_direct(
        (base + 1) ** -2 * (base - 1) ** -1, (i, sympy_bela.Integer(1), sympy_bela.Integer(3))
    )
    assert result == sympy_bela.Rational(1789, 14175)


@pytest.mark.parametrize(
    "name", ["eval_sum", "eval_sum_direct", "eval_sum_symbolic", "eval_sum_hyper"]
)
def test_summation_helpers(name):
    def run(lib):
        mod = importlib.import_module(f"{lib.__name__}.concrete.summations")
        x = lib.Symbol("x", integer=True)
        return str(getattr(mod, name)(2 ** (-x), (x, lib.Integer(0), lib.Integer(3))))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "op,args",
    [
        # eval_sum flips a > b to (b + 1, a - 1), the same limits for b = a - 1:
        # SymPy's RecursionError (was a segfault).
        ("eval_sum", [E("x"), E("(x, 1, 0)")]),
        ("eval_sum", [E("x"), E("(x, 3, 1)")]),
        ("Sum.eval_zeta_function", [E("Sum(x, (x, 1, 3))"), E("x"), E("(x, 1, 0)")]),
        # Bounds as the exponent evaluate with `**` (powsimp's `bkey`,
        # `AccumBounds.__rpow__`), and `f0*hyperexpand(h)` and
        # `res1 - res2` are the bounds' operators (was `2**AccumBounds(-3,
        # 1)` kept unevaluated).
        ("eval_sum_hyper", [E("2**-x"), E("(x, 0, cos(oo))")]),
        ("hypersimp", [E("(2**-x).subs(x, x + AccumBounds(0, 2))"), E("x")]),
        # A number as the index: no polynomial shift search (was a
        # PolynomialError, SymPy None).
        ("telescopic", [E("1/x"), E("S(0)"), E("(1, 1, n)")]),
        # `range(dif + 1)`: SymPy's TypeError for a non-Integer count.
        ("eval_sum_direct", [E("x"), E("(x, 0, Float(5e19))")]),
        ("eval_sum_direct", [E("x"), E("(x, 0, Rational(5, 2))")]),
        ("eval_sum_direct", [E("x"), E("(x, 0, y)")]),
        ("eval_sum_direct", [E("x"), E("(x, 3, 1)")]),
    ],
)
def test_catalog_findings(op, args):
    assert call(sympy_bela, op, args, {}) == call(sympy, op, args, {})


@pytest.mark.parametrize(
    "constructor", [sympy_bela.product, lambda f, lim: sympy_bela.Product(f, lim).doit()]
)
def test_product_keeps_principal_power_phase(constructor):
    k, n = sympy_bela.symbols("k n", integer=True, positive=True)
    term = (-k - 1) ** sympy_bela.Rational(3, 2)
    assert constructor(term, (k, 1, n)).subs(n, 2).doit() == -6 * sympy_bela.sqrt(6)


@pytest.mark.parametrize(
    "summation,f,lower,upper",
    [
        # Strings are sympified; ints are passed raw.
        ("Sum(1/(x+1)**2, (x, 1, oo))", "1/(x+1)**2", "1", "oo"),
        ("Sum(1/(x+1)**2, (x, oo, 0))", "1/(x+1)**2", "oo", "0"),
        ("Sum(x, (x, 1, 3))", "x", "1", "3"),
        ("Sum(x, (x, 1, 3))", "x", 1, "oo"),
        ("Sum(x, (x, 1, 3))", "x", "1", 3),
        ("Sum(x, (x, 1, 3))", "x", "x", 3),
        ("Sum(x, (x, 1, 3))", 1, "1", "3"),
        ("Sum(x, (x, 1, 3))", 1, "1", "oo"),
    ],
)
def test_eval_zeta_function(summation, f, lower, upper):
    def result(lib):
        x = lib.Symbol("x")
        convert = lambda t: lib.sympify(t) if isinstance(t, str) else t
        try:
            value = lib.sympify(summation).eval_zeta_function(
                convert(f), (x, convert(lower), convert(upper))
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)
        return "ok", str(value)

    assert result(sympy_bela) == result(sympy)


@pytest.mark.parametrize(
    ("kind", "expected"),
    [("plain", 16), ("square", 70), ("first_moment", 32), ("weighted", 81)],
)
def test_binomial_sum_with_unknown_sign_of_integer_upper_bound(kind, expected):
    n = sympy_bela.Symbol("n", integer=True)
    k, x = sympy_bela.symbols("k x")
    binomial = sympy_bela.binomial(n, k)
    term = {
        "plain": binomial,
        "square": binomial**2,
        "first_moment": k * binomial,
        "weighted": binomial * x**k,
    }[kind]
    held = sympy_bela.Sum(term, (k, 0, n))
    for result in (held.doit(), sympy_bela.summation(term, (k, 0, n))):
        assert result.subs({n: 4, x: 2}).doit() == expected
        assert result.subs({n: -1, x: 2}).doit() == 0


def test_a_product_of_zeros_can_be_empty():
    b, k, n = sympy_bela.symbols("b k n")
    product = sympy_bela.Product
    assert product(0, (k, 1, n)).is_zero is None
    assert product(0, (k, b, n)).is_zero is None
    assert product(0, (k, 1, 3)).is_zero is True
    assert product(0, (k, 1, 0)).is_nonpositive is False
    assert sympy_bela.simplify(product(0, (k, b, n))) == 0 ** (n - b + 1)
