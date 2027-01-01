"""Values of the answers for symbolic powers of sines, cosines, and sums, and of
definite integrals over a point where such an antiderivative jumps."""

import mpmath
import pytest

from sympy_bela.sympy import Integral, N, Rational, integrate, lambdify, pi, sin, symbols, sympify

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
        ("sin(x)**m*(a*cos(x) + b*sin(x))**n", "0.2", "1.0"),
        ("cos(x)**m*(a*cos(x) + b*sin(x))**n", "0.2", "1.0"),
        ("sin(x)**m*(a*cos(x) + b*sin(x))", "0.2", "1.0"),
        ("sin(x)**m/(a*cos(x) + b*sin(x))**2", "0.2", "0.9"),
        ("cos(x)**m/(a*cos(x) + b*sin(x))**2", "0.5", "0.9"),
        ("log(f + g*x**2)*atan(c*x)/x", "0.3", "1.1"),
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


@pytest.mark.parametrize("integrand", ["log(x)*(1 + x**2)**q/x**3", "log(x)*(2 + 1/x)**q"])
def test_no_answer_with_a_lower_parameter_zero(integrand):
    # The term with 1/x gives log(x)**2, which hyper((-q, -1, -1), (0, 0), z) hasn't.
    f = sympify(integrand, locals={"q": symbols("q")})
    assert "(0, 0)" not in str(integrate(f, x))
