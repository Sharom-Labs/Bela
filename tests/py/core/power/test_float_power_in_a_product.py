"""Products with powers of floating-point numbers."""

from pristine_python import run_bela

CODE = """
from sympy_bela.sympy import Float, Rational, gamma, pi, sqrt
x = Float("0.125") * sqrt(2) * gamma(Rational(1, 4)) ** 2 / sqrt(pi)
print(abs((x ** Rational(1, 4)).n() - x.n() ** 0.25) < 1e-14)
"""


def test_a_root_of_a_product_with_a_float_ends():
    # The search for common divisors of the bases did not end for a Float.
    assert run_bela(CODE, cpu=10).stdout.strip() == "True"
