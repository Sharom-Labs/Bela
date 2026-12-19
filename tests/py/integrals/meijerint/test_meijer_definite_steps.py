"""meijerint_definite as SymPy builds it: _meijerint_definite_2 tries the
integrand and its guessed expansions (expand_mul, expand, expand_trig,
sincos_to_sum), _meijerint_definite_3 adds linearity, and
_meijerint_definite_4 integrates one G function (_rewrite_saxena_1,
_int0oo_1) or two (_rewrite2, _rewrite_saxena, _int0oo), finishing with
_my_unpolarify(hyperexpand(res)). A result keeps a meijerg only if every
Piecewise piece has one (_has); logarithmic weights come from the lookup
table, not from differentiating in the Mellin parameter."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome


def outcome(module, source):
    ns = public(module)
    ns["meijerint_definite"] = __import__(
        module.__name__ + ".integrals.meijerint", fromlist=["x"]
    ).meijerint_definite
    for name in "xyzkn":
        ns[name] = module.Symbol(name)
    ns["a"] = module.Symbol("a", positive=True)
    ns["s"] = module.Symbol("s")
    try:
        return module.srepr(eval(source, ns))
    except Exception as error:  # noqa: BLE001 - compare the error
        return f"ERR {type(error).__name__}"


@pytest.mark.parametrize(
    "source",
    [
        "integrate(exp(-x)*sin(a*x)/x, (x, 0, oo))",
        "integrate(exp(-x)*cos(a*x), (x, 0, oo))",
        "integrate(exp(-2*x)*sin(a*x)/x, (x, 0, oo))",
        "integrate(log(x)*exp(-x), (x, 0, oo))",
        "integrate(log(x)**2*exp(-x), (x, 0, oo))",
        "integrate(log(x)/(1 + x**2), (x, 0, oo))",
        "integrate(exp(-s*x)*sinh(x), (x, 0, oo))",
        "integrate(exp(-x**2)*cos(a*x), (x, -oo, oo))",
        "integrate(x*exp(-x**2/2), (x, 0, oo))",
        "integrate(sin(x)**2/x**2, (x, 0, oo))",
        "integrate(besselj(0, x)*exp(-x), (x, 0, oo))",
        "integrate(exp(-x)*x**a, (x, 0, oo))",
        "integrate(1/(1 + x**2), (x, 0, 1))",
        "integrate(exp(-x), (x, 1, oo))",
        "integrate(x*exp(-x), (x, 2, oo))",
        "sine_transform(log(x)/x, x, a)",
        "sine_transform(exp(-a*x), x, s)",
        "cosine_transform(exp(-a*sqrt(x))*cos(a*sqrt(x)), x, s)",
        "cosine_transform(1/(a + x), x, s)",
        "meijerint_definite(exp(-s*x)*cosh(x), x, 0, oo)",
        "meijerint_definite(exp(-x)*sin(a*x)/x, x, 0, oo)",
        "meijerint_definite(log(x)*exp(-x), x, 0, oo)",
    ],
)
def test_definite_matches_sympy(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    assert outcome(sympy_bela, source) == expected


def test_logarithm_over_quadratic_is_finite_at_the_meijer_connection_point():
    x = sympy_bela.Symbol("x")
    result = sympy_bela.integrate(sympy_bela.log(1 + x**2) / (1 + x**2), (x, 0, sympy_bela.oo))
    value = result.evalf(25)
    # x = tan(t) gives the integral of -2 log(cos(t)) on [0, pi/2].
    expected = sympy_bela.Float("2.177586090303602130500688898237614", 34)
    assert value.is_Float and abs(value - expected) < sympy_bela.Rational(1, 10**24)


@pytest.mark.parametrize(
    ("z", "reference"),
    [
        (sympy_bela.Rational(1, 4), "2.547612409839201061866263371160943"),
        (sympy_bela.Integer(1), "4.355172180607204261001377796475228"),
        (sympy_bela.Integer(4), "6.902784590446405322867641167636171"),
    ],
)
def test_evalf_of_the_logarithmic_meijer_on_both_sides_of_unity(z, reference):
    h = sympy_bela.Rational(1, 2)
    value = sympy_bela.meijerg(((h, 1, 1), ()), ((h, 1), (0,)), z).evalf(25)
    expected = sympy_bela.Float(reference, 34)  # 2*pi*log(1 + sqrt(z))
    assert value.is_Float and abs(value - expected) < sympy_bela.Rational(1, 10**24)
