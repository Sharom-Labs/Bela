"""Values of the answers for symbolic powers of sines, cosines, and sums, and of
definite integrals over a point where such an antiderivative jumps."""

import mpmath
import pytest

from sympy_bela.sympy import (
    Integral,
    N,
    Rational,
    integrate,
    lambdify,
    pi,
    sin,
    symbols,
    sympify,
)

x = symbols("x")

VALUES = {
    "a": 2, "b": 1, "c": Rational(1, 2), "d": 3, "e": 1, "f": 1, "g": 2, "n": Rational(1, 3),
    "m": Rational(2, 5), "p": Rational(3, 7), "q": Rational(-4, 9), "A": 2, "B": -3, "C": 5,
}  # fmt: skip


@pytest.mark.parametrize(
    ("integrand", "low", "high"),
    [
        ("(d + e*x**2)**q*(a + b*log(c*x**n))", "0.3", "1.1"),
        ("x**m*log(x)**2*(1 + x)**q", "0.3", "0.9"),
        ("x**m*(a + b*log(d + e*x))*(f + g*log(d + e*x))", "0.3", "1.1"),
        ("(c + d*x)*(b*sin(e + f*x))**n", "0.1", "0.5"),
        ("(c + d*x)*(b*cos(e + f*x))**n", "0.1", "0.5"),
        ("(c + d*x)*(b*sinh(e + f*x))**n", "0.1", "0.5"),
        ("(A + B*cos(x) + C*sin(x))*(a + b*cos(x) + c*sin(x))**n", "0.6", "1.4"),
        ("sin(x)**m/(a*cos(x) + b*sin(x))", "0.2", "0.9"),
        ("cos(x)**m/(a*cos(x) + b*sin(x))", "0.5", "0.9"),
        ("(g*cos(x))**p*(a + b*sin(x))**m*(c + d*sin(x))", "0.2", "0.9"),
        # The antiderivative jumps at atan(b/a) = 0.46, the maximum of the sum.
        ("sin(x)**m*(a*cos(x) + b*sin(x))**n", "0.5", "1.0"),
        ("cos(x)**m*(a*cos(x) + b*sin(x))**n", "0.5", "1.0"),
        ("sin(x)**m*(a*cos(x) + b*sin(x))", "0.2", "1.0"),
        ("sin(x)**m/(a*cos(x) + b*sin(x))**2", "0.2", "0.9"),
        ("cos(x)**m/(a*cos(x) + b*sin(x))**2", "0.5", "0.9"),
        ("log(f + g*x**2)*atan(c*x)/x", "0.3", "1.1"),
        ("(a + b*cos(x) + c*sin(x))**n", "0.6", "1.4"),
        ("(A + B*cos(x))*(a + b*cos(x) + c*sin(x))**n", "0.6", "1.4"),
        ("(A + C*sin(x))*(a + b*cos(x) + c*sin(x))**n", "0.6", "1.4"),
        ("(g*sin(x))**p*(a + b*cos(x))**m*(c + d*cos(x))", "0.2", "0.9"),
        ("(d + e*log(f + g*x**2))*(a + b*atanh(c*x))/x", "0.3", "1.1"),
        ("x**m*(a + b*log(c*x**n))*(d + e*x)**q", "0.3", "1.1"),
        ("(a + b*log(c*x**n))**2*(d + e*x**2)**q", "0.3", "1.1"),
        ("(g*x)**m*(a + b*log(c*(d + e*x)**n))**2", "0.3", "1.1"),
        ("(g*x)**q*log(f*x**m)*(a + b*log(c*(d + e*x)**n))", "0.3", "1.1"),
    ],
)
def test_difference_of_the_antiderivative_is_the_integral(integrand, low, high):
    f = sympify(integrand, locals={name: symbols(name) for name in VALUES})
    primitive = integrate(f, x)
    assert not primitive.has(Integral)
    at = {symbols(name): value for name, value in VALUES.items()}
    ends = [primitive.subs(at).subs(x, Rational(end)) for end in (high, low)]
    found = complex(N(ends[0]) - N(ends[1]))
    expected = mpmath.quad(lambdify(x, f.subs(at), "mpmath"), [float(low), float(high)])
    assert abs(found - complex(expected)) < 1e-10


@pytest.mark.parametrize(
    ("factor", "low", "high", "expected"),
    [
        (x, 0, pi, 4.06382219265412),
        (x, 0, 3, 3.89448900850306),
        (1 + 2 * x, 1, 2, 3.94426194061131),
    ],
)
def test_integral_over_a_jump_of_the_antiderivative(factor, low, high, expected):
    # The antiderivative with hyper jumps at pi/2; the values are by quadrature.
    found = integrate(factor * sin(x) ** Rational(1, 3), (x, low, high))
    assert abs(complex(N(found)) - expected) < 1e-10


@pytest.mark.parametrize(
    ("integrand", "low", "high"),
    [
        # The antiderivative has no value at tan(x) = a/b.
        ("sqrt(sin(x))/(cos(x) + sin(x))", 0, 1),
        ("sin(x)**(1/3)/(2*cos(x) + sin(x))", 1, "3/2"),
        ("cos(x)**(1/3)/(cos(x) + sin(x))", 0, 1),
        ("sqrt(cos(x))/(2*cos(x) - sin(x))", -1, 1),
        # It jumps where the sine or the cosine in hyper is 1 or -1.
        ("(1 + 2*x)*sin(x)**(1/3)", 1, 2),
        ("(1 + 2*x)*cos(x)**(-1/3)", -1, "1/2"),
        ("(1 + 2*x)*sinh(x)**(1/3)", 0, 2),
        # At the extrema of the base.
        ("(3 + cos(x) + sin(x))**(1/3)", 0, 1),
        ("(-3 + 2*cos(x) - sin(x))**(1/3)", -2, 1),
        ("(5 - 2*cos(x) + sin(x))**(-1/3)", 0, 3),
        # Over a zero of the base, where hyper goes to its cut.
        ("sqrt(x)*log(x)*(x**2 - 1)**(1/3)", "1/2", 2),
        ("log(x)**2*(x**2 - 1)**(1/3)", "1/2", 2),
    ],
)
def test_definite_integral_is_right_or_unevaluated(integrand, low, high):
    f = sympify(integrand, rational=True)
    low, high = sympify(low), sympify(high)
    found = integrate(f, (x, low, high))
    if found.has(Integral):
        return
    points = [float(low + (high - low) * k / 16) for k in range(17)]
    expected = complex(mpmath.quad(lambdify(x, f, "mpmath"), points))
    assert abs(complex(N(found)) - expected) < 1e-4 * abs(expected)


@pytest.mark.parametrize(
    ("integrand", "values"),
    [
        # One argument of appellf1 is above 1 for every x.
        ("(a + b*cos(x) + c*sin(x))**n", {"a": 3, "b": 1, "c": 1, "n": "1/3"}),
        ("(a + b*cos(x) + c*sin(x))**n", {"a": -5, "b": -1, "c": 2, "n": "-1/3"}),
        # The argument of each hyper is above 1 where d < 0 < d + e*x**2.
        (
            "x**m*(d + e*x**2)**q*(a + b*log(c*x))",
            {"d": -1, "e": 1, "q": "1/3", "m": "1/2"},
        ),
        (
            "x**m*(d + e*x**2)**q*(a + b*log(c*x))**2",
            {"d": -2, "e": 3, "q": "-7/5", "m": "-1/4"},
        ),
    ],
)
def test_slope_with_an_argument_on_a_cut(integrand, values):
    f = sympify(integrand, locals={name: symbols(name) for name in VALUES})
    at = {
        symbols(k): Rational(v) for k, v in {"a": 2, "b": 1, "c": 2, **values}.items()
    }
    primitive, f = integrate(f, x).subs(at), f.subs(at)
    step = Rational(1, 10**5)
    for p in (Rational(3, 2), Rational(5, 2)):
        ends = [complex(N(primitive.subs(x, p + h), 25)) for h in (step, -step)]
        wanted = complex(N(f.subs(x, p)))
        assert abs((ends[0] - ends[1]) / float(2 * step) - wanted) < 1e-6 * abs(wanted)


@pytest.mark.parametrize(
    "integrand",
    [
        "(c + d*x)*sin(x)**n",
        "(1 + d*x)*sin(x)**n",
        "x*(a + b*log(x))**2*(d + e*x)**q",
        "x*log(x)*(d + e*x)**q",
    ],
)
def test_an_antiderivative_is_found(integrand):
    f = sympify(integrand, locals={name: symbols(name) for name in VALUES})
    assert not integrate(f, x).has(Integral)


@pytest.mark.parametrize(
    "integrand", ["log(x)*(1 + x**2)**q/x**3", "log(x)*(2 + 1/x)**q"]
)
def test_no_answer_with_a_lower_parameter_zero(integrand):
    # The term with 1/x gives log(x)**2, which hyper((-q, -1, -1), (0, 0), z) hasn't.
    f = sympify(integrand, locals={"q": symbols("q")})
    assert "(0, 0)" not in str(integrate(f, x))
