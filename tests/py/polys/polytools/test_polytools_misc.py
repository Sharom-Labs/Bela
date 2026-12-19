"""Smaller ``Poly`` and polynomial-function behaviors against SymPy's:
construction from domain elements, strings and iterables, set_domain
coercion, monic scaling, gcd/lcm of algebraic numbers and the expressions
of elements of fields of several algebraic numbers."""

import sys

import pytest
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from module_namespace import public

CASES = [
    "Poly(ZZ[x](x + 1), y, domain=ZZ[x])",
    "Poly(QQ.frac_field(x)(x + 1), y, domain=QQ.frac_field(x))",
    "Poly(GF(5)(3), y, domain=GF(5))",
    "gcd([x**2 - 1, x**2 - 2*x + 1])",
    "lcm([x**2 - 1, x + 1], x)",
    "gcd([])",
    # two Polys are unified: their generators are joined
    "div(Poly(1, x), Poly(x, x, y))",
    "rem(Poly(1, x), Poly(x, x, y))",
    "pdiv(Poly(1, x), Poly(x, x, y))",
    "gcd(Poly(0, x), Poly(0, x, y))",
    "gcd(Poly(4, x), Poly(2, x, y))",
    "lcm(Poly(0, x), Poly(0, x, y))",
    # numbers of a numerical domain: Floats (RR) and Gaussian numbers
    "gcd([1, Float(2.5)])",
    "lcm([1, Float(2.5)])",
    "gcd([Float(0.5), Float(1.5)])",
    "lcm([Float(0.5), Float(1.5)])",
    "gcd([I, 2])",
    "lcm([I, 2])",
    "gcd([1, 1, Float(-0.1)])",
    "Poly(-x**5 + x**2 + x*rootof(y**3 + y**2 - 1, 0) - rootof(z**5 + z**2 - 1, 0), x, extension=True).as_expr()",
    "Poly(x**2 + sqrt(2)*x + sqrt(3), x, extension=True).as_expr()",
    "QQ.algebraic_field(sqrt(2) + sqrt(3)).to_sympy(QQ.algebraic_field(sqrt(2) + sqrt(3)).from_sympy(sqrt(6)))",
    # Poly(expr) expands once (_dict_from_expr); a second expansion splits
    # p**-oo out of the power
    "Poly(((cos(y)*P**3)**(b - oo))**sqrt(P + I) + x, x)",
    "Poly(((cos(y)*P**3)**(b - oo))**sqrt(P + I)*x + 1)",
    "Poly(Poly(((cos(y)*P**3)**(b - oo))**sqrt(P + I)*x + 1), x)",
    "Poly(((x*P**3)**(b - oo))**sqrt(P + I) + x, x)",
    # the polynomial functions take every option and their own flags
    "div(x**2 - 1, x - 1, order='lex')",
    "div(x**2 - 1, x - 1, frac=True)",
    "div(x**2 - 1, x - 1, auto=False)",
    "div(2, 4)",
    "resultant(x**2 - 1, x - 1, modulus=3)",
    "rem(x**2 - 1, 2*x - 1, field=True)",
    "invert(x, x**2 - 2, gaussian=True)",
    "div(Poly(x**2 - 1, x), Poly(x - 1, x), y)",
    # one expression: poly_from_expr keeps a poly's domain
    "sturm(Poly(x**3/pi - x + 1, x, domain='ZZ(pi)'))",
    "monic(Poly(2*x + 4, x, domain='RR'))",
    "LC(Poly(2*x, x, domain='QQ'))",
    "sqf_part(4, polys=True)",
    "parallel_poly_from_expr([x**2 - 1, x - 1])",
    "parallel_poly_from_expr([x**2 - 1, Poly(x - 1, x)])",
    "parallel_poly_from_expr([Poly(x, x), Poly(y, y)])",
    "parallel_poly_from_expr([2, 3])",
    "parallel_poly_from_expr([x**2 - 1, x - 1], order='lex')",
    "parallel_poly_from_expr([((cos(y)*P**3)**(b - oo))**sqrt(P + I) + x, x], x)",
    # cancel's monomial-denominator coefficients
    "srepr(cancel((6*x**3 + 4*x**2 + Rational(1, 3)*x)/(12*x)))",
    "srepr(cancel((2*x**(2**64 + 1) + 3*x**5)/(7*x**3)))",
    "srepr(cancel((Rational(3, 7)*x**2*y - Rational(5, 2)*x)/(Rational(9, 4)*x*y)))",
]


def run(name, src):
    M = import_compat(name)
    ns = public(M)
    ns.update(zip("abcxyz", M.symbols("a b c x y z")))
    ns["P"] = M.Symbol("p", positive=True)
    try:
        return repr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    expected = run("sympy", src)
    if src == "lcm(Poly(0, x), Poly(0, x, y))":
        # PR #30680: unify the generators, then return the zero LCM.
        assert expected == ("error", "ZeroDivisionError")
        expected = "Poly(0, x, y, domain='ZZ')"
    assert run("sympy_bela", src) == expected


def test_cancel_huge_coefficient():
    """cancel of a million-digit coefficient (seconds before) matches SymPy."""
    # SymPy 1.14.0's srepr, stored: 10**1000000 * 10**(z**4) * (-p)**(z**4 + 10**6).
    expected = (
        f"Mul(Integer(1{'0' * 10**6}), Pow(Integer(10), Pow(Symbol('z'), Integer(4))), "
        "Pow(Mul(Integer(-1), Symbol('p')), Add(Pow(Symbol('z'), Integer(4)), "
        "Integer(1000000))))"
    )
    limit = sys.get_int_max_str_digits()
    sys.set_int_max_str_digits(0)
    try:
        p, z = sympy_bela.symbols("p z")
        assert sympy_bela.srepr(sympy_bela.cancel((-10 * p) ** (100**3 + z**4))) == expected
    finally:
        sys.set_int_max_str_digits(limit)
