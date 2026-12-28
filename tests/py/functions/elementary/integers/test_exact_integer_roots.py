"""Numbers written with roots that are exactly integers: Cardano's formula
gives the roots of a cubic with integer roots as sums of complex radicals."""

import pytest

from sympy_bela.sympy import (Ei, I, Mod, N, Rational, arg, atan, ceiling, cot, exp, floor,
                              frac, li, log, nan, pi, sqrt, zoo)

OMEGA = Rational(-1, 2) + sqrt(3)*I/2


def cardano(a, b, k):
    """A root of (x - a)*(x - b)*(x + a + b), and the integer it equals."""
    c = -a - b
    p, q = a*b + a*c + b*c, -a*b*c
    u = OMEGA**k*(-Rational(q, 2) + sqrt(Rational(q*q, 4) + Rational(p**3, 27)))**Rational(1, 3)
    root = u - Rational(p, 3)/u
    return root, min((a, b, c), key=lambda r: abs(complex(root) - r))


@pytest.mark.parametrize("a, b", [(1, 2), (4, -1), (-7, 0), (6, 5), (-5, 10)])
@pytest.mark.parametrize("k", [0, 1, 2])
def test_integer_roots_of_a_cubic(a, b, k):
    root, n = cardano(a, b, k)
    assert floor(root) == ceiling(root) == int(root) == int(round(root)) == n
    assert floor(root/2) == n//2
    assert complex(frac(root)) == pytest.approx(0, abs=1e-12)
    assert complex(Mod(root, 2)) == pytest.approx(n % 2, abs=1e-12)
    assert root.equals(n) is True
    assert root.equals(n + 1) is False
    assert arg(root) == (0 if n > 0 else pi if n < 0 else nan)
    assert complex(sqrt(root**2/2)) == pytest.approx(abs(n)/2**0.5, abs=1e-12)


def test_root_that_is_no_integer():
    u = (2 + 2*sqrt(5919)*I/9)**Rational(1, 3)
    root = u + Rational(20, 3)/u
    assert complex(sqrt(root**2/2)) == pytest.approx(complex(root)/2**0.5)
    assert floor(root) == 4


def test_transcendental_numbers_near_an_integer():
    x = exp(pi*sqrt(163))
    assert floor(x) == 262537412640768743
    assert ceiling(x) == int(x) + 1 == 262537412640768744
    # Zero, but not by any rule: nothing is claimed.
    zero = Ei(log(3)) - li(3)
    assert floor(zero).func is floor
    assert str(floor(zero) + 5) == "floor(-li(3) + Ei(log(3))) + 5"


def test_functions_of_a_number_that_is_exactly_zero():
    zero = exp(2*I*pi/5) + exp(-2*I*pi/5) - (sqrt(5) - 1)/2
    assert N(atan(zero)) == 0
    assert N(cot(zero)) == zoo
    root, n = cardano(-5, 5, 2)
    assert n == 0
    assert complex(root) == 0
