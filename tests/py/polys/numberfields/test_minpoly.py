"""minimal_polynomial / minpoly against SymPy (srepr of the results)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    # variants of sympy/polys/numberfields/tests/test_minpoly.py (its verbatim
    # cases are asserted there and guarded in sympy_suite_passing.txt)
    "minimal_polynomial(Rational(-3, 7), x)",
    "minimal_polynomial(1/(1 - 9*sqrt(2) + 7*sqrt(3)), x)",
    "minimal_polynomial(1/sqrt(1 - 9*sqrt(2) + 7*sqrt(3)), x)",
    "minimal_polynomial(sqrt(sqrt(2)/3 + 7) + sqrt(sqrt(sqrt(2)/3 + 7)), x)",
    "minimal_polynomial((sqrt(2)/3 + 7)**Rational(3, 2), x)",
    (
        "minimal_polynomial(S('-1/(800*sqrt(-1/240 + 1/(18000*(-1/17280000 + "
        "sqrt(15)*I/28800000)**(1/3)) + 2*(-1/17280000 + "
        "sqrt(15)*I/28800000)**(1/3)))'), x)"
    ),
    (
        "minimal_polynomial(sqrt(5)*sqrt(I)/(5*sqrt(1 + 125*I)) "
        "+ 25*sqrt(5)/(I**Rational(5,2)*(1 + 125*I)**Rational(3,2)) "
        "+ 3125*sqrt(5)/(I**Rational(11,2)*(1 + 125*I)**Rational(3,2)) "
        "+ 5*I*sqrt(1 - I/125), x)"
    ),
    "minimal_polynomial(1 + sqrt(2) + sqrt(3), x)",
    "minimal_polynomial(1/(1 + sqrt(2) + sqrt(3)), x)",
    "minimal_polynomial((expand((1 + sqrt(2) - 2*sqrt(3) + sqrt(7))**3))**Rational(1, 3), x)",
    "minimal_polynomial(expand((1 + sqrt(2) - 2*sqrt(3) + sqrt(7))**3), x)",
    "minimal_polynomial(S('-sqrt(5)/2 - 1/2 + (-sqrt(5)/2 - 1/2)**2'), x)",
    "minimal_polynomial(((1 + sqrt(2))*sqrt(2) + 1 + sqrt(2))**3, x)",
    "minimal_polynomial(1/(1 + sqrt(2) + sqrt(3)), x, compose=False)",
    "minimal_polynomial(2/(1 + sqrt(2) + sqrt(3)), x, compose=False)",
    "minimal_polynomial(sqrt(2) + sqrt(3), x, compose=False)",
    "minimal_polynomial(sqrt(1 + sqrt(2)), x, compose=False)",
    "minimal_polynomial(pi + sqrt(2), x, compose=False)",
    "minimal_polynomial(GoldenRatio + sqrt(5), x)",
    "minimal_polynomial(sqrt(10**32 + 1)**2*3 - 3*(10**32 + 1), x)",
    "minimal_polynomial(1/sqrt(1 - 9*sqrt(2) + 7*sqrt(3) + Rational(1, 10)**30), x)",
    "minimal_polynomial(expand_multinomial((1 + 5*sqrt(2) + 2*sqrt(3))**3)**Rational(1, 3), x)",
    "minimal_polynomial(Add(*[sqrt(i) for i in range(1, 12)]), x).subs({x: 0})",
    (
        "minimal_polynomial(S('-1/(800*sqrt(-1/240 + 1/(18000*(-1/17280000 + "
        "sqrt(15)*I/28800000)**(1/3)) + 2*(-1/17280000 + sqrt(15)*I/28800000)**(1/3)))') + 3, x)"
    ),
    "minimal_polynomial((5*cos(pi*Rational(2, 7)) - 7)/(9*cos(pi/7) - 5*cos(pi*Rational(3, 7))), x)",
    "minimal_polynomial(exp(-I*pi/5), x)",
    "minimal_polynomial(exp(I*pi*Rational(3, 5)), x)",
    "minimal_polynomial(exp(I*pi*Rational(5, 12)), x)",
    "minimal_polynomial(cos(pi*Rational(2, 11)), x)",
    "minimal_polynomial(cos(pi*Rational(3, 11)), x)",
    "minimal_polynomial(sin(pi*Rational(3, 8)), x)",
    "minimal_polynomial(sin(pi*Rational(1, 12)), x)",
    "minimal_polynomial(cos(pi*Rational(1, 24)), x)",
    "minimal_polynomial(2**Rational(1, 3)*exp(2*I*pi/3), x)",
    (
        "minimal_polynomial(1/(-36000 - 7200*sqrt(5) + (12*sqrt(10)*sqrt(sqrt(5) + 5) + "
        "24*sqrt(10)*sqrt(-sqrt(5) + 5))**2) + 1, x)"
    ),
    "minimal_polynomial(sqrt(1 + 2**Rational(1,3)) + sqrt(1 + 2**Rational(1,4)) + sqrt(2), x).subs({x: 0})",
    "minimal_polynomial(tan(pi/5, evaluate=False), x)",
    "minimal_polynomial(tan(pi/6, evaluate=False), x)",
    "minimal_polynomial(tan(pi/10, evaluate=False), x)",
    "minimal_polynomial(tan(pi*Rational(3, 7), evaluate=False), x)",
    "minimal_polynomial(tan(pi*Rational(-2, 9), evaluate=False), x)",
    "minimal_polynomial(nsimplify(pi, tolerance=0.000000001), x)",
    "minimal_polynomial(-(-1)**Rational(1, 3) + (-1)**Rational(2,3), x)",
    (
        "minimal_polynomial(sqrt(x)/sqrt(1 + x**(-3)) - sqrt(x**3 + 1)/x + "
        "1/(x**Rational(5, 2)*(1 + x**(-3))**Rational(3, 2)) + "
        "1/(x**Rational(11, 2)*(1 + x**(-3))**Rational(3, 2)), y)"
    ),
    "minimal_polynomial(sqrt(y), x, domain='QQ(y)')",
    "minimal_polynomial(x + sqrt(3), y)",
    "minimal_polynomial(x*sqrt(3) + 1, y)",
    "minimal_polynomial(sqrt(x) + sqrt(y), z)",
    "minimal_polynomial(I*x + 1, y)",
    "minimal_polynomial(sqrt(p) + 1/p, y)",
    "minimal_polynomial(-2*sqrt(2)*sqrt(12*sqrt(2) + 17), x)",
    (
        "minimal_polynomial(-3*sqrt(12*sqrt(2) + 17) + 12*sqrt(2) + 17 - "
        "2*sqrt(2)*sqrt(12*sqrt(2) + 17), x)"
    ),
    "minimal_polynomial(1/(sqrt(1 + sqrt(2)) - sqrt(2)*sqrt(1 + sqrt(2))) + 1, x)",
    "minimal_polynomial(1/(sqrt(1 + sqrt(2)) - sqrt(2)*sqrt(1 + sqrt(2))) + 1, x, compose=False)",
    "minimal_polynomial(2**Rational(1, 3) + 3**Rational(1, 2), x)",
    "minimal_polynomial(2**Rational(2, 3)*3**Rational(1, 4), x)",
    "minimal_polynomial(-2**Rational(2, 3)*3**Rational(1, 4)*sqrt(5), x)",
    "minimal_polynomial(I*2**Rational(1, 3), x)",
    "minimal_polynomial((-2)**Rational(1, 3), x)",
    "minimal_polynomial((-1)**Rational(2, 7), x)",
    "minimal_polynomial(sqrt(2)*sqrt(3) - sqrt(6), x)",
    "minimal_polynomial(Add(sqrt(2)*sqrt(3), -sqrt(6), evaluate=False), x)",
    "minimal_polynomial(sqrt(1 + sqrt(3)) + sqrt(3 + 3*sqrt(3)) - sqrt(10 + 6*sqrt(3)), x)",
    "minimal_polynomial(sqrt(3 + 2*sqrt(2)) - sqrt(2) - 1, x)",
    "minimal_polynomial(sqrt(2)**3 + sqrt(3)**5, x)",
    "minimal_polynomial((sqrt(2) + 1)**-3, x)",
    "minimal_polynomial((sqrt(2) + 1)**Rational(-2, 3), x)",
    "minimal_polynomial(0*sqrt(2), x)",
    "minimal_polynomial(1/(sqrt(2) - sqrt(2)), x)",
    "minimal_polynomial(E, x)",
    "minimal_polynomial(pi, x)",
    "minimal_polynomial(Float(1.5), x)",
    "minimal_polynomial(x, x)",
    "minpoly(sqrt(2) + 1, x)",
    "minpoly(sqrt(2) + 1)",
    "minpoly(sqrt(2) + sqrt(y), x, polys=True)",
    "minpoly(sqrt(3)*I + 1, x, polys=True)",
    # compose=False
    "minimal_polynomial(2**Rational(1, 3) + 3**Rational(1, 2), x, compose=False)",
    "minimal_polynomial((sqrt(2) + 3)*(sqrt(2) + 1), x, compose=False)",
    "minimal_polynomial((sqrt(2) + 1)**-2, x, compose=False)",
    "minimal_polynomial(1/(sqrt(2) + sqrt(3)) + I, x, compose=False)",
    "minimal_polynomial(GoldenRatio, x, compose=False)",
    "minimal_polynomial(sin(pi/7), x, compose=False)",
    "minimal_polynomial(1/(sqrt(2) - sqrt(2)*1), x, compose=False)",
    "minimal_polynomial(Rational(-2, 3), x, compose=False)",
    "minimal_polynomial((1 + sqrt(2))**Rational(1, 3), x, compose=False)",
    # the private helpers
    "_choose_factor([Poly(x-2, x), Poly(x+2, x)], x, sqrt(3))",
    "_choose_factor([Poly(x**2-3, x), Poly(x+2, x)], x, sqrt(3))",
    "_choose_factor([x**2 - 2, x**2 - 3, x + 1], x, -sqrt(3))",
    "_choose_factor([(x**2*y - 2, 1), (x**2 - y, 2)], x, sqrt(y), QQ.frac_field(y))",
    "_separate_sq(-x + sqrt(2) + sqrt(3) + sqrt(7))",
    "_separate_sq(_separate_sq(-x + sqrt(2) + sqrt(3) + sqrt(7)))",
    "_minpoly_op_algebraic_element(Mul, sqrt(sqrt(2) + 1), sqrt(sqrt(2) - 1), x, QQ)",
    "_minpoly_op_algebraic_element(Add, sqrt(y), 1/y, x, QQ.frac_field(y))",
    (
        "field_isomorphism(QQ.cyclotomic_field(3).cyclotomic_field(4).ext,"
        " ZZ.cyclotomic_field(12).ext)"
    ),
]

ASSUMPTIONS = [
    "(sqrt(1 + sqrt(3)) + sqrt(3 + 3*sqrt(3)) - sqrt(10 + 6*sqrt(3))).is_zero",
    "(sqrt(1 + sqrt(3)) + sqrt(3 + 3*sqrt(3)) - sqrt(10 + 6*sqrt(3))).is_positive",
    "(sqrt(1 + sqrt(3)) + sqrt(3 + 3*sqrt(3)) - sqrt(10 + 6*sqrt(3))).is_negative",
    "Add(1, -1, evaluate=False).is_zero",
    "Add(1, -1, evaluate=False).is_positive",
    "Add(sqrt(2)*sqrt(3), -sqrt(6), evaluate=False).is_zero",
    "(sqrt(3 + 2*sqrt(2)) - sqrt(2) - 1).is_zero",
    "(sqrt(3 + 2*sqrt(2)) - sqrt(2) - 1).is_positive",
    "(sqrt(3 + 2*sqrt(2)) - sqrt(2) - 1 + Rational(1, 10**30)).is_positive",
    "(sqrt(5 + 2*sqrt(6)) - sqrt(2) - sqrt(3)).is_zero",
    "(sqrt(5 + 2*sqrt(6)) - sqrt(2) - sqrt(3)).is_nonnegative",
    "(sqrt(11 + 6*sqrt(2)) - 3 - sqrt(2)).is_zero",
    "(sqrt(2) + sqrt(3) - sqrt(5 + 2*sqrt(6))).is_extended_real",
    "(cbrt(2 + sqrt(5)) + cbrt(2 - sqrt(5)) - 1).is_zero",
    "(sqrt(6 + 2*sqrt(5)) - 1 - sqrt(5)).is_negative",
    (
        "S('''-2**(1/3)*(3*sqrt(93) + 29)**2 - 4*(3*sqrt(93) + 29)**(4/3) + "
        "12*sqrt(93)*(3*sqrt(93) + 29)**(1/3) + 116*(3*sqrt(93) + 29)**(1/3) + "
        "174*2**(1/3)*sqrt(93) + 1678*2**(1/3)''').is_positive"
    ),
    (
        "(2*(-3*tan(19*pi/90) + sqrt(3))*cos(11*pi/90)*cos(19*pi/90) - "
        "sqrt(3)*(-3 + 4*cos(19*pi/90)**2)).is_positive"
    ),
    (
        "S('''9*(3*sqrt(93) + 29)**(2/3)*((3*sqrt(93) + "
        "29)**(1/3)*(-2**(2/3)*(3*sqrt(93) + 29)**(1/3) - 2) - 2*2**(1/3))**3 + "
        "72*(3*sqrt(93) + 29)**(2/3)*(81*sqrt(93) + 783) + (162*sqrt(93) + "
        "1566)*((3*sqrt(93) + 29)**(1/3)*(-2**(2/3)*(3*sqrt(93) + 29)**(1/3) - "
        "2) - 2*2**(1/3))**2''').is_positive"
    ),
    "(sqrt(2)*I + sqrt(3) - sqrt(3) - I*sqrt(2)).is_zero",
    "(I*sqrt(2) - sqrt(-2)).is_zero",
    "(sqrt(1 + sqrt(3))*I - sqrt(-1 - sqrt(3))).is_zero",
    "(sqrt(1 + sqrt(3)) + sqrt(3 + 3*sqrt(3)) - sqrt(10 + 6*sqrt(3))).equals(0)",
    "(sqrt(3 + 2*sqrt(2)) - sqrt(2) - 1).equals(0)",
    "sqrt(5 + 2*sqrt(6)).equals(sqrt(2) + sqrt(3))",
    "(cbrt(2 + sqrt(5)) + cbrt(2 - sqrt(5))).equals(1)",
    "radsimp(1/(sqrt(3 + 2*sqrt(2)) - sqrt(2)))",
]


HELPERS = (
    "_choose_factor",
    "_separate_sq",
    "_minpoly_op_algebraic_element",
    "_minpoly_groebner",
)


def namespace(M):
    ns = public(M, "__")
    if M is sympy:
        mod = importlib.import_module("sympy.polys.numberfields.minpoly")
    else:
        from sympy_bela.sympy import polys as mod
    ns.update({k: getattr(mod, k) for k in HELPERS})
    ns.update({k: M.Symbol(k) for k in "xyzab"})
    ns["p"] = M.Symbol("p", positive=True)
    return ns


def show(M, r):
    if isinstance(r, (tuple, list)):
        return [show(M, i) for i in r]
    if isinstance(r, (bool, int)) or r is None:
        return r
    if isinstance(r, M.Poly):
        X = M.Symbol("X")
        gens = r.gens
        e = (
            r.as_expr().subs(gens[0], X)
            if type(r).__name__ == "PurePoly"
            else r.as_expr()
        )
        return [type(r).__name__, M.srepr(e), str(r.domain)]
    if r.free_symbols and any(type(s).__name__ == "Dummy" for s in r.free_symbols):
        d = next(s for s in r.free_symbols if type(s).__name__ == "Dummy")
        r = r.subs(d, M.Symbol("X"))
    return M.srepr(r)


def run(M, c):
    ns = namespace(M)
    try:
        return show(M, eval(c, ns))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    case = src
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src))
    assert got == sympy_reference.expected_value(case, lambda: run(sympy, src))


@pytest.mark.parametrize(("degree", "shift"), [(3, 2), (5, -1)])
def test_substituting_a_fraction_field_root_has_minimal_polynomial_of_zero(
    degree, shift
):
    x, y, z = sympy_bela.symbols("x y z")
    radical = sympy_bela.sqrt(x ** sympy_bela.Rational(1, degree) + shift)
    polynomial = sympy_bela.minimal_polynomial(radical, y)
    assert polynomial == sympy_bela.expand((y**2 - shift) ** degree) - x
    assert sympy_bela.minimal_polynomial(polynomial.subs(y, radical), z) == z


@pytest.mark.parametrize("src", ASSUMPTIONS)
def test_assumptions_same_as_sympy(src, sympy_reference):
    case = src
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src))
    assert got == sympy_reference.expected_value(case, lambda: run(sympy, src))
