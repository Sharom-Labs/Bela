"""The ``Poly`` class behaves as SymPy's: each case runs in both libraries
and must give the same printed result and Python types (or the same
error kind)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from module_namespace import public

CASES = [
    "Poly(x**2 + 1, x)",
    "Poly(x**2 + 1)",
    "Poly(2*x*y + y**2, x, y)",
    "Poly(2*x*y + y**2, y, x)",
    "Poly(x**2 + y, x)",
    "Poly(x/2 + 1, x)",
    "Poly(x**2 + 1, x, domain='QQ')",
    "Poly(x**2 + y*x, x, domain='ZZ[y]')",
    "Poly(x**2 + x/y, x)",
    "Poly(sqrt(2)*x + 1, x)",
    "Poly(x*sin(y) + 1, x)",
    "Poly(sin(x)**2 + sin(x))",
    "Poly(0, x)",
    "Poly(3, x)",
    "Poly(x - y, x, y).as_expr()",
    "Poly(x**3 - x, x).degree()",
    "Poly(0, x).degree()",
    "Poly(x**2*y, x, y).degree(y)",
    "Poly(x**2*y, x, y).degree_list()",
    "Poly(x**2*y + y**5, x, y).total_degree()",
    "Poly(3*x**2 + 2*x + 1, x).all_coeffs()",
    "Poly(3*x**2 + 1, x).coeffs()",
    "Poly(3*x**2*y + x*y**2, x, y).terms()",
    "Poly(3*x**2*y + x*y**2, x, y).monoms()",
    "Poly(3*x**2*y + x*y**2, x, y).as_dict()",
    "Poly(3*x**2 + 2, x).LC()",
    "Poly(3*x**2 + 2, x).TC()",
    "Poly(x + 1, x) + Poly(x, x)",
    "Poly(x + 1, x) + 1",
    "Poly(x, x) + y",
    "Poly(x, x) * Poly(y, y)",
    "Poly(x, x) + 1/x",
    "Poly(x + 1, x)**3",
    "-Poly(x + 1, x)",
    "Poly(x + 1, x) - Poly(x, x, domain='QQ')",
    "divmod(Poly(x**2 + 1, x), Poly(2*x, x))",
    "Poly(x**2 - 1, x) // Poly(x + 1, x)",
    "Poly(x**2 + 1, x) % Poly(x + 1, x)",
    "Poly(x**2 - 1, x).exquo(Poly(x - 1, x))",
    "Poly(x**2 + 1, x).exquo(Poly(x - 1, x))",
    "Poly(y*x**2 + y, x).div(Poly(y*x, x))",
    "Poly(x**2 - 1, x).gcd(Poly(x**2 - 2*x + 1, x))",
    "Poly(x**2 - 1, x).lcm(Poly(x - 1, x))",
    "Poly(x**2 - 1, x).cofactors(Poly(x - 1, x))",
    "Poly(2*x**2 - 2, x).factor_list()",
    "Poly(x**2*y - y, x, y).factor_list()",
    "Poly(x**2 + sqrt(2)*x, x).factor_list()",
    "Poly((x - 1)**2*(x + 1), x).sqf_list()",
    "Poly((x - 1)**2*(x + 1), x).sqf_part()",
    "Poly(2*x + 4, x).monic()",
    "Poly(6*x + 4, x).content()",
    "Poly(6*x + 4, x).primitive()",
    "Poly(x**2 - 1, x).resultant(Poly(x - 2, x))",
    "Poly(x**2 - y, x, y).resultant(Poly(x - y, x, y))",
    "Poly(x**2 + 2*x + 3, x).discriminant()",
    "Poly(x**2 + y*x + 1, x, y).discriminant()",
    "Poly(x**2 + 1, x).compose(Poly(x - 1, x))",
    "Poly(x**3 + x*y, x, y).diff(x)",
    "Poly(x**3 + x*y, x, y).diff((x, 2))",
    "Poly(x**3 + x*y, x, y).diff(y)",
    "Poly(x**2 + 1, x)(2)",
    "Poly(x**2 + 1, x).eval(S(1)/2)",
    "Poly(x*y + 1, x, y).eval(x, 2)",
    "Poly(x*y + 1, x, y).eval(y, 2)",
    "Poly(x**2 + 1, x) == x**2 + 1",
    "Poly(x**2, x) == Poly(x**2, x, domain='QQ')",
    "Poly(x**2 + 1, x).is_irreducible",
    "Poly(x**2 - 1, x).is_sqf",
    "Poly(x, x).is_monic",
    "Poly(5, x).is_ground",
    "Poly(x*y, x, y).is_multivariate",
    "Poly(x*y + x, x, y).length()",
    "(x**2 + 1).as_poly()",
    "(x**2 + 1/x).as_poly(x)",
    "degree(x**3 + x, x)",
    "degree(Poly(x**2*y, x, y), y)",
    "degree(0, x)",
    "degree(5, x)",
    "degree_list(x**2*y + y**3)",
    "Poly(x + I)",
    "Poly(x/2 + I, x)",
    "Poly(x**2 + I*y*x, x)",
    "Poly(x**2 + 1, x, domain='ZZ_I')",
    "Poly(x**2 + 1, x, domain='QQ_I').monic()",
    "Poly(x**2 + 1, x).gcd(Poly(x - I, x))",
    "div(x**2 + I, x + I)",
    "div(x**2 + 1, 2*x)",
    "div(x**2 + 1, 2*x, polys=True)",
    "div(Poly(x**2 + 1, x), Poly(2*x, x))",
    "div(x**2*y + y, x*y + y)",
    "div(4, 2)",
    "rem(x**3 - 1, x - 2)",
    "quo(x**3 - 1, x - 1)",
    "exquo(x**2 - 1, x - 1)",
    "exquo(x**2 + 1, x - 1)",
    "pdiv(x**2 + 1, 2*x - 4)",
    "prem(x**2 + 1, 2*x - 4)",
    "pquo(x**2 + 1, 2*x - 4)",
    "pexquo(x**2 - 1, 2*x - 2)",
    "resultant(x**2 - 1, x - y, x)",
    "resultant(x**2 - 1, x - 3)",
    "discriminant(a*x**2 + b*x + c, x)",
    "discriminant(x**3 - 3*x + 1)",
    "compose(x**2 + 1, x - 1)",
    "monic(3*x**2 + 6)",
    "content(6*x**2 + 4*x)",
    "primitive(6*x**2 + 4*x)",
    "sqf_part(x**3 - 3*x - 2)",
    "LC(4*x**2 + 3*x*y**2, x, y)",
    "LM(4*x**2 + 3*x*y**2, x, y)",
    "LT(4*x**2 + 3*x*y**2, x, y)",
    "total_degree(x**2*y + y**4)",
    "total_degree(x**2*y + y**4, x)",
    "total_degree(7)",
    "Poly(1.5*x + 1, x)",
    "Poly((1.5 + 2*I)*x + 1, x)",
    "Poly(x/3 + 1, x, domain='RR')",
    "Poly(x + 1, x, domain='CC')",
    "Poly(x + 1, x, domain='RR_100')",
    "Poly(x*y + 0.5, x)",
    "str(Poly(x + Float(1, 30), x).domain)",
    "Poly(Float('0.1', 50)*x + 1, x)",
    "Poly(x**2 - 1.0, x).factor_list()",
    "Poly(2.5*x**2 - 2.5, x).sqf_list()",
    "Poly(1.5*x**2, x).LC()",
    "div(x**2 + 1.5, 2.0*x)",
    "Poly(x + 1, x, domain='XX')",
    # Methods added for roots: nth, shift, decompose, ground ops, ...
    "Poly(x**3 + 2*x*y + 3, x, y).nth(1, 1)",
    "Poly(x**3 + 2*x*y + 3, x, y).nth(0, 0)",
    "Poly(x**3 + 2*x*y + 3, x, y).nth(2, 0)",
    "Poly(x**3+1, x).nth(1, 2)",
    "Poly(x**3 + 2*x*y + 3, x, y).coeff_monomial(x*y)",
    "Poly(x**3 + 2*x*y + 3, x, y).coeff_monomial(1)",
    "Poly(x**2+3*x, x).coeff_monomial((1,))",
    "Poly(x**2+3*x, x).coeff_monomial(3*x)",
    "Poly(x**4*y + 2*x**2*y**3, x, y).terms_gcd()",
    "Poly(x**2 + 1, x).terms_gcd()",
    "Poly(x**2 + y, x, y).shift(1)",
    "Poly(x**3 + x, x).shift(Rational(1,2))",
    "Poly(x**4 + 2*x**3 - x - 1, x).decompose()",
    "Poly(x**6 + 3*x**4 + 3*x**2 + 1, x).decompose()",
    "Poly(x**4 + 2*x**2 + 1, x).decompose()",
    "Poly(x**4 - 2*x**2*y + y**2, x, y).decompose()",
    "Poly(2*x + 4, x).to_field()",
    "Poly(x/2 + 1, x).to_ring()",
    "Poly(1.5*x + 1, x).to_exact()",
    "Poly(x+I, x).to_field()",
    "Poly(2*x+4, x).to_ring()",
    "Poly(1.0*x + 2.0*I, x).to_ring()",
    "Poly(x/2 + y/3, x, y).clear_denoms()",
    "Poly(x/2 + y/3, x, y).clear_denoms(convert=True)",
    "Poly(2*x+1, x).clear_denoms()",
    "Poly(0.5*x+1, x).clear_denoms()",
    "Poly(2*x + 4, x).mul_ground(3)",
    "Poly(2*x + 4, x).quo_ground(3)",
    "Poly(2*x + 4, x).exquo_ground(2)",
    "Poly(2*x + 4, x).exquo_ground(3)",
    "Poly(2*x + 4, x).add_ground(Rational(1,2))",
    "Poly(2*x + 4, x).sub_ground(1)",
    "Poly(x - 1, x).sqr()",
    "Poly(-x - 1, x).abs()",
    "Poly(-3*x**2 + 2*x - 5, x).max_norm()",
    "Poly(-3*x**2 + 2*x - 5, x).l1_norm()",
    "Poly(x**4 + 2*x**2 + 1, x).deflate()",
    "Poly(x**4*y**2 + x**2 + 1, x, y).deflate()",
    "Poly(x**2 + 2*x + 1, x).integrate()",
    "Poly(x*y**2 + x, x, y).integrate((0, 1), (1, 0))",
    "Poly(x*y + 1, x, y).integrate(y)",
    "Poly(2*x**2 + 5*x + 7, x).trunc(3)",
    "Poly(1 + x - 3*x**2, x).revert(4)",
    "Poly(x**4 - 2*x**3 - 6*x**2 + 12*x + 15, x).gcdex(Poly(x**3 + x**2 - 4*x - 4, x))",
    "Poly(x**4 - 2*x**3 - 6*x**2 + 12*x + 15, x).half_gcdex(Poly(x**3 + x**2 - 4*x - 4, x))",
    "Poly(x**2 - 1, x).invert(Poly(2*x - 1, x))",
    "Poly(x**2 - 1, x).invert(Poly(x - 1, x))",
    "Poly(x**2 + 1, x).subresultants(Poly(x**2 - 1, x))",
    "Poly(x**2*y + 1, x, y).subresultants(Poly(x*y - 1, x, y))",
    "Poly(x**2 + y*x, x, y).homogeneous_order()",
    "Poly(x**2 + y, x, y).is_homogeneous",
    "Poly(x + y + 1, x, y).is_linear",
    "Poly(x*y + 1, x, y).is_quadratic",
    "Poly(3*x**2, x).is_monomial",
    "Poly(2*x + 4, x).is_primitive",
    "Poly(0, x).is_monomial",
    "Poly(x**4 + x**3 + x**2 + x + 1, x).is_cyclotomic",
    "Poly(x**2 + 2, x).is_cyclotomic",
    "Poly(x**2 - x + 1, x).is_cyclotomic",
    "Poly(x**2 + 1, x).gen",
    "Poly(x*y, x, y).one",
    "Poly(x*y, x, y).zero",
    "Poly(x**2 + 1, x).all_monoms()",
    "Poly(x**2 + 1, x).all_terms()",
    "Poly(x**2 + 1, x).replace(y)",
    "Poly(x**2 + y, x, y).reorder(y, x)",
    "Poly(x*y**2 + 1, x, y).reorder(y, x).terms()",
    "Poly([0.0], x)",
    "Poly([0.0], x).all_coeffs()",
    "Poly([0.0], x).terms()",
]


def run(lib, src):
    x, y, z, a, b, c = lib.symbols("x y z a b c")
    ns = public(lib)
    ns.update(x=x, y=y, z=z, a=a, b=b, c=c)
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__)
    return _describe(r)


def _describe(r):
    if isinstance(r, (tuple, list)):
        return (type(r).__name__, [_describe(a) for a in r])
    if isinstance(r, dict):
        return ("dict", sorted((str(k), _describe(v)) for k, v in r.items()))
    if isinstance(r, (bool, int)):
        return (type(r).__name__, r)
    return (type(r).__name__, str(r))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("name,index", [("LM", 0), ("EM", -1), ("LT", 0), ("ET", -1)])
@pytest.mark.parametrize("order", [None, "lex", "grlex", "grevlex"])
def test_leading_and_last_monomials_and_terms(library, name, index, order):
    lib = import_compat(library)
    cls = importlib.import_module(library + ".polys.monomials").Monomial
    x, y = lib.symbols("x y")
    for poly in (
        lib.Poly(4 * x * x + 2 * x * y * y + x * y + 3 * y, x, y),
        lib.Poly(0, x, y),
    ):
        result = getattr(poly, name)(order=order)
        if name.endswith("T"):
            monomial, coefficient = result
            exponents, expected_coefficient = poly.terms(order)[index]
            assert coefficient == expected_coefficient
        else:
            monomial = result
            exponents = poly.monoms(order)[index]
        assert type(monomial) is cls
        assert monomial.exponents == exponents
        assert monomial.gens == poly.gens
        assert monomial.as_expr() == lib.Mul(
            *(g**e for g, e in zip(poly.gens, exponents))
        )


@pytest.mark.parametrize("op", ["sqf", "sqf_list"])
@pytest.mark.parametrize("p", [3, 5, 7])
def test_sqf_merges_factors_that_coincide_modulo_p(op, p):
    x = sympy_bela.Symbol("x")
    f = (x - 1) * (x + p - 1)
    out = getattr(sympy_bela, op)(f, x, modulus=p)
    if op == "sqf_list":
        assert out == (1, [(x - 1, 2)])
    else:
        assert out == (x - 1) ** 2


def test_cubic_extension_norm_and_factorization():
    lib = sympy_bela
    x = lib.Symbol("x")
    a = lib.Integer(2) ** lib.Rational(1, 3)
    f = lib.Poly(x + a, x, extension=a)
    # For a**3 = 2, prod_i(x + a_i) = x**3 + 2, not its negative.
    norm = lib.Poly(x**3 + 2, x, domain="QQ")
    assert f.lift() == norm
    assert f.sqf_norm() == ([0], f, norm)
    g = lib.Poly(x**2 + x * a, x, extension=a)
    assert g.factor_list() == (1, [(lib.Poly(x, x, extension=a), 1), (f, 1)])


def test_root_power_representative_keeps_its_sign():
    lib = sympy_bela
    x = lib.Symbol("x")
    assert lib.Poly(x - 2, x).nth_power_roots_poly(3) == lib.Poly(x - 8, x)


@pytest.mark.parametrize("cls", [sympy_bela.Poly, sympy_bela.PurePoly])
@pytest.mark.parametrize("factory", ["constructor", "from_list"])
def test_symbolic_tuple_of_coefficients_keeps_degree_and_real_roots(cls, factory):
    s = sympy_bela
    x = s.Symbol("x")
    data = s.Tuple(4, 30, 80, 66)
    p = (cls if factory == "constructor" else cls.from_list)(data, x)
    assert p.as_expr() == 4 * x**3 + 30 * x**2 + 80 * x + 66
    assert s.real_roots(p) == [-s.Rational(3, 2)]


def test_polynomial_dictionary_accepts_symbolic_exponent_tuples():
    s = sympy_bela
    x, y = s.symbols("x y")
    assert s.Poly.from_dict({s.Tuple(1, 2): 3}, x, y).as_expr() == 3 * x * y**2
