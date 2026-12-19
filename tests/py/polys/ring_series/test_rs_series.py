"""``rs_series`` (``sympy.polys.ring_series``) against SymPy's."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat

CASES = [
    ("sin(a)*cos(a) + exp(a**2)", 6),
    ("tan(a)/3 - log(1 + a)", 5),
    ("cosh(a + b)*sinh(a)", 4),
    ("atan(2 + a)", 4),
    ("exp(sin(a))", 6),
    ("sin(a**Rational(1, 3) + a)", 2),
    ("(1 + a)**Rational(1, 2)*cos(a)", 4),
    ("tanh(a + 1)**2", 3),
    ("sin(a)**3/(1 + a)", 5),
    ("exp(a + b**Rational(2, 3))*sin(a)", 3),
    ("log(1 + a + a**2)*sin(b + a)", 4),
    ("a + 2", 3),
    ("asin(a)", 3),
]


def run(name, src, prec):
    M = import_compat(name)
    rs = importlib.import_module(name + ".polys.ring_series")
    a, b = M.symbols("a b")
    ns = {k: getattr(M, k) for k in ("sin", "cos", "tan", "exp", "log", "atan")}
    ns.update({k: getattr(M, k) for k in ("cosh", "sinh", "tanh", "asin", "Rational")})
    ns.update(a=a, b=b)
    try:
        return str(M.expand(rs.rs_series(eval(src, ns), a, prec).as_expr()))
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


@pytest.mark.parametrize(("src", "prec"), CASES)
def test_same_as_sympy(src, prec):
    assert run("sympy_bela", src, prec) == run("sympy", src, prec)


# Expression series are sparse polynomials, not Puiseux objects.
FAMILY_CASES = [
    ("S.Zero", 0),
    ("S.Zero", 6),
    ("S.One", 0),
    ("S.One", 3),
    ("x", 0),
    ("x", 3),
    ("1+x", 3),
    ("1+x", 6),
    ("x**Rational(1,2)", 3),
    ("1/x", 3),
    ("exp(x)", 3),
    ("sin(x)", 4),
    ("1/(1-x)", 4),
]


def polynomial(module, source, precision):
    x = module.Symbol("x")
    namespace = {
        name: getattr(module, name) for name in ("S", "Rational", "exp", "sin")
    }
    namespace["x"] = x
    series = importlib.import_module(module.__name__ + ".polys.ring_series")
    return series.rs_series(eval(source, namespace), x, precision)


def signature(module, p):
    # Ring composition uses a set in the reference: compare named coordinates,
    # not the incidental hash-dependent order of additional generators.
    terms = sorted(
        (
            tuple(sorted((str(g), str(e)) for g, e in zip(p.ring.symbols, monomial))),
            repr(coefficient),
        )
        for monomial, coefficient in p.to_dict().items()
    )
    return (
        type(p).__name__,
        type(p.ring).__name__,
        str(p),
        repr(p),
        str(module.expand(p.as_expr())),
        terms,
    )


@pytest.mark.parametrize(("source", "precision"), FAMILY_CASES)
def test_series_polynomial_family_and_terms(source, precision):
    actual = polynomial(sympy_bela, source, precision)
    expected = polynomial(sympy, source, precision)
    assert signature(sympy_bela, actual) == signature(sympy, expected)
    rings = importlib.import_module("sympy_bela.sympy.polys.rings")
    assert isinstance(actual, rings.PolyElement)
    assert actual.ring.is_element(actual)
    assert actual.ring.domain == sympy_bela.QQ
    assert actual.copy() == actual


def test_genuine_puiseux_zero_keeps_inherited_empty_printing():
    for module in (sympy, sympy_bela):
        puiseux = importlib.import_module(module.__name__ + ".polys.puiseux")
        ring, _ = puiseux.puiseux_ring("x", module.QQ)
        assert str(ring.zero) == repr(ring.zero) == ""


def test_rational_series_supports_polynomial_arithmetic():
    for module in (sympy, sympy_bela):
        p = polynomial(module, "x**Rational(1,2)", 3)
        x = module.Symbol("x")
        assert module.expand((p + p).as_expr()) == 2 * module.sqrt(x)
        assert module.expand((p * p).as_expr()) == x


def test_series_dictionary_is_the_live_coefficient_store():
    for module in (sympy, sympy_bela):
        p = polynomial(module, "x**Rational(1,2)", 3)
        p[(module.S.Half,)] = module.QQ(3)
        assert str(p) == "3*x**(1/2)"
        assert p.as_expr() == 3 * module.sqrt(module.Symbol("x"))


# Expression-series traversal must precede implicit conversion.
@pytest.mark.parametrize(
    "source",
    [
        "0",
        "-1",
        "1.0",
        "True",
        "False",
        "'0'",
        "None",
        "[]",
        "()",
        "[0]",
        "[None]",
        "[[]]",
        "[True]",
        "{}",
        "QQ(1)",
        "S.true",
        "S.false",
    ],
)
@pytest.mark.parametrize("precision", [3, "bad"])
def test_nonexpression_source_error_matches_reference(source, precision):
    def run(module):
        series = importlib.import_module(module.__name__ + ".polys.ring_series")
        value = eval(source, {"QQ": module.QQ, "S": module.S})
        try:
            series.rs_series(value, module.Symbol("x"), precision)
        except Exception as error:  # noqa: BLE001 - compare the error protocol.
            return type(error).__name__, str(error)
        return "accepted"

    assert run(sympy_bela) == run(sympy)
    assert run(sympy) != "accepted"


@pytest.mark.parametrize(
    "source",
    (
        "sin(x)",
        "exp(x)",
        "log(1+x)",
        "sin(sqrt(x))",
        "(1+x)**Rational(1,2)",
        "sin(x)+cos(y)",
    ),
)
def test_series_carrier_and_data(source):
    rings = importlib.import_module("sympy_bela.sympy.polys.rings")
    expr = sympy_bela.sympify(source)
    x = sympy_bela.Symbol("x")
    expected = importlib.import_module("sympy.polys.ring_series").rs_series(
        sympy.sympify(source), sympy.Symbol("x"), 6
    )
    result = importlib.import_module("sympy_bela.sympy.polys.ring_series").rs_series(
        expr, x, 6
    )
    # SymPy 1.14 publishes rs_series as an ordinary sparse polynomial,
    # including when its monomials carry rational exponents.
    assert type(expected).__name__ == "PolyElement"
    assert isinstance(result, rings.PolyElement)
    assert isinstance(result.ring, rings.PolyRing)
    assert str(result.as_expr()) == str(expected.as_expr())
    assert str(result.ring.domain) == str(expected.ring.domain)

    def coefficients(poly):
        symbols = tuple(map(str, poly.ring.symbols))
        return {
            tuple(
                sorted(
                    (name, str(exponent))
                    for name, exponent in zip(symbols, monom, strict=True)
                    if exponent
                )
            ): str(coefficient)
            for monom, coefficient in poly.to_dict().items()
        }

    assert set(map(str, result.ring.symbols)) == set(map(str, expected.ring.symbols))
    assert coefficients(result) == coefficients(expected)
