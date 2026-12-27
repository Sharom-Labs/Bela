"""Orthogonal-polynomial evalf and derived properties across degrees."""

from decimal import Decimal, localcontext
from fractions import Fraction

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions

# Last digits that SymPy rounds wrong.
DIGIT_ADOPTIONS = load_adoptions("evalf_digits_adoptions.json")


@pytest.mark.parametrize(
    "name, order, near, polynomial",
    [
        (
            "legendre",
            7,
            "0.741531185599394",
            lambda x: (429 * x**7 - 693 * x**5 + 315 * x**3 - 35 * x) / 16,
        ),
        ("hermite", 5, "0.958572464613819", lambda x: 32 * x**5 - 160 * x**3 + 120 * x),
    ],
)
@pytest.mark.parametrize("digits", [15, 30])
def test_float_beside_polynomial_zero_keeps_digits_and_sign(
    name, order, near, polynomial, digits
):
    x = sympy_bela.Float(near, digits)
    # Independent exact evaluation at the stored binary input, not the
    # ideal decimal literal and not SymPy's rounded substitution.
    sign, mantissa, exponent, _ = x._mpf_
    assert not sign
    expected = polynomial(Fraction(mantissa) * Fraction(2) ** exponent)
    with localcontext() as ctx:
        ctx.prec = digits + 30
        rounded = sympy_bela.Float(
            str(Decimal(expected.numerator) / Decimal(expected.denominator)), digits
        )
    value = getattr(sympy_bela, name)(order, x)
    assert value == rounded
    assert sympy_bela.sign(value) == (1 if expected > 0 else -1)


@pytest.mark.parametrize(
    "exponent, power, coefficient", [(300_000, 7, 429), (-300_000, 1, -35)]
)
def test_wide_dyadic_argument_keeps_its_rounded_value(exponent, power, coefficient):
    x = sympy_bela.Float(2) ** exponent
    # Only the leading (large x) or linear (small x) term affects rounding:
    # the next term is more than 599,990 bits smaller.
    expected = sympy_bela.Rational(coefficient, 16) * x**power
    assert sympy_bela.legendre(7, x) == expected
    assert sympy_bela.legendre(1, x) == x


FUNCS = [
    "legendre(n, x)",
    "hermite(n, x)",
    "chebyshevt(n, x)",
    "chebyshevu(n, x)",
    "assoc_legendre(n, 1, x)",
    "assoc_legendre(n, Rational(1, 2), x)",
    "gegenbauer(n, Rational(1, 3), x)",
    "jacobi(n, Rational(1, 3), Rational(2, 5), x)",
]
DEGREES = [
    "Rational(7, 3)",
    "E",
    "sqrt(2)",
    "Rational(-1, 2)",
    "Rational(1, 3) + I",
    "Float('2.5')",
]
POINTS = ["2", "Rational(1, 3)", "-Rational(2, 3)", "I", "Rational(1, 2) + 2*I", "0"]

CASES = [
    f"({f}).subs({{n: {d}, x: {p}}}).evalf({prec})"
    for f in FUNCS
    for d in DEGREES
    for p in POINTS
    for prec in (15, 40)
]

# SymPy truncates these numeric degrees in Jacobi and Gegenbauer, and
# reflects some noninteger degrees as if they had polynomial parity.
# Keep the same input grid and independently check the corrected values.
TRUNCATED_DEGREES = {"Rational(7, 3)", "Rational(-1, 2)", "Float('2.5')"}
REFLECTED_DEGREES = {"E", "sqrt(2)", "Rational(1, 3) + I"}
CONTINUATION_CASES = {
    f"({f}).subs({{n: {d}, x: {p}}}).evalf({digits})": (f, d, p, digits)
    for f in FUNCS
    for d in DEGREES
    for p in POINTS
    for digits in (15, 40)
    if (
        f.startswith(("gegenbauer(", "jacobi("))
        and d in TRUNCATED_DEGREES
        # A negative index of Jacobi is an error.
        and not (f.startswith("jacobi(") and d == "Rational(-1, 2)")
    )
    or (
        f.startswith(("legendre(", "hermite(", "gegenbauer(", "jacobi(", "chebyshevu("))
        and d in REFLECTED_DEGREES
        and p == "-Rational(2, 3)"
    )
}

# Principal T_n(z) = cos(n*acos(z)); evaluated independently at 90 digits.
# Integer reflection is not valid at z = -2/3 for these orders.
PRINCIPAL_T = {
    "E": ("0.99955860817798070819536308841584931355181366641857762350469669028", "0"),
    "sqrt(2)": (
        "-0.99375247211558646290495866105106616555167878457620768967585663239",
        "0",
    ),
    "Rational(1, 3) + I": (
        "3.6291958781209187041540753485076626551793244463480171449449261335",
        "-3.4274125516929035120558504170937223673810174584542480834168192541",
    ),
}
PRINCIPAL_CASES = {
    f"(chebyshevt(n, x)).subs({{n: {order}, x: -Rational(2, 3)}}).evalf({prec})": (
        prec,
        expected,
    )
    for order, expected in PRINCIPAL_T.items()
    for prec in (15, 40)
}

# SymPy 1.14 raises TypeError for chebyshevu at a negative noninteger order
# (docs/known-differences/constructors-give-wrong-values-at-exceptional-numbers.md);
# these values are checked against mpmath instead.
NEGATIVE_HALF_U = {
    src: (point, prec)
    for point in POINTS
    for prec in (15, 40)
    for src in [
        f"(chebyshevu(n, x)).subs({{n: Rational(-1, 2), x: {point}}}).evalf({prec})"
    ]
}

DERIVED = [
    "1 + assoc_legendre(Rational(7, 3), 1, -1)",
    "str(1 + legendre(E, 2))",
    "radsimp(1 + assoc_legendre(Float('-2.5', 5), 1, 1))",
    (
        "[getattr(hermite(pi, 1), 'is_' + a) for a in"
        " ('zero', 'nonzero', 'positive', 'negative', 'real')]"
    ),
    (
        "[getattr(legendre(sqrt(2), 2), 'is_' + a) for a in"
        " ('zero', 'nonzero', 'positive', 'negative', 'real')]"
    ),
    "Gt(hermite(Float('3.14159', 30), 0), -1)",
    "Ge(0, hermite(pi, 1))",
    "latex(((chebyshevt(I, 2))**2)**x)",
    "pretty(1 + legendre(E, 2))",
]


def run(M, src):
    ns = dict(vars(M))
    ns.update(n=M.Symbol("n"), x=M.Symbol("x"))
    try:
        r = eval(src, ns)
        return r if isinstance(r, (str, list)) else M.srepr(r)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize(
    "src",
    [
        src
        for src in CASES
        if src not in PRINCIPAL_CASES
        and src not in NEGATIVE_HALF_U
        and src not in CONTINUATION_CASES
    ],
)
def test_values_as_sympy(src, sympy_reference):
    case = src
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src))
    expected = sympy_reference.expected_value(case, lambda: run(sympy, src))
    assert got == adopted_expected(DIGIT_ADOPTIONS, src, expected)


@pytest.mark.parametrize("src", CONTINUATION_CASES)
def test_continuation_retains_numeric_accuracy(src):
    import mpmath as mp

    function, degree, point, digits = CONTINUATION_CASES[src]
    ns = dict(vars(sympy_bela), n=sympy_bela.Symbol("n"), x=sympy_bela.Symbol("x"))
    got = eval(src, ns)
    with mp.workdps(digits + 25):
        args = {
            "Rational": lambda n, d: mp.mpf(n) / d,
            "E": +mp.e,
            "I": mp.j,
            "sqrt": mp.sqrt,
            "Float": mp.mpf,
        }
        n, z = eval(degree, args), eval(point, args)
        if function.startswith("jacobi("):
            expected = mp.jacobi(n, mp.mpf(1) / 3, mp.mpf(2) / 5, z)
        elif function.startswith("gegenbauer("):
            expected = mp.gegenbauer(n, mp.mpf(1) / 3, z)
        else:
            name = function.split("(", 1)[0]
            expected = getattr(mp, "chebyu" if name == "chebyshevu" else name)(n, z)
        value = mp.mpc(*(mp.mpf(str(part)) for part in got.as_real_imag()))
        assert abs(value - expected) <= mp.mpf(10) ** (1 - digits) * max(
            1, abs(expected)
        )


@pytest.mark.parametrize("src", NEGATIVE_HALF_U)
def test_chebyshev_u_at_order_minus_half_matches_mpmath(src, sympy_reference):
    import mpmath

    assert (
        sympy_reference.expected_value(src, lambda: run(sympy, src)) == "ERR TypeError"
    )
    point, prec = NEGATIVE_HALF_U[src]
    ns = dict(vars(sympy_bela), n=sympy_bela.Symbol("n"), x=sympy_bela.Symbol("x"))
    got = eval(src, ns)
    with mpmath.workdps(prec + 20):
        z = sympy_bela.S(eval(point, ns)).evalf(prec + 20)
        z = mpmath.mpc(*(mpmath.mpf(str(part)) for part in z.as_real_imag()))
        expected = mpmath.chebyu(mpmath.mpf(-1) / 2, z)
        value = mpmath.mpc(*(mpmath.mpf(str(part)) for part in got.as_real_imag()))
        assert abs(value - expected) <= mpmath.mpf(10) ** (1 - prec) * max(
            1, abs(expected)
        )


@pytest.mark.parametrize("src", PRINCIPAL_CASES)
def test_chebyshev_t_keeps_the_principal_branch_at_a_negative_argument(src):
    prec, expected = PRINCIPAL_CASES[src]
    ns = dict(vars(sympy_bela), n=sympy_bela.Symbol("n"), x=sympy_bela.Symbol("x"))
    parts = eval(src, ns).as_real_imag()
    with localcontext() as ctx:
        ctx.prec = 80
        for part, reference in zip(parts, map(Decimal, expected), strict=True):
            assert abs(Decimal(str(part)) - reference) <= Decimal(10) ** (1 - prec)


@pytest.mark.parametrize("src", DERIVED)
def test_derived_as_sympy(src, sympy_reference):
    case = src
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src))
    assert got == sympy_reference.expected_value(case, lambda: run(sympy, src))


@pytest.mark.parametrize(
    "name, complex_degree, parameters, point",
    [
        ("jacobi", False, [1, 2], (1, 3)),
        ("gegenbauer", False, [1.5], (1, 3)),
        ("laguerre", False, [1], (-1, 3)),
        ("legendre", True, [], (-1, 3)),
        ("hermite", True, [], (-3, 1)),
    ],
)
def test_noninteger_degree_uses_analytic_continuation(
    name, complex_degree, parameters, point
):
    import mpmath

    s = sympy_bela
    x = s.Symbol("x")
    order = s.I if complex_degree else s.S.Half
    func = s.assoc_laguerre if name == "laguerre" else getattr(s, name)
    result = func(order, *(s.Rational(p) for p in parameters), x).subs(
        x, s.Rational(*point)
    )
    with mpmath.workdps(30):
        n = mpmath.j if complex_degree else mpmath.mpf("0.5")
        z = mpmath.mpf(point[0]) / point[1]
        expected = getattr(mpmath, name)(n, *parameters, z)
    assert complex(result.evalf(20)) == pytest.approx(complex(expected), rel=1e-11)


@pytest.mark.parametrize("name", ["legendre", "hermite", "hermite_prob", "chebyshevu"])
def test_reflection_needs_a_degree_that_may_be_an_integer(name):
    s = sympy_bela
    n, x = s.symbols("n x")
    f = getattr(s, name)
    assert f(n, -x) == (-1) ** n * f(n, x)
    noninteger = s.Symbol("n", integer=False)
    assert f(noninteger, -x).args == (noninteger, -x)
