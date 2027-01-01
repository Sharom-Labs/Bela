"""Values of antiderivatives with hyper of many parameters and with trilogarithms, and
of definite integrals over points where such an antiderivative may jump."""

import mpmath
import pytest

from sympy_bela.sympy import Integral, N, Rational, integrate, lambdify, symbols, sympify

x = symbols("x")

VALUES = {
    "a": Rational(17, 10), "b": Rational(3, 5), "c": Rational(23, 10), "d": Rational(11, 10),
    "e": Rational(7, 10), "f": Rational(13, 10), "n": Rational(3, 2), "p": Rational(4, 5),
}  # fmt: skip


def parsed(text):
    return sympify(text, locals={name: symbols(name) for name in VALUES})


@pytest.mark.parametrize(
    "integrand",
    [
        "(c + d*x)**2*(b*sinh(e + f*x))**p",
        "(c + d*x)*(b*cosh(e + f*x))**p",
        "(c + d*x)**3*cosh(x)**p",
        "x**2*sin(x)**p",
        "x**2*cos(x)**p",
        "(e*x)**(2*n - 1)*(b*sinh(c + d*x**n))**p",
        "(a + b*asinh(c + d*x))**4/sqrt(c*e + d*e*x)",
        "x**p*asin(x)**3",
        "(a + b*x)**p*log(c + d*x)**2/(c + d*x)",
        "(c + d*x)**2*sqrt(b*tanh(e + f*x))",
        "(c + d*x)**2/sqrt(b*tanh(e + f*x))",
        "(c + d*x)**2*sqrt(b*coth(e + f*x))",
        "x**2*sqrt(tan(x))",
        "x**2/sqrt(tan(x))",
        "x**2*sqrt(cot(x))",
    ],
)
def test_difference_of_the_antiderivative_is_the_integral(integrand):
    f = parsed(integrand)
    primitive = integrate(f, x)
    assert not primitive.has(Integral)
    at = {symbols(name): value for name, value in VALUES.items()}
    expected = complex(mpmath.quad(lambdify(x, f.subs(at), "mpmath"), [0.21, 0.71]))
    ends = [N(primitive.subs(at).subs(x, Rational(end, 100))) for end in (71, 21)]
    assert abs(complex(ends[0]) - complex(ends[1]) - expected) < 1e-9
    value = lambdify(x, primitive.subs(at), "mpmath")
    assert abs(complex(value(0.71)) - complex(value(0.21)) - expected) < 1e-8


@pytest.mark.parametrize(
    ("integrand", "low", "high", "breaks"),
    [
        ("x**2*sinh(x)**(2/3)", -1, 2, [0]),
        ("x**2*cosh(x)**(1/3)", -1, 2, []),
        ("x**2*sin(x)**(1/3)", 2, 4, ["pi"]),
        ("x**2*cos(x)**(1/3)", 1, 2, ["pi/2"]),
        ("x**2*sqrt(tanh(x))", -1, 2, [0]),
        ("x**2*sqrt(coth(x))", -1, 2, [0]),
        ("x**2*sqrt(tan(x))", 0, 1, []),
        ("x**2*sqrt(tan(x))", 1, 2, ["pi/2"]),
        ("x**2*sqrt(tan(x))", 2, 4, ["pi"]),
        ("x**2*sqrt(cot(x))", 1, 2, ["pi/2"]),
        ("asinh(x)**3*sqrt(x)", -1, 2, [0]),
    ],
)
def test_integral_over_a_point_where_the_antiderivative_may_jump(integrand, low, high, breaks):
    f = parsed(integrand)
    found = integrate(f, (x, low, high))
    points = [low, *(float(N(sympify(p))) for p in breaks), high]
    expected = complex(mpmath.quad(lambdify(x, f, "mpmath"), points))
    assert abs(complex(N(found)) - expected) < 1e-7
