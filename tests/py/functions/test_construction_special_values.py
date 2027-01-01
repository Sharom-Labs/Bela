"""Construction values questioned by the construction audit (T0417).

A value a constructor returns for given numbers must be the value of the
function: these are checked against the definitions with mpmath at high
precision. SymPy 1.14 is wrong at several of them (stored references); bela
gives the defined value there.

Where SymPy's rule is right for a generic symbolic parameter and wrong only at
special values of it, the SymPy dialect keeps SymPy's result (the bug pages in
docs/known-differences/ say where it fails); the native API must not keep it (T0414,
T0415).
"""

import importlib
from fractions import Fraction

import mpmath
import pytest
import sympy_bela.sympy as sr
from hypothesis import given, settings
from hypothesis import strategies as st
from stored_compare import assert_same_as_sympy, stored_outcome

DPS = 50


def build(lib, source):
    names = {name: getattr(lib, name) for name in dir(lib) if not name.startswith("_")}
    names.update(
        {name: lib.Symbol(name) for name in ("a", "m", "n", "s", "x", "y", "z")}
    )
    return eval(source, names)


def source_outcome(source):
    """``str`` of the expression a library builds from ``source``, or the
    exception it raises."""

    def outcome(lib):
        try:
            return str(build(lib, source))
        except Exception as error:  # noqa: BLE001  (the outcome is the error)
            return f"{type(error).__name__}: {error}"

    return outcome


# SymPy's value is wrong for these numbers; bela gives the defined one.
WRONG_IN_SYMPY = [
    # xi is entire and xi(s) = xi(1 - s); at s = -2 a trivial zero of zeta
    # meets a pole of gamma(s/2), which SymPy multiplies out to nan.
    ("riemann_xi(-2)", "riemann_xi(3)"),
    ("riemann_xi(-6)", "riemann_xi(7)"),
    # zeta(s, a) ~ a**(1 - s)/(s - 1) as a -> oo (DLMF 25.11.43).
    ("zeta(Rational(1, 2), oo)", "-oo"),
    ("zeta(0, oo)", "-oo"),
    ("zeta(-1, oo)", "-oo"),
    ("zeta(Rational(1, 2) + I, oo)", "zoo"),
    # lowergamma(a, x) ~ x**a/a as x -> 0, with poles at a = 0, -1, -2, ...
    # (DLMF 8.2.6, 8.2.7); the value 0 needs re(a) > 0.
    ("lowergamma(Rational(-1, 2), 0)", "zoo"),
    ("lowergamma(0, 0)", "zoo"),
    ("lowergamma(-1, 0)", "zoo"),
    # The generating function 1 - 2*x*r + r**2 of C^(-1)_n.
    ("gegenbauer(0, -1, x)", "1"),
    ("gegenbauer(1, -1, x)", "-2*x"),
    ("gegenbauer(2, -1, x)", "1"),
    # Both coordinates unbounded fix no direction; nan stays nan.
    ("atan2(oo, oo)", "nan"),
    ("atan2(-oo, oo)", "nan"),
    ("atan2(nan, oo)", "nan"),
    ("atan2(oo, -oo)", "nan"),
    # atan(sqrt(1 - n)*tan(z))/sqrt(1 - n) is the integral only for
    # |z| < pi/2; past that it misses 2*k*elliptic_pi(n, 0).
    ("elliptic_pi(Rational(1, 2), Rational(5, 2), 0)", "elliptic_pi(1/2, 5/2, 0)"),
    ("elliptic_pi(Rational(-3, 2), -4, 0)", "-elliptic_pi(-3/2, 4, 0)"),
    # SymPy negates the None of a noninteger order and raises TypeError;
    # U_(-n-2) = -U_n.
    ("chebyshevu(Rational(-1, 2), x)", "chebyshevu(-1/2, x)"),
    ("chebyshevu(Rational(-5, 2), oo)", "-chebyshevu(1/2, oo)"),
]

# SymPy's rule fails only at special values of a symbolic parameter: the
# dialect keeps SymPy's result. The arg values are SymPy's exact ones, which
# bela used to pick with a float floor that overflows past 2**63.
SAME_AS_SYMPY = [
    "arg(exp(10**20*I))",
    "arg(exp(Integer(10)**40*I + 1))",
    "lowergamma(a, 0)",
    "hyper([a, 1], [a], x)",
    "hyper([-2, 1], [-2], x)",
    "chebyshevt(n, oo)",
    "chebyshevu(n, oo)",
    "legendre(n, oo)",
    "hermite(n, oo)",
    "hermite_prob(n, oo)",
    "gegenbauer(n, -1, x)",
    "atan2(y, oo)",
    "elliptic_pi(1, z, m)",
]


@pytest.mark.parametrize(("source", "value"), WRONG_IN_SYMPY)
def test_numbers_get_the_defined_value(stored_sympy_reference, source, value):
    ours = str(build(sr, source))
    assert ours == value
    sympy_value = stored_outcome(
        stored_sympy_reference, f"str({source})", {}, source_outcome(source)
    )
    assert sympy_value != ours


@pytest.mark.parametrize("source", SAME_AS_SYMPY)
def test_same_value_as_sympy(stored_sympy_reference, source):
    assert_same_as_sympy(
        stored_sympy_reference, f"str({source})", {}, source_outcome(source)
    )


@pytest.mark.parametrize(
    "order, expected", [(sr.S.Half, -sr.oo), (sr.Rational(9, 5), 0)]
)
def test_hurwitz_infinity_stays_symbolic_until_order_is_known(order, expected):
    parameter = sr.Symbol("s")
    assert sr.zeta(parameter, sr.oo).subs(parameter, order) == expected


def test_logarithms_of_powers_keep_the_principal_branch(stored_sympy_reference):
    def outcome(lib):
        cf = importlib.import_module(f"{lib.__name__}.codegen.cfunctions")
        x = lib.Symbol("x")
        return [str(cf.log2(2**x)), str(cf.log10(10**x))]

    assert stored_outcome(
        stored_sympy_reference, "[str(log2(2**x)), str(log10(10**x))]", {}, outcome
    ) == ["x", "x"]
    functions = importlib.import_module(f"{sr.__name__}.codegen.cfunctions")
    x = sr.Symbol("x")
    r = sr.Symbol("r", real=True)
    for base, log_base in ((2, functions.log2), (10, functions.log10)):
        assert log_base(base**r) == r
        expression = log_base(base**x)
        turn = 2 * sr.pi * sr.I / sr.log(base)
        assert expression.subs(x, turn) == 0
        assert expression.subs(x, 3 - turn) == 3


def xi_near(s):
    """The defining product of xi just off s, where it is regular."""
    with mpmath.workdps(2 * DPS):
        t = mpmath.mpf(s) + mpmath.mpf(10) ** (-DPS - 10)
        return (
            t
            * (t - 1)
            / 2
            * mpmath.pi ** (-t / 2)
            * mpmath.gamma(t / 2)
            * mpmath.zeta(t)
        )


@pytest.mark.parametrize("k", [1, 2, 5])
def test_riemann_xi_at_trivial_zeros_matches_the_defining_product(k):
    # riemann_xi has no numerical evaluator of its own (nor in SymPy).
    got = sr.riemann_xi(-2 * k).rewrite(sr.zeta).evalf(30)
    with mpmath.workdps(DPS):
        assert abs(mpmath.mpf(str(got)) - xi_near(-2 * k)) < mpmath.mpf(10) ** -28


@pytest.mark.parametrize("k", range(9))
def test_gegenbauer_minus_one_agrees_with_substitution(k):
    a, x = sr.symbols("a x")
    assert sr.expand(sr.gegenbauer(k, -1, x) - sr.gegenbauer(k, a, x).subs(a, -1)) == 0


def test_elliptic_pi_zero_parameter_can_specialize_beyond_first_half_period():
    n, z = sr.symbols("n z")
    value = sr.elliptic_pi(n, z, 0).subs({n: sr.S.Half, z: sr.Rational(5, 2)})
    with mpmath.workdps(40):
        # Integrate the defining kernel directly, not the branch-local formula.
        expected = mpmath.quad(lambda t: 1 / (1 - mpmath.sin(t) ** 2 / 2), [0, 2.5])
        assert abs(mpmath.mpf(str(value.evalf(30))) - expected) < mpmath.mpf("1e-28")


@pytest.mark.parametrize(
    "n, z", [("2", "1/2"), ("3", "-3/5"), ("1/2", "I"), ("1/3", "1 - 2*I")]
)
def test_elliptic_pi_with_zero_parameter_has_a_closed_form_before_a_pole(n, z):
    value = sr.elliptic_pi(sr.S(n), sr.S(z), 0)
    assert not value.has(sr.elliptic_pi)
    re, im = (Fraction(str(part)) for part in sr.S(z).as_real_imag())
    with mpmath.workdps(30):
        end = mpmath.mpc(mpmath.mpf(re.numerator) / re.denominator, int(im))
        pole = mpmath.mpf(Fraction(n).numerator) / Fraction(n).denominator
        expected = mpmath.quad(lambda t: 1 / (1 - pole * mpmath.sin(t) ** 2), [0, end])
    assert abs(complex(value.evalf(30)) - complex(expected)) < 1e-12


def test_elliptic_pi_with_zero_parameter_is_kept_beyond_a_pole():
    # 1 - 2*sin(t)**2 vanishes at t = pi/4, and 1 + 2*sin(t)**2 before t = I.
    assert sr.elliptic_pi(2, 1, 0).has(sr.elliptic_pi)
    assert sr.elliptic_pi(-2, sr.I, 0).has(sr.elliptic_pi)


@settings(max_examples=20, deadline=None)
@given(
    n=st.fractions(min_value=-3, max_value=Fraction(7, 8), max_denominator=8),
    z=st.fractions(min_value=-7, max_value=7, max_denominator=8),
)
def test_elliptic_pi_with_zero_parameter_is_the_integral(n, z):
    value = sr.elliptic_pi(
        sr.Rational(n.numerator, n.denominator),
        sr.Rational(z.numerator, z.denominator),
        0,
    ).evalf(30)
    with mpmath.workdps(40):
        expected = mpmath.ellippi(
            mpmath.mpf(n.numerator) / n.denominator,
            mpmath.mpf(z.numerator) / z.denominator,
            0,
        )
    assert abs(complex(value) - complex(expected)) < 1e-25 * (
        1 + abs(complex(expected))
    )


@settings(max_examples=60, deadline=None)
@given(q=st.integers(min_value=-(10**40), max_value=10**40))
def test_arg_of_unit_exponential_is_the_principal_angle(q):
    value = sr.arg(sr.exp(sr.I * q))
    with mpmath.workdps(DPS + 45):
        two_pi = 2 * mpmath.pi
        expected = q - two_pi * mpmath.ceil(mpmath.mpf(q) / two_pi - mpmath.mpf(1) / 2)
        got = mpmath.mpf(str(value.evalf(DPS + 45)))
    assert -mpmath.pi < got <= mpmath.pi
    assert abs(got - expected) < mpmath.mpf(10) ** -DPS
