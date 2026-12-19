"""Small Expr methods and protocols against SymPy: as_coeff_exponent,
extract_additively/multiplicatively, default_sort_key of containers,
as_poly of numbers, __format__ and __trunc__."""

import math

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "(3*x**2).as_coeff_exponent(x)",
    "(x + 1).as_coeff_exponent(x)",
    "(E**(5*x)).extract_multiplicatively(E**(3*x))",
    "Pow(2**x, 3, evaluate=False).extract_multiplicatively(2**x)",
    "(x + y + 1).extract_additively(x)",
    "(2*x + 3).extract_additively(x + 1)",
    "(x*y + y).extract_additively(y)",
    "(3*x + 2*y).extract_additively(x + y)",
    "(x + 1).extract_additively(2*x)",
    "sorted([[3], [1, 2]], key=default_sort_key)",
    "sorted([[1, 2], [2, 3], (1,)], key=default_sort_key)",
    "sorted([{1, 2}, {0}], key=default_sort_key)",
    "sorted([(x, 1), (1, x), [x]], key=default_sort_key)",
    "format(Rational(1, 3), '.3f')",
    "math.trunc(pi)",
    "math.trunc(-E)",
    "math.trunc(x)",
    "diff(x**2, x, simplify=False)",
    "(2*Symbol('p', positive=True))._eval_is_extended_positive()",
    "(x*y)._eval_is_extended_negative()",
    "((1 + x)**Symbol('n', integer=True)).taylor_term(3, x)",
]


def run(M, src):
    ns = public(M, "__")
    ns.update({k: M.Symbol(k) for k in "xyz"}, math=math)
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    return repr(r) if isinstance(r, (str, int, list)) or r is None else M.srepr(r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    expected = run(sympy, src)
    # Pinned master fixes __trunc__ to return a builtin int. Preserve the
    # original descriptors and certify the exact reviewed 1.14 outcomes.
    truncation_adoptions = {
        "math.trunc(pi)": ("Integer(3)", "3"),
        "math.trunc(-E)": ("Integer(-2)", "-2"),
    }
    if src in truncation_adoptions:
        old, expected_builtin = truncation_adoptions[src]
        assert expected == old
        expected = expected_builtin
    assert run(sympy_bela, src) == expected


DIFF_CASES = [
    "sign(r).diff(r)",
    "sign(r*I).diff(r)",
    "sign(r**2 + 1).diff(r)",
    "sign(x).diff(x)",
    "sin(x + y*I).as_real_imag(deep=False)",
    "sinh(x).as_real_imag(deep=False)",
    "tanh(2*x).as_real_imag(deep=False)",
    "cos(x*(1 + I)).as_real_imag(deep=False)",
    "cos(x*(1 + I)).as_real_imag()",
]


def run2(M, src):
    ns = public(M, "__")
    ns.update({k: M.Symbol(k) for k in "xyz"}, r=M.Symbol("r", real=True))
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    return [M.srepr(t) for t in r] if isinstance(r, tuple) else M.srepr(r)


@pytest.mark.parametrize("src", DIFF_CASES)
def test_diff_and_real_imag(src):
    assert run2(sympy_bela, src) == run2(sympy, src)


NUMBER_CASES = [
    "S(2).invert(Rational(5, 2))",
    "S(2).invert(x)",
    "mod_inverse(-3, 11)",
    "mod_inverse(3, -11)",
    "mod_inverse(2, 4)",
    "mod_inverse(Rational(1, 2), 3)",
    "mod_inverse(2, Rational(5, 2))",
    "mod_inverse(x, 3)",
    "mod_inverse(3, 1)",
    "invert(x**2 - 1, 2*x - 1)",
    "invert(2, 5)",
    "invert(2, 4)",
    "gcdex(x**2 - 1, 2*x - 1)",
    "half_gcdex(x**2 - 1, 2*x - 1)",
    "gcdex(6, 4)",
    "invert(x, x + 1)",
    "invert(x, x)",
    "Number('inf')",
    "Number('-inf')",
    "Number('+inf')",
    "Number('NaN')",
    "Number('x')",
    "integer_log(17, 4)",
    "integer_log(999, 10)",
    "integer_log(5**20, 5)",
    "Catalan.rewrite(Sum).doit()",
]


def run3(M, src):
    ns = public(M, "__")
    ns.update({k: M.Symbol(k) for k in "xyz"})
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(r, tuple):
        return [M.srepr(t) if not isinstance(t, (int, bool)) else repr(t) for t in r]
    return repr(r) if isinstance(r, (int, bool)) else (type(r).__name__, M.srepr(r))


@pytest.mark.parametrize("src", NUMBER_CASES)
def test_numbers(src):
    assert run3(sympy_bela, src) == run3(sympy, src)


def test_as_powers_dict_mapping_types():
    from collections import defaultdict

    x, y = sympy_bela.symbols("x y")
    d = (x * y**2).as_powers_dict()
    assert isinstance(d, defaultdict)
    assert d[x] == 1 and d[y] == 2
    assert d[sympy_bela.Symbol("missing")] == 0
    assert type((-sympy_bela.oo).as_powers_dict()) is dict


def _poly_result(call):
    try:
        return ("ok", str(call()))
    except Exception as e:  # noqa: BLE001 -- reference exception parity
        return (type(e).__name__, str(e))


@pytest.mark.parametrize(
    "text",
    [
        "x**2+x*y",
        "(x+1)**3",
        "2",
        "sin(x)",
        "x**(-1)",
        "sqrt(2)*x+1",
        "Eq(x**2,1,evaluate=False)",
        "Eq(sin(x),x,evaluate=False)",
    ],
)
@pytest.mark.parametrize("gens", [(), ("x",), ("x", "y")])
@pytest.mark.parametrize("kwargs", [{}, {"expand": False}, {"domain": "QQ"}])
def test_as_poly_gens_and_options(text, gens, kwargs):
    def run(lib):
        e = lib.sympify(text)
        gs = tuple(lib.Symbol(g) for g in gens)
        return _poly_result(lambda: e.as_poly(*gs, **kwargs))

    assert run(sympy_bela) == run(sympy)


def test_explicit_expr_base_method():
    x, y = sympy_bela.symbols("x y")
    expr = 2 * x * y
    assert sympy_bela.Expr.as_ordered_factors(expr) == [expr]
