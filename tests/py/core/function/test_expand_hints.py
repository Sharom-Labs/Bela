"""The force, factor, frac, numer, denom and modulus hints of expand,
expand_log and fraction against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "expand_power_base((x*y)**z)",
    "(x**(y + z)).expand()",
    "expand_log(log(x*y), force=True)",
    "expand_log(log(x**2), force=True)",
    "expand_log(log(8))",
    "expand_log(log(2*x*y)/log(2), force=True)",
    "expand_log(log(24)/log(2))",
    "expand_log(log(1000)/log(10))",
    "expand_log(log(42*x)/log(6))",
    "expand_log(log(36)/log(6))",
    "expand_log(log(x*(y + z)), force=True)",
    "expand_log(log(p*q))",
    "expand_log(log(8)*log(3)/log(2))",
    "expand_log(log(2**x)/log(2))",
    "((x + y)**3).expand(modulus=2)",
    "expand((3*x + 7*y)**2, modulus=5)",
    "expand(x/2 + 3, modulus=2)",
    "expand(log(x**2*y), log=True, force=True)",
    "expand(2**(x + 1), force=True)",
    "expand((2*x)**y, power_base=True, force=True)",
    "expand(log(6), factor=True)",
    "expand(log(18*x), factor=True, force=True)",
    "expand(x, modulus=0)",
    "expand(x, modulus=2.5)",
    "fraction(x/y)",
    "fraction((x + 1)/(2*y))",
    "fraction(exp(-x)*x)",
    "fraction(exp(-x)*x, exact=True)",
    "fraction(Rational(3, 4)*x)",
]


def run(M, c):
    ns = public(M, "__")
    ns.update({k: M.Symbol(k) for k in "xyz"})
    ns.update(p=M.Symbol("p", positive=True), q=M.Symbol("q", positive=True))
    try:
        r = eval(c, ns)
        return [M.srepr(t) for t in r] if isinstance(r, tuple) else M.srepr(r)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


# Fast paths: products of polynomials in symbols distributed as monomials,
# monomials skipped by the ``mul`` hint, perfect-power valuations of huge
# integers (results by ``srepr`` and argument order, errors by name).
DISTRIBUTION_CASES = [
    "expand((x + 2*y - 3)*(x**2 - y/2 + z)*(z - 1))",
    "expand((x + y)**3*(x - y)**2)",
    "expand((x/2 + Rational(5, 3))*(y**2 - x*y + 7)*(x - 1))",
    "expand((x + y)*(x - y) - x**2)",
    "expand((x + y)*(x - y) + y**2)",
    "expand(2*(a + b)*(a - b)*n)",
    "expand((d0 + x)*(d0 - x)*(x**2 + d1))",
    "expand((x + sqrt(2))*(x - y)*(y + 1))",
    "expand((x + 1.5)*(x - y)*(y + 1))",
    "expand((x + y)*(x - 1)/(x + 1))",
    "expand(x*y*(x + 1)*(y + 2) + 3*x**2*y)",
    "expand_mul((x + 1)*(y - 2)*(z + 3))",
    "expand_log(log(10**300), force=True)",
    "expand_log(log(2**120*3**60*7**30), force=True)",
    "expand_log(log(6**720*11**6), force=True)",
    "expand_log(log(2**64*3**63), force=True)",
]


def run_with_args(M, src):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        a=M.Symbol("a", positive=True),
        b=M.Symbol("b"),
        n=M.Symbol("n", integer=True),
        d0=M.Symbol("d0"),
        d1=M.Symbol("d1"),
    )
    try:
        v = eval(src, ns)
        if isinstance(v, M.Basic):
            return M.srepr(v) + " " + str(v.args)
        return f"{type(v).__name__} {v!r}"
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", DISTRIBUTION_CASES)
def test_expand_fast_paths_as_sympy(src):
    assert run_with_args(sympy_bela, src) == run_with_args(sympy, src)
