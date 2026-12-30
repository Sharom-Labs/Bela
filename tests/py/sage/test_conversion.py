"""`to_bela` and `to_sage`. Run with `just test-sage`."""

import pytest

from tests.py.sage._support import FIELD, close, number, same  # isort:skip
import sage.all as sage
from sage.all import CC, QQ, SR, ZZ, QQbar, RealField, assume, cases, forget, function
from sympy_bela import sympy as sp
from sympy_bela.sage import ConversionError, to_bela, to_sage

x, y, k, n, a = SR.var("x, y, k, n, a")
f = function("f")
sx, sy = sp.symbols("x y")


@pytest.fixture(autouse=True)
def nothing_assumed():
    forget()
    yield
    forget()


EXACT = [
    ZZ(3),
    QQ(3) / 7,
    2 + 3 * sage.I,
    sage.pi,
    sage.e,
    sage.golden_ratio,
    sage.euler_gamma,
    sage.catalan,
    sage.log2,
    sage.oo,
    -sage.oo,
    sage.AA(7).sqrt(),
    QQbar(-3).sqrt(),
    x**2 + 3 * x * y / 7,
    sage.exp(x) * sage.sin(y),
    x == 3,
    x != y,
    x <= 3,
    f(x),
    f(x).diff(x),
    f(x).diff(x).subs(x=x**3 + 5),
    f(x, y).diff(x, 2, y),
    f(x, x).diff(x),
    sage.integrate(f(x), x),
    sage.integrate(f(x), x, 0, 1),
    sage.sum(f(k), k, 2, n),
    sage.product(k, k, 3, 9, hold=True),
    sage.limit(f(x), x=6),
    sage.limit(f(x), x=6, dir="-"),
    sage.matrix([[1, 2], [3, 4]]),
    sage.matrix(QQ, 1, 2, [QQ(1) / 2, 3]),
    sage.matrix([[x, 1]]),
    [1, x, (2, y)],
    {x: 3},
    True,
    x.Order(),
    sage.complex_root_of(x**5 - x - 3, 1),
    sage.max_symbolic(x, 3, y),
    sage.lambert_w(-1, x),
    sage.heaviside(x),
    sage.unit_step(x),
    sage.psi(2, x),
]


@pytest.mark.parametrize("value", EXACT, ids=str)
def test_there_and_back(value):
    back = to_sage(to_bela(value))
    assert bool(back == value)


def test_matrices_keep_their_ring():
    for entries in ([1, 2], [QQ(1) / 2, 3], [x, 1]):
        value = sage.matrix([entries])
        assert to_sage(to_bela(value)).parent() == value.parent()


@pytest.mark.parametrize("precision", [53, 200])
def test_floats_keep_their_digits(precision):
    field = RealField(precision)
    for value in (field(2).sqrt(), field(QQ(1) / 10), -field(3) * 10**40, field(0)):
        there = to_bela(value)
        assert isinstance(there, sp.Float)
        back = to_sage(there)
        assert back == value and back.parent()(value) == value
    value = sage.ComplexField(precision)(QQ(1) / 3, 2)
    assert to_sage(to_bela(value)) == value


def test_special_values():
    assert to_bela(sage.unsigned_infinity) is sp.zoo
    assert to_bela(sage.NaN) is sp.nan
    assert to_sage(sp.zoo) is sage.unsigned_infinity
    assert str(to_sage(sp.nan)) == "NaN"
    assert to_bela(sage.vector([1, x])) == sp.Matrix([1, sx])
    assert to_bela((x * y).function(x, y)) == sp.Lambda((sx, sy), sx * sy)


def test_refused_values():
    sympy = pytest.importorskip("sympy")
    for value in (sp.Integer(3), sympy.Symbol("x")):
        with pytest.raises(TypeError):
            to_bela(value)
    if not sympy.__name__.startswith("sympy_bela"):
        with pytest.raises(TypeError):
            to_sage(sympy.Symbol("x"))
    for value in (sage.struve_H(1, x), QQbar(sage.complex_root_of(x**5 - x - 3, 0))):
        with pytest.raises(ConversionError):
            to_bela(value)
    for value in (
        sp.Interval(0, 1),
        sp.Symbol("3x"),
        sp.Symbol("x") + sp.Symbol("x", positive=True),
        sp.RootSum(sx**5 + sy * sx + 1, sp.Lambda(sx, sp.log(sx)), x=sx),
    ):
        with pytest.raises(ConversionError):
            to_sage(value)


def test_assumptions():
    assume(x > 2)
    assume(y, "integer")
    assume(a >= n)
    symbol = to_bela(x)
    assert symbol.is_positive and symbol.name == "x"
    assert to_bela(y).is_integer
    assert to_bela(a).is_real is None
    assert to_bela(x, assumptions=False).is_positive is None
    assert to_sage(symbol) is x or bool(to_sage(symbol) == x)
    assert to_bela(SR.var("q_int", domain="integer")).is_integer


def test_dummies_are_new_variables():
    first, second = sp.Dummy("k", integer=True), sp.Dummy("k", integer=True)
    result = to_sage(first - 2 * second)
    assert len(result.variables()) == 2 and k not in result.variables()
    assert all(v.is_integer() for v in result.variables())


def test_finite_sets():
    assert to_sage(sp.FiniteSet(1, 2)) == sage.Set([1, 2])


def test_cases_keep_their_ends():
    steps = cases([(x > 3, x), (x < 1, y), (True, 7)])
    there = to_bela(steps)
    for at, value in ((5, 5), (3, 7), (1, 7), (0, 11)):
        assert there.subs({sx: at, sy: 11}) == value


@pytest.mark.parametrize(
    "condition",
    [
        (sx > 1) & (sx < 3),
        (sx >= 1) & (sx <= 3),
        (sx < 1) | (sx > 3),
        ((sx < 1) | (sx > 2)) & (sx < 3),
        ~((sx > 1) & (sx < 3)),
    ],
    ids=str,
)
@pytest.mark.parametrize("last", [True, False])
def test_conditions_with_and_and_or(condition, last):
    clauses = [(sx**2, condition)] + ([(sx + 50, True)] if last else [])
    there = sp.Piecewise(*clauses)
    back = to_sage(there)
    for at in (0, 1, QQ(3) / 2, 2, QQ(5) / 2, 3, 4):
        expected = there.subs(sx, to_bela(at))
        value = back.subs(x=at)
        if expected is sp.nan:
            assert str(value) == "NaN"
        else:
            assert to_bela(value) == expected


@pytest.mark.parametrize(
    "polynomial",
    [x**5 - x - 3, x**6 + 2 * x**5 + 7, x**7 - 3 * x + 1, 3 * x**5 + x**4 - 9 * x + 1],
    ids=str,
)
def test_roots_have_the_same_numbers(polynomial):
    for index in range(polynomial.degree(x)):
        root = sage.complex_root_of(polynomial, index)
        there = to_bela(root)
        assert close(CC(root.n()), complex(there.evalf(20)))
        assert close(CC(to_sage(there).n()), complex(there.evalf(20)))


def test_a_sum_over_roots():
    total = sp.RootSum(sx**5 - sx - 3, sp.Lambda(sx, sp.exp(sx)))
    assert close(CC(to_sage(total).n()), complex(total.evalf(20)))


ONE = [
    "exp",
    "log",
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "arcsin",
    "arccos",
    "arctan",
    "arccot",
    "arcsec",
    "arccsc",
    "sinh",
    "cosh",
    "tanh",
    "coth",
    "sech",
    "csch",
    "arcsinh",
    "arccosh",
    "arctanh",
    "arccoth",
    "arcsech",
    "arccsch",
    "abs",
    "conjugate",
    "real_part",
    "imag_part",
    "dilog",
    "lambert_w",
    "erf",
    "erfc",
    "erfi",
    "fresnel_sin",
    "fresnel_cos",
    "exp_integral_e1",
    "exp_integral_ei",
    "log_integral",
    "sin_integral",
    "cos_integral",
    "sinh_integral",
    "cosh_integral",
    "airy_ai",
    "airy_bi",
    "airy_ai_prime",
    "airy_bi_prime",
    "gamma",
    "log_gamma",
    "psi",
    "zeta",
    "elliptic_ec",
    "elliptic_kc",
    "harmonic_number",
]
TWO = [
    ("bessel_J", QQ(1) / 3),
    ("bessel_Y", 2),
    ("bessel_I", QQ(5) / 2),
    ("bessel_K", 1),
    ("hankel1", 1),
    ("hankel2", 2),
    ("spherical_bessel_J", 2),
    ("spherical_bessel_Y", 1),
    ("exp_integral_e", 3),
    ("polylog", 3),
    ("gamma_inc", QQ(3) / 2),
    ("gamma_inc_lower", QQ(3) / 2),
    ("chebyshev_T", 4),
    ("chebyshev_U", 3),
    ("legendre_P", 5),
    ("hermite", 4),
    ("laguerre", 3),
    ("beta", QQ(4) / 3),
    ("binomial", 5),
    ("log", 7),
    ("elliptic_e", QQ(1) / 2),
    ("elliptic_f", QQ(1) / 3),
]
AT = [0.4, 2.7, 0.3 + 0.9j, -1.6 - 0.7j, 1.1 - 2.3j]
# On these cuts, SageMath and Bela take the value from different sides, or
# SageMath's own numeric value of a real argument is wrong.
ON_CUTS = [-0.6, -3.2]
OTHER_SIDE = {"arctanh", "arccoth", "arccosh", "arcsech", "arcsec", "arccsc", "arcsin"}
OTHER_SIDE |= {"arccos", "dilog", "log_gamma", "exp_integral_ei", "log_integral"}


def values_agree(ours, theirs, point):
    there = to_bela(theirs)
    [symbol] = there.free_symbols
    expected = complex(there.subs(symbol, sp.sympify(point)).evalf(20))
    assert close(number(ours, x=point), expected, 1e-9), (ours, point)


@pytest.mark.parametrize("name", ONE)
def test_functions_of_one_argument(name):
    expression = abs(x) if name == "abs" else getattr(sage, name)(x)
    for point in AT + ([] if name in OTHER_SIDE else ON_CUTS):
        values_agree(expression, expression, point)
    assert bool(to_sage(to_bela(expression)) == expression)


@pytest.mark.parametrize(("name", "first"), TWO)
def test_functions_of_two_arguments(name, first):
    function_ = getattr(sage, name)
    expression = (
        function_(x, first)
        if name in ("log", "beta", "binomial")
        else function_(first, x)
    )
    for point in AT:
        values_agree(expression, expression, point)


def test_values_at_zero():
    assert to_bela(sage.unit_step(x)).subs(sx, 0) == 1
    # SageMath leaves heaviside(0) open.
    with pytest.raises(ConversionError):
        to_bela(sage.heaviside(0))
    back = to_sage(sp.sinc(sx))
    assert back.subs(x=0) == 1
    assert same(back.subs(x=2), sage.sin(2) / 2)


def test_a_second_argument_of_the_lambert_function():
    there = to_bela(sage.lambert_w(-1, x))
    assert close(complex(there.subs(sx, -0.2).evalf(20)), -2.54264135777353, 1e-12)
    assert FIELD(sage.lambert_w(-1, -0.2)).real() < -2.5


@pytest.mark.parametrize("base", [-3, -1, 0, 2])
def test_factorial_powers_of_whole_numbers(base):
    """SageMath's own function gives 0 for all n if the base is -3."""
    count = sp.Symbol("n", integer=True)
    for power in (sp.RisingFactorial, sp.FallingFactorial):
        converted = to_sage(power(base, count))
        for value in range(7):
            assert converted.subs(n=value) == int(power(base, value))
    with pytest.raises(ConversionError):
        to_sage(sp.RisingFactorial(-3, sp.Symbol("n")))
