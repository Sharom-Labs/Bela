"""apart against SymPy."""

import importlib
import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "apart(1/(x**2-1), x)",
    "apart((x+1)/(x**2*(x-1)), x)",
    "apart(1/(x**2-a**2), x)",
    "apart(x**3/(x**2+1), x)",
    "apart(1/((x-1)**2*(x+2)), x)",
    "apart((2*x+3)/(x**3+x), x)",
    "apart(1/(x**2+a*x+b), x)",
    "apart(1/(x*(x+a)), x)",
    "apart(1/(x**2-1))",
    "apart(x/(x**2-3*x+2), x)",
    "apart((x**4+1)/(x**3-x), x)",
    "apart(1/(x**3+1), x)",
    "apart(1/(x**4-1), x)",
    "apart((3*x**2+2*x-1)/((x+1)*(x-2)*(x+3)), x)",
    "apart(x**2/(x-1)**3, x)",
    "apart(1/(2*x**2+3*x+1), x)",
    "apart(Rational(1,3)/(x**2-4), x)",
    "apart((x+y)/(x**2-1), x)",
    "apart(1/((x+y)*(x-1)), x)",
    "apart(5, x)",
    "apart(x, x)",
    "apart(x**2 + 1, x)",
    "apart(1/x, x)",
    "apart(1/(x+1), x)",
    "apart((x**2+1)/(x+1), x)",
    "apart(1/(x**2+1), x)",
    "apart(1/(x**2-2), x)",
    "apart(1/(x**2+x+1)**2, x)",
    "apart(1/(x*(x+1)*(x+2)*(x+3)), x)",
    "apart((x**2+x+1)/(x**5-x**4), x)",
    "apart(1/((x-a)*(x-b)), x)",
    "apart(1.0/(x**2-1), x)",
    "apart(x)",
    "apart(1/(x**2-1) + 1/x, x)",
    "apart((x**3 - 2*x)/(x**2 - 2*x + 1), x)",
    "apart(1/(x**6 - 1), x)",
    "apart(2*x/(x**2 - 4*x + 3), x)",
    "apart(I/(x**2+1), x)",
]

CASES += [
    "apart(1/(x**2-y**2))",
    "apart(1/(x**2-sqrt(2)), x)",
    "apart(1/(x**2-1), x, full=True)",
    "apart(x/((x - 2)*(x + I)))",
    "apart(1/(x**2 - 2), x, extension=sqrt(2))",
    "apart(1/(x**2 - 2), x, domain=QQ)",
    "apart(1/(x**4 - 4), x, extension=[sqrt(2), I])",
    "apart([1/(x**2 - 1), 1/(x*(x + 1))], x)",
    "apart(1/(x**2 - 1), x, frac=True)",
    # parallel_poly_from_expr expands twice (_parallel_poly_from_expr and
    # _parallel_dict_from_expr): the second expansion splits p**-oo out.
    (
        "apart(((cos(y)*Symbol('p', positive=True)**3)**(beta(a, -1) + Symbol('k', integer=True) - oo))"
        "**sqrt(Symbol('p', positive=True)/100 + EulerGamma + I), x)"
    ),
    "apart(((x*Symbol('p', positive=True)**3)**(Symbol('k', integer=True) - oo))**sqrt(Symbol('p', positive=True) + I), x)",
    "apart((Symbol('p', positive=True)**3*cos(y))**(Symbol('k', integer=True) - oo)/(x + 1), x)",
    "parallel_poly_from_expr([((cos(y)*Symbol('p', positive=True)**3)**(b - oo))**sqrt(Symbol('p', positive=True) + I), x], x)[0]",
]

# Results with dummies, compared as strings.
STR_CASES = [
    "apart(1/(x**2 + 1), full=True)",
    "apart(1/(x**3 + x + 1), full=True)",
    "apart(1/(x**5 + 1), full=True)",
    "apart(1/((x**2 + 1)**2*(x - 1)), full=True)",
    "apart((x**2 + 2)/(x**3 - 2)**2, x, full=True)",
    "apart_list(x)",
]


def run(M, c, as_str=False):
    ns = public(M)
    ns["x"], ns["y"], ns["a"], ns["b"] = M.symbols("x y a b")
    pf = importlib.import_module(M.__name__ + ".polys.partfrac")
    names = ("apart_list", "assemble_partfrac_list", "apart_undetermined_coeffs")
    ns.update({k: getattr(pf, k) for k in names})
    ns["numbered_symbols"] = lambda p: (M.Symbol(f"{p}{i}") for i in itertools.count())
    try:
        r = eval(c, ns)
        return str(r) if as_str else M.srepr(r)
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("src", STR_CASES)
def test_str_same_as_sympy(src):
    assert run(sympy_bela, src, True) == run(sympy, src, True)


# Finite polynomial distribution does not extend to signed infinity.
@pytest.mark.parametrize("full", [False, True])
@pytest.mark.parametrize("sign", [-1, 1])
def test_apart_keeps_factored_infinite_numerator(full, sign):
    x = sympy_bela.Symbol("x")
    infinity = sign * sympy_bela.oo
    original = (x + 2) * (x + infinity)
    result = sympy_bela.apart(original, x, full=full)
    assert result == original
    assert result.subs(x, -1) == infinity
    assert sympy_bela.apart((x + 2) * (x + 3), x, full=full) == x**2 + 5 * x + 6


def test_apart_preserves_signed_infinity_with_symbolic_parameters():
    x, y = sympy_bela.symbols("x y")
    p = sympy_bela.Symbol("p", positive=True)
    k = sympy_bela.Symbol("k", integer=True)
    source = (p + k + x) * sympy_bela.Abs(sympy_bela.sin(y)) * (sympy_bela.oo - k - x)
    point = {p: 2, k: -2, x: 1, y: sympy_bela.pi / 2}
    assert source.subs(point, simultaneous=True) == sympy_bela.oo
    assert sympy_bela.apart(source).subs(point, simultaneous=True) == sympy_bela.oo


@pytest.mark.parametrize("scale", [5, 6])
def test_apart_keeps_a_standalone_signed_infinity_factor(scale):
    # SymPy 1.14 distributes here: its apart(original, x).subs(y, 1) is nan.
    x, y = sympy_bela.symbols("x y")
    original = scale * (y + sympy_bela.Float("-2.5", 5)) * (sympy_bela.Rational(1, 3) * -sympy_bela.oo)
    assert sympy_bela.apart(original, x) == original
    assert original.subs(y, 1) == sympy_bela.oo
